package id.survey.rover.core;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;

/**
 * NTRIP client (Rev1 request, also understands Rev2 "HTTP/1.1 200" with chunked transfer).
 * Receives RTCM corrections from a caster (InaCORS BIG, CORS BPN, private base...) and hands
 * them to a sink (the Bluetooth link to the receiver). Sends the rover's GGA every 10 s,
 * which network (VRS / nearest-base) mountpoints require. Reconnects by itself.
 */
public final class NtripClient {

    public interface Sink { void onRtcm(byte[] data, int len); }
    public interface GgaSource { String currentGga(); }
    public interface StatusListener { void onStatus(String status, boolean connected); }

    public String host = "", mount = "", user = "", pass = "";
    public int port = 2101;

    private volatile boolean running = false;
    private volatile Socket socket;
    private Thread thread;
    private volatile long bytes = 0;
    private volatile long lastDataMs = 0;
    private volatile String status = "Tidak aktif";
    private volatile boolean connected = false;

    private final Sink sink;
    private final GgaSource gga;
    private final StatusListener listener;

    public NtripClient(Sink sink, GgaSource gga, StatusListener listener) {
        this.sink = sink; this.gga = gga; this.listener = listener;
    }

    public long bytesReceived() { return bytes; }
    public long lastDataMs() { return lastDataMs; }
    public String status() { return status; }
    public boolean isConnected() { return connected; }
    public boolean isRunning() { return running; }

    public synchronized void start() {
        if (running) return;
        running = true;
        thread = new Thread(this::loop, "ntrip");
        thread.setDaemon(true);
        thread.start();
    }

    public synchronized void stop() {
        running = false;
        Socket s = socket;
        if (s != null) try { s.close(); } catch (IOException ignored) {}
        if (thread != null) thread.interrupt();
        setStatus("Dihentikan", false);
    }

    private void setStatus(String s, boolean c) {
        status = s; connected = c;
        if (listener != null) listener.onStatus(s, c);
    }

    private void loop() {
        int backoff = 2000;
        while (running) {
            try {
                session();
                backoff = 2000;
            } catch (IOException e) {
                setStatus("Terputus: " + e.getMessage(), false);
            }
            if (!running) break;
            try { Thread.sleep(backoff); } catch (InterruptedException e) { break; }
            backoff = Math.min(backoff * 2, 30000);
        }
    }

    static String request(String host, int port, String mount, String user, String pass) {
        StringBuilder sb = new StringBuilder();
        sb.append("GET /").append(mount).append(" HTTP/1.0\r\n");
        sb.append("Host: ").append(host).append(':').append(port).append("\r\n");
        sb.append("User-Agent: NTRIP SurveyRover/1.0\r\n");
        sb.append("Accept: */*\r\n");
        if (user != null && !user.isEmpty()) {
            String auth = Base64.getEncoder().encodeToString((user + ":" + (pass == null ? "" : pass)).getBytes(StandardCharsets.UTF_8));
            sb.append("Authorization: Basic ").append(auth).append("\r\n");
        }
        sb.append("Connection: close\r\n\r\n");
        return sb.toString();
    }

    /** Reads the response header line by line; returns header text (without the blank line). */
    static String readHeader(InputStream in) throws IOException {
        ByteArrayOutputStream h = new ByteArrayOutputStream();
        int prev3 = 0, prev2 = 0, prev1 = 0, b;
        while ((b = in.read()) >= 0) {
            h.write(b);
            String sofar = null;
            // "ICY 200 OK\r\n" (Rev1) may be followed directly by data without a blank line on some casters
            if (b == '\n' && h.size() < 20) {
                sofar = h.toString("ISO-8859-1");
                if (sofar.startsWith("ICY 200")) {
                    // swallow an optional blank line? Data is binary RTCM starting with 0xD3; can't peek, so stop here.
                    return sofar.trim();
                }
            }
            if (prev3 == '\r' && prev2 == '\n' && prev1 == '\r' && b == '\n') break;
            if (prev1 == '\n' && b == '\n') break;
            prev3 = prev2; prev2 = prev1; prev1 = b;
            if (h.size() > 16384) throw new IOException("Header terlalu panjang");
        }
        return h.toString("ISO-8859-1").trim();
    }

