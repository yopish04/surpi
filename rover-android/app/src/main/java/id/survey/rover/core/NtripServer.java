package id.survey.rover.core;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * NTRIP server (source): uploads the RTCM of a base receiver to a caster mountpoint, so rovers
 * anywhere can use it through the caster (own caster, SNIP, or a public one such as rtk2go.com).
 * Rev1: "SOURCE password /mount" → "ICY 200 OK". Rev2: "POST /mount" with Basic auth, chunked.
 * Reconnects by itself; while disconnected, data is dropped (old corrections are useless).
 */
public final class NtripServer {

    public String host = "", mount = "", user = "", pass = "";
    public int port = 2101;
    public boolean rev2 = false;

    private volatile boolean running = false;
    private volatile boolean connected = false;
    private volatile String status = "Tidak aktif";
    private volatile long sent = 0, lastSentMs = 0;
    private volatile Socket socket;
    private Thread thread;
    private final BlockingQueue<byte[]> queue = new ArrayBlockingQueue<>(256);

    public boolean isRunning() { return running; }
    public boolean isConnected() { return connected; }
    public String status() { return status; }
    public long bytesSent() { return sent; }
    public long lastSentMs() { return lastSentMs; }

    public synchronized void start() {
        if (running) return;
        running = true;
        sent = 0;
        thread = new Thread(this::loop, "ntrip-server");
        thread.setDaemon(true);
        thread.start();
    }

    public synchronized void stop() {
        running = false;
        Socket s = socket;
        if (s != null) try { s.close(); } catch (IOException ignored) {}
        if (thread != null) thread.interrupt();
        thread = null;
        connected = false;
        status = "Tidak aktif";
    }

    /** Called with every complete RTCM frame from the receiver. */
    public void offer(byte[] frame, int len) {
        if (!connected) return;
        byte[] c = new byte[len];
        System.arraycopy(frame, 0, c, 0, len);
        if (!queue.offer(c)) { queue.poll(); queue.offer(c); }
    }

    /** The request a caster expects from a source. */
    public static String request(String host, int port, String mount, String user, String pass, boolean rev2) {
        String m = mount.startsWith("/") ? mount : "/" + mount;
        if (!rev2) return "SOURCE " + (pass == null ? "" : pass) + " " + m + "\r\nSource-Agent: NTRIP SurveyRover/1.0\r\nSTR: \r\n\r\n";
        String auth = Base64.getEncoder().encodeToString(((user == null ? "" : user) + ":" + (pass == null ? "" : pass)).getBytes(StandardCharsets.UTF_8));
        return "POST " + m + " HTTP/1.1\r\nHost: " + host + ":" + port + "\r\nNtrip-Version: Ntrip/2.0\r\nUser-Agent: NTRIP SurveyRover/1.0\r\n"
                + "Authorization: Basic " + auth + "\r\nContent-Type: gnss/data\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
    }

    private static String readLine(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        int c;
        while ((c = in.read()) >= 0 && c != '\n') if (c != '\r') b.write(c);
        if (c < 0 && b.size() == 0) throw new IOException("Caster menutup koneksi");
        return b.toString("ISO-8859-1");
    }

    private void loop() {
        while (running) {
            try {
                status = "Menghubungkan ke " + host + ":" + port + "…";
                Socket s = new Socket();
                s.connect(new InetSocketAddress(host, port), 10000);
                s.setSoTimeout(15000);
                socket = s;
                OutputStream out = s.getOutputStream();
                InputStream in = s.getInputStream();
                out.write(request(host, port, mount, user, pass, rev2).getBytes(StandardCharsets.ISO_8859_1));
                out.flush();
                String first = readLine(in);
                if (!(first.startsWith("ICY 200") || first.startsWith("HTTP/1.1 200") || first.startsWith("HTTP/1.0 200")))
                    throw new IOException(first.contains("401") || first.toUpperCase().contains("BAD PASSWORD") ? "password / mountpoint ditolak" : "ditolak: " + first);
                if (first.startsWith("HTTP")) while (!readLine(in).isEmpty()) { /* headers */ }
                s.setSoTimeout(0);
                queue.clear();
                connected = true;
                status = "Mengirim ke " + host + "/" + mount;
                while (running) {
                    byte[] f = queue.poll(30, TimeUnit.SECONDS);
                    if (f == null) { status = "Terhubung, menunggu RTCM dari receiver…"; continue; }
                    if (rev2) {
                        out.write((Integer.toHexString(f.length) + "\r\n").getBytes(StandardCharsets.ISO_8859_1));
                        out.write(f);
                        out.write("\r\n".getBytes(StandardCharsets.ISO_8859_1));
                    } else out.write(f);
                    out.flush();
                    sent += f.length;
                    lastSentMs = System.currentTimeMillis();
                    status = "Mengirim ke " + host + "/" + mount;
                }
            } catch (InterruptedException e) {
                break;
            } catch (IOException e) {
                if (running) status = "Terputus (" + e.getMessage() + "), mencoba lagi…";
            } finally {
                connected = false;
                Socket s = socket;
                socket = null;
                if (s != null) try { s.close(); } catch (IOException ignored) {}
            }
            if (!running) break;
            try { Thread.sleep(5000); } catch (InterruptedException e) { break; }
        }
        if (!running) status = "Tidak aktif";
    }
}