    private void session() throws IOException {
        setStatus("Menghubungkan " + host + ":" + port + "/" + mount, false);
        Socket s = new Socket();
        socket = s;
        try {
            s.connect(new InetSocketAddress(host, port), 10000);
            s.setSoTimeout(30000);
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(request(host, port, mount, user, pass).getBytes(StandardCharsets.ISO_8859_1));
            String g = gga == null ? null : gga.currentGga();
            if (g != null && !g.isEmpty()) out.write((g.endsWith("\n") ? g : g + "\r\n").getBytes(StandardCharsets.ISO_8859_1));
            out.flush();
            String header = readHeader(in);
            String first = header.split("\r?\n", 2)[0];
            if (first.startsWith("SOURCETABLE")) throw new IOException("Mountpoint '" + mount + "' tidak ada (caster mengirim sourcetable)");
            if (first.contains("401")) throw new IOException("Username/password ditolak (401)");
            if (!(first.startsWith("ICY 200") || first.matches("HTTP/1\\.[01] 200.*"))) throw new IOException("Ditolak caster: " + first);
            boolean chunked = header.toLowerCase().contains("transfer-encoding: chunked");
            setStatus("Terhubung ke " + mount, true);
            InputStream data = chunked ? new Dechunk(in) : in;
            byte[] buf = new byte[4096];
            long lastGga = System.currentTimeMillis();
            while (running) {
                int n = data.read(buf);
                if (n < 0) throw new IOException("Caster menutup koneksi");
                if (n > 0) {
                    bytes += n;
                    lastDataMs = System.currentTimeMillis();
                    if (sink != null) sink.onRtcm(buf, n);
                }
                long now = System.currentTimeMillis();
                if (now - lastGga > 10000 && gga != null) {
                    String gg = gga.currentGga();
                    if (gg != null && !gg.isEmpty()) {
                        out.write((gg.endsWith("\n") ? gg : gg + "\r\n").getBytes(StandardCharsets.ISO_8859_1));
                        out.flush();
                    }
                    lastGga = now;
                }
            }
        } finally {
            connected = false;
            try { s.close(); } catch (IOException ignored) {}
        }
    }

    /** Minimal HTTP chunked-transfer decoder for NTRIP Rev2 casters. */
    static final class Dechunk extends InputStream {
        private final InputStream in;
        private int left = 0;
        Dechunk(InputStream in) { this.in = in; }

        private String line() throws IOException {
            StringBuilder sb = new StringBuilder();
            int b;
            while ((b = in.read()) >= 0) {
                if (b == '\n') break;
                if (b != '\r') sb.append((char) b);
            }
            if (b < 0 && sb.length() == 0) return null;
            return sb.toString();
        }

        private boolean next() throws IOException {
            while (left == 0) {
                String l = line();
                if (l == null) return false;
                l = l.trim();
                if (l.isEmpty()) continue;
                int semi = l.indexOf(';');
                left = Integer.parseInt(semi >= 0 ? l.substring(0, semi) : l, 16);
                if (left == 0) return false;
            }
            return true;
        }

        @Override public int read() throws IOException {
            byte[] one = new byte[1];
            int n = read(one, 0, 1);
            return n <= 0 ? -1 : one[0] & 0xff;
        }

        @Override public int read(byte[] b, int off, int len) throws IOException {
            if (!next()) return -1;
            int n = in.read(b, off, Math.min(len, left));
            if (n > 0) left -= n;
            return n;
        }
    }

    /** One mountpoint line ("STR;...") of a caster's sourcetable. */
    public static final class Mount {
        public String name, format, details, nmea;
        public double lat, lon;
        @Override public String toString() { return name + "  (" + format + ")"; }
    }

    /** Download a caster's sourcetable. */
    public static List<Mount> sourceTable(String host, int port, String user, String pass) throws IOException {
        List<Mount> out = new ArrayList<>();
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(host, port), 10000);
            s.setSoTimeout(15000);
            s.getOutputStream().write(request(host, port, "", user, pass).getBytes(StandardCharsets.ISO_8859_1));
            s.getOutputStream().flush();
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            InputStream in = s.getInputStream();
            try {
                while ((n = in.read(buf)) > 0) {
                    all.write(buf, 0, n);
                    if (all.toString("ISO-8859-1").contains("ENDSOURCETABLE")) break;
                    if (all.size() > 2_000_000) break;
                }
            } catch (java.net.SocketTimeoutException ignored) {}
            for (String l : all.toString("ISO-8859-1").split("\r?\n")) {
                out.addAll(parseStr(l));
            }
        }
        return out;
    }

    static List<Mount> parseStr(String l) {
        List<Mount> r = new ArrayList<>();
        if (!l.startsWith("STR;")) return r;
        String[] f = l.split(";", -1);
        if (f.length < 12) return r;
        Mount m = new Mount();
        m.name = f[1];
        m.details = f[2];
        m.format = f[3] + (f[4].isEmpty() ? "" : " " + f[4]);
        m.lat = Nmea.toD(f[9]);
        m.lon = Nmea.toD(f[10]);
        m.nmea = f[11];
        r.add(m);
        return r;
    }
}
