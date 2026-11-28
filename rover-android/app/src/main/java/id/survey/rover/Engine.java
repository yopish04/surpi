package id.survey.rover;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.BatteryManager;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;
import java.util.UUID;

import id.survey.rover.core.Averager;
import id.survey.rover.core.Geo;
import id.survey.rover.core.Geoid;
import id.survey.rover.core.Nmea;
import id.survey.rover.core.NtripClient;
import id.survey.rover.core.VerticalFit;

/**
 * Everything the rover does, independent of the screens: receiver link, NTRIP corrections,
 * point recording with averaging, stakeout targets and the server sync (with an offline queue,
 * so points measured without signal are uploaded later and never lost).
 */
public final class Engine {

    private static Engine instance;

    public static synchronized Engine get(Context c) {
        if (instance == null) instance = new Engine(c.getApplicationContext());
        return instance;
    }

    // ---------- settings ----------
    public static final class Settings {
        public String serverUrl = Defaults.SERVER_URL;
        public String token = "";
        public String roverName = "";
        public String jobId = "", jobName = "";
        public String jobCoord = "{}";
        public String btMac = "", btName = "";
        public String initCommands = "";
        public String ntripHost = "", ntripMount = "", ntripUser = "", ntripPass = "";
        public int ntripPort = 2101;
        public boolean ntripAuto = false;
        public double antHeight = 1.8;       // vertical, ground mark to antenna reference point (ARP), m
        public double antPco = 0.0;          // ARP to L1 phase centre, m (from the antenna table)
        public int heightMode = H_RECEIVER;  // used when the job does not set the heights
        public String geoidFile = "";        // "" = built-in EGM96 Indonesia, else a file in files/geoid/
        public int geoidInterp = 2;          // 0 bilinear, 1 quadratic, 2 bicubic spline
        public double stakeTol = 0.02;
        public String pointPrefix = "P";
        public int nextIndex = 1;
        public Averager.Limits lim = new Averager.Limits();
    }

    public static final int H_ELLIPSOID = 0, H_RECEIVER = 1, H_GEOID = 2;
    public static final String[] HEIGHT_LABELS = {"Tinggi elipsoid", "MSL dari receiver (geoid di receiver)", "File geoid di aplikasi"};
    public static final String[] INTERP_LABELS = {"Bilinear", "Quadratic", "Bi Cubic Spline"};
    public static final String BUILTIN_GEOID = "geoid/EGM96_Indonesia.gtx";

    public final Settings s = new Settings();
    private final Context ctx;
    private final SharedPreferences prefs;

    public final Nmea nmea = new Nmea();
    public final BluetoothLink bt;
    public final NtripClient ntrip;

    private volatile String btState = "Tidak terhubung";
    private volatile String syncState = "Belum sinkron";
    private volatile long lastSyncOkMs = 0;
    private volatile String message = "";

    // recording
    private Averager averager;
    private JSONObject recordMeta;
    private volatile String recordState = "";
    public interface RecordDone { void done(JSONObject point, String error); }
    private RecordDone recordCallback;

    // data
    private final List<JSONObject> design = new ArrayList<>();
    private final List<JSONObject> lines = new ArrayList<>();
    private final List<JSONObject> files = new ArrayList<>();

    private Thread syncThread;

    private Engine(Context c) {
        ctx = c;
        prefs = c.getSharedPreferences("rover", Context.MODE_PRIVATE);
        load();
        bt = new BluetoothLink(new BluetoothLink.Listener() {
            @Override public void onBytes(byte[] buf, int len) { nmea.feed(buf, 0, len); }
            @Override public void onState(String st, boolean connected) {
                btState = st;
                if (connected) sendInitCommands();
            }
        });
        ntrip = new NtripClient((data, len) -> bt.write(data, len), this::ggaForCaster, null);
        nmea.setListener(this::onEpoch);
        loadCache();
        startSync();
    }

    // ---------- persistence ----------
    /** A float preference as the decimal the user typed (0.03, not 0.029999999329447746). */
    private double pf(String key, float dflt) {
        return Double.parseDouble(Float.toString(prefs.getFloat(key, dflt)));
    }

    public synchronized void load() {
        s.serverUrl = prefs.getString("serverUrl", Defaults.SERVER_URL);
        s.token = prefs.getString("token", "");
        s.roverName = prefs.getString("roverName", "");
        s.jobId = prefs.getString("jobId", "");
        s.jobName = prefs.getString("jobName", "");
        s.jobCoord = prefs.getString("jobCoord", "{}");
        s.btMac = prefs.getString("btMac", "");
        s.btName = prefs.getString("btName", "");
        s.initCommands = prefs.getString("initCommands", "");
        s.ntripHost = prefs.getString("ntripHost", "");
        s.ntripPort = prefs.getInt("ntripPort", 2101);
        s.ntripMount = prefs.getString("ntripMount", "");
        s.ntripUser = prefs.getString("ntripUser", "");
        s.ntripPass = prefs.getString("ntripPass", "");
        s.ntripAuto = prefs.getBoolean("ntripAuto", false);
        s.antHeight = pf("antHeight", 1.8f);
        s.antPco = pf("antPco", 0f);
        s.heightMode = prefs.getInt("heightMode", prefs.getBoolean("heightMsl", true) ? H_RECEIVER : H_ELLIPSOID);
        s.geoidFile = prefs.getString("geoidFile", "");
        s.geoidInterp = prefs.getInt("geoidInterp", 2);
        s.stakeTol = pf("stakeTol", 0.02f);
        s.pointPrefix = prefs.getString("pointPrefix", "P");
        s.nextIndex = prefs.getInt("nextIndex", 1);
        s.lim.fixedOnly = prefs.getBoolean("fixedOnly", true);
        s.lim.maxHrms = pf("maxHrms", 0.03f);
        s.lim.maxVrms = pf("maxVrms", 0.05f);
        s.lim.maxPdop = pf("maxPdop", 4f);
        s.lim.minSats = prefs.getInt("minSats", 7);
        s.lim.maxAge = pf("maxAge", 10f);
        s.lim.requireGst = prefs.getBoolean("requireGst", false);
        s.lim.epochs = prefs.getInt("epochs", 5);
    }

    public synchronized void save() {
        prefs.edit()
                .putString("serverUrl", s.serverUrl).putString("token", s.token).putString("roverName", s.roverName)
                .putString("jobId", s.jobId).putString("jobName", s.jobName).putString("jobCoord", s.jobCoord)
                .putString("btMac", s.btMac).putString("btName", s.btName).putString("initCommands", s.initCommands)
                .putString("ntripHost", s.ntripHost).putInt("ntripPort", s.ntripPort).putString("ntripMount", s.ntripMount)
                .putString("ntripUser", s.ntripUser).putString("ntripPass", s.ntripPass).putBoolean("ntripAuto", s.ntripAuto)
                .putFloat("antHeight", (float) s.antHeight).putFloat("antPco", (float) s.antPco).putInt("heightMode", s.heightMode).putString("geoidFile", s.geoidFile).putInt("geoidInterp", s.geoidInterp)
                .putFloat("stakeTol", (float) s.stakeTol).putString("pointPrefix", s.pointPrefix).putInt("nextIndex", s.nextIndex)
                .putBoolean("fixedOnly", s.lim.fixedOnly).putFloat("maxHrms", (float) s.lim.maxHrms).putFloat("maxVrms", (float) s.lim.maxVrms)
                .putFloat("maxPdop", (float) s.lim.maxPdop).putInt("minSats", s.lim.minSats).putFloat("maxAge", (float) s.lim.maxAge)
                .putBoolean("requireGst", s.lim.requireGst).putInt("epochs", s.lim.epochs)
                .apply();
    }

    private File file(String name) { return new File(ctx.getFilesDir(), name); }

    static JSONArray readArray(File f) {
        try {
            if (!f.exists()) return new JSONArray();
            return new JSONArray(new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8));
        } catch (IOException | JSONException e) {
            return new JSONArray();
        }
    }

    static void writeArray(File f, JSONArray a) {
        File tmp = new File(f.getPath() + ".tmp");
        try (FileOutputStream o = new FileOutputStream(tmp)) {
            o.write(a.toString().getBytes(StandardCharsets.UTF_8));
            o.getFD().sync();
        } catch (IOException e) { return; }
        if (!tmp.renameTo(f)) { f.delete(); tmp.renameTo(f); }
    }

    private synchronized void loadCache() {
        design.clear(); lines.clear();
        if (s.jobId.isEmpty()) return;
        JSONArray d = readArray(file("design_" + s.jobId + ".json"));
        for (int i = 0; i < d.length(); i++) design.add(d.optJSONObject(i));
        JSONArray l = readArray(file("lines_" + s.jobId + ".json"));
        for (int i = 0; i < l.length(); i++) lines.add(l.optJSONObject(i));
    }

    // ---------- receiver ----------
    public String btState() { return btState; }

    public void connectReceiver(String mac, String name) {
        s.btMac = mac; s.btName = name; save();
        bt.connect(mac, name);
    }

    public void disconnectReceiver() { bt.disconnect(); btState = "Tidak terhubung"; }

    public void sendInitCommands() {
        if (s.initCommands == null || s.initCommands.trim().isEmpty()) return;
        for (String cmd : s.initCommands.split("\n")) {
            String c = cmd.trim();
            if (c.isEmpty()) continue;
            byte[] b = (c + "\r\n").getBytes(StandardCharsets.US_ASCII);
            bt.write(b, b.length);
            try { Thread.sleep(150); } catch (InterruptedException ignored) {}
        }
    }

    public void sendCommand(String c) {
        byte[] b = (c.trim() + "\r\n").getBytes(StandardCharsets.US_ASCII);
        bt.write(b, b.length);
    }

    private String ggaForCaster() {
        Nmea.Fix f = nmea.snapshot();
        if (!f.lastGga.isEmpty() && System.currentTimeMillis() - f.ggaAtMs < 5000) return f.lastGga;
        if (!Double.isNaN(f.lat)) return Nmea.makeGga(f.lat, f.lon, Double.isNaN(f.alt) ? 0 : f.alt, 1, f.satsUsed);
        return null;
    }

    public void startNtrip() {
        ntrip.stop();
        ntrip.host = s.ntripHost.trim(); ntrip.port = s.ntripPort; ntrip.mount = s.ntripMount.trim();
        ntrip.user = s.ntripUser; ntrip.pass = s.ntripPass;
        ntrip.start();
    }

    public void stopNtrip() { ntrip.stop(); }

    // ---------- positions ----------
    public Geo.Proj proj() {
        Geo.Proj p = projFrom(s.jobCoord);
        if (p != null) return p;
        Nmea.Fix f = nmea.snapshot();
        double lon = Double.isNaN(f.lon) ? 106.8 : f.lon;
        return Geo.Proj.tm3(Geo.Proj.tm3ZoneFor(lon));
    }

    /** Job coordinate system: {"type":"tm3","zone":"48.2"} | {"type":"utm","zone":48,"south":true} | {"type":"custom",...}. */
    public static Geo.Proj projFrom(String json) {
        try {
            JSONObject o = new JSONObject(json == null || json.isEmpty() ? "{}" : json);
            String t = o.optString("type", "");
            if (t.equals("tm3")) return Geo.Proj.tm3(o.getString("zone"));
            if (t.equals("utm")) return Geo.Proj.utm(o.getInt("zone"), o.optBoolean("south", true));
            if (t.equals("custom")) {
                Geo.Proj p = new Geo.Proj(o.optString("name", "Custom TM"), o.getDouble("cm"), o.optDouble("k", 1.0),
                        o.optDouble("fe", 500000), o.optDouble("fn", 0));
                p.lat0 = o.optDouble("lat0", 0);
                return p;
            }
        } catch (Exception ignored) {}
        return null;
    }

    // ---------- heights: ellipsoid / receiver MSL / geoid file, then the job's benchmark fit ----------

    /** The height settings in force: the job's (set by the drafter) or this phone's own. */
    public static final class HeightCfg {
        public int mode;
        public String file = "";      // "" = built-in
        public String fileId = "";    // server file id when the job names a file
        public int interp;
        public boolean fromJob;
        public VerticalFit vertical;  // benchmark fit of the job, or null
    }

    public static final class Height {
        public double z, zRaw, geoidN = Double.NaN;
        public String src = "";
    }

    private Geoid geoid;
    private String geoidKey = "";
    private volatile String geoidError = "";

    public synchronized HeightCfg heightCfg() {
        HeightCfg c = new HeightCfg();
        c.mode = s.heightMode; c.file = s.geoidFile; c.interp = s.geoidInterp;
        try {
            JSONObject o = new JSONObject(s.jobCoord == null || s.jobCoord.isEmpty() ? "{}" : s.jobCoord);
            JSONObject g = o.optJSONObject("geoid");
            if (g != null) {
                c.fromJob = true;
                String src = g.optString("source", "builtin");
                c.mode = src.equals("ellipsoid") ? H_ELLIPSOID : src.equals("receiver") ? H_RECEIVER : H_GEOID;
                c.file = src.equals("file") ? g.optString("file_name", "") : "";
                c.fileId = src.equals("file") ? g.optString("file_id", "") : "";
                String m = g.optString("mode", "bicubic");
                c.interp = m.equals("bilinear") ? 0 : m.equals("quadratic") ? 1 : 2;
            }
            JSONObject v = o.optJSONObject("vertical");
            if (v != null) {
                VerticalFit f = new VerticalFit();
                f.dh = v.optDouble("dh", 0); f.northPpm = v.optDouble("north_ppm", 0); f.eastPpm = v.optDouble("east_ppm", 0);
                f.n0 = v.optDouble("n0", 0); f.e0 = v.optDouble("e0", 0); f.count = v.optInt("count", 0); f.rms = v.optDouble("rms", Double.NaN);
                c.vertical = f;
            }
        } catch (Exception ignored) {}
        return c;
    }

    private File geoidDir() {
        File d = new File(ctx.getFilesDir(), "geoid");
        if (!d.exists()) d.mkdirs();
        return d;
    }

    public synchronized List<String> geoidFiles() {
        List<String> out = new ArrayList<>();
        String[] names = geoidDir().list();
        if (names != null) for (String n : names) out.add(n);
        java.util.Collections.sort(out);
        return out;
    }

    /** Check and keep a geoid file (from the phone or the server). Returns its description. */
    public String importGeoid(String name, byte[] data) throws IOException {
        String clean = name.replaceAll("[\\/:*?\"<>|]", "_");
        Geoid g = Geoid.read(clean, data);
        File f = new File(geoidDir(), clean);
        try (FileOutputStream o = new FileOutputStream(f)) { o.write(data); }
        synchronized (this) { geoidKey = ""; }
        return g.describe();
    }

    public void downloadGeoid(String fileId, String name) throws IOException {
        JSONObject o = api().callObject("get_file", ServerApi.p("p_id", fileId));
        byte[] data = java.util.Base64.getDecoder().decode(o.optString("content_b64").replaceAll("\\s", ""));
        importGeoid(name, data);
    }

    private synchronized Geoid loadedGeoid(HeightCfg c) {
        String key = c.file.isEmpty() ? "builtin" : c.file;
        if (key.equals(geoidKey)) return geoid;
        geoidKey = key;
        geoid = null;
        try {
            byte[] data;
            if (c.file.isEmpty()) {
                try (java.io.InputStream in = ctx.getAssets().open(BUILTIN_GEOID)) { data = Geoid.readAll(in); }
                geoid = Geoid.read("EGM96_Indonesia.gtx", data);
                geoid.name = "EGM96 bawaan (Indonesia)";
            } else {
                File f = new File(geoidDir(), c.file);
                if (!f.exists()) { geoidError = "File geoid " + c.file + " belum ada di HP"; geoidKey = ""; return null; }
                geoid = Geoid.read(c.file, Files.readAllBytes(f.toPath()));
            }
            geoidError = "";
        } catch (IOException e) {
            geoidError = "File geoid tidak terbaca: " + e.getMessage();
        }
        return geoid;
    }

    /** Ground height of the mark under the pole at an antenna position. */
    public Height height(double lat, double lon, double ellH, double mslAlt, double n, double e) {
        HeightCfg c = heightCfg();
        double ant = s.antHeight + s.antPco;
        Height h = new Height();
        if (c.mode == H_GEOID) {
            Geoid g = loadedGeoid(c);
            double gn = g == null ? Double.NaN : g.undulation(lat, lon, Geoid.Mode.values()[Math.max(0, Math.min(2, c.interp))]);
            if (!Double.isNaN(gn)) {
                h.geoidN = gn; h.zRaw = ellH - gn - ant; h.src = "geoid";
            } else {
                h.zRaw = (Double.isNaN(mslAlt) ? ellH : mslAlt) - ant;
                h.src = Double.isNaN(mslAlt) ? "elipsoid (geoid tidak tersedia)" : "receiver (di luar grid geoid)";
            }
        } else if (c.mode == H_RECEIVER && !Double.isNaN(mslAlt)) {
            h.zRaw = mslAlt - ant; h.geoidN = ellH - mslAlt; h.src = "receiver";
        } else {
            h.zRaw = ellH - ant; h.src = "elipsoid";
        }
        h.z = h.zRaw + (c.vertical == null ? 0 : c.vertical.correction(n, e));
        return h;
    }

    /** Geoid undulation N at a position with the geoid file in force (job or phone), NaN outside it. */
    public double geoidN(double lat, double lon) {
        HeightCfg c = heightCfg();
        Geoid g = loadedGeoid(c);
        return g == null ? Double.NaN : g.undulation(lat, lon, Geoid.Mode.values()[Math.max(0, Math.min(2, c.interp))]);
    }

    /** Human-readable state of the height settings, with N at the current position. */
    public String heightStatus() {
        HeightCfg c = heightCfg();
        StringBuilder sb = new StringBuilder();
        sb.append(c.fromJob ? "Diatur drafter: " : "Setelan HP: ").append(HEIGHT_LABELS[c.mode]);
        if (c.mode == H_GEOID) {
            Geoid g = loadedGeoid(c);
            sb.append("\n").append(g == null ? geoidError : g.name).append(" · ").append(INTERP_LABELS[Math.max(0, Math.min(2, c.interp))]);
            Nmea.Fix f = nmea.snapshot();
            if (g != null && !Double.isNaN(f.lat)) {
                double gn = g.undulation(f.lat, f.lon, Geoid.Mode.values()[Math.max(0, Math.min(2, c.interp))]);
                sb.append(Double.isNaN(gn) ? "\nPosisi di luar grid geoid" : String.format(Locale.US, "\nN di posisi sekarang: %.3f m", gn));
            }
        }
        if (c.vertical != null) {
            sb.append(String.format(Locale.US, "\nKalibrasi BM pekerjaan: %+.3f m, U %.1f ppm, T %.1f ppm (%d BM, rms %.3f m)",
                    c.vertical.dh, c.vertical.northPpm, c.vertical.eastPpm, c.vertical.count, c.vertical.rms));
        }
        return sb.toString();
    }

    /** When the job names a geoid file on the server that this phone does not have yet, fetch it. */
    private void ensureJobGeoid() {
        HeightCfg c = heightCfg();
        if (c.mode != H_GEOID || c.file.isEmpty() || c.fileId.isEmpty()) return;
        if (new File(geoidDir(), c.file).exists()) return;
        try { downloadGeoid(c.fileId, c.file); } catch (IOException e) { geoidError = "Gagal mengunduh geoid: " + e.getMessage(); }
    }

    /** Current ground position {n, e, z} in the job grid, or null without a position. */
    public double[] currentGrid() {
        Nmea.Fix f = nmea.snapshot();
        if (Double.isNaN(f.lat) || f.quality == 0) return null;
        double[] ne = Geo.toGrid(proj(), f.lat, f.lon);
        return new double[]{ne[0], ne[1], height(f.lat, f.lon, f.ellH(), f.alt, ne[0], ne[1]).z};
    }

    public boolean positionFresh() {
        Nmea.Fix f = nmea.snapshot();
        return f.quality > 0 && System.currentTimeMillis() - f.ggaAtMs < 3000;
    }

    // ---------- recording ----------
    public String recordState() { return recordState; }
    public synchronized boolean recording() { return averager != null; }

    public synchronized String nextName() { return s.pointPrefix + s.nextIndex; }

    public synchronized void startRecord(String name, String code, String kind, String target, RecordDone cb) {
        averager = new Averager(s.lim);
        recordMeta = new JSONObject();
        try {
            recordMeta.put("name", name).put("code", code).put("kind", kind);
            if (target != null) recordMeta.put("target_name", target);
        } catch (JSONException ignored) {}
        recordCallback = cb;
        recordState = "Menunggu epoch 1/" + s.lim.epochs;
    }

    public synchronized void cancelRecord() {
        averager = null;
        recordState = "Dibatalkan";
    }

    private void onEpoch(Nmea.Fix f) {
        JSONObject done = null;
        RecordDone cb = null;
        synchronized (this) {
            if (averager == null) return;
            boolean okEpoch = averager.add(f, System.currentTimeMillis());
            if (!okEpoch) {
                recordState = "Menunggu: " + averager.lastReason();
                return;
            }
            recordState = "Epoch " + averager.count() + "/" + s.lim.epochs;
            if (!averager.done()) return;
            done = buildPoint(averager.result());
            averager = null;
            cb = recordCallback;
            recordState = "Tersimpan";
        }
        storePoint(done);
        if (cb != null) cb.done(done, null);
    }

    private static String isoNow() {
        SimpleDateFormat f = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.US);
        f.setTimeZone(TimeZone.getTimeZone("UTC"));
        return f.format(new Date());
    }

    /** JSON cannot hold NaN: unknown values are sent as null. */
    static Object num(double v) { return Double.isNaN(v) || Double.isInfinite(v) ? JSONObject.NULL : (Object) v; }

    private JSONObject buildPoint(Averager.Result r) {
        JSONObject p = new JSONObject();
        try {
            double[] ne = Geo.toGrid(proj(), r.lat, r.lon);
            Height hh = height(r.lat, r.lon, r.h, r.alt, ne[0], ne[1]);
            double z = hh.z;
            p.put("uid", UUID.randomUUID().toString());
            p.put("name", recordMeta.optString("name"));
            p.put("code", recordMeta.optString("code"));
            p.put("kind", recordMeta.optString("kind", "survey"));
            p.put("n", ne[0]).put("e", ne[1]).put("z", z).put("z_raw", hh.zRaw).put("geoid_n", num(hh.geoidN)).put("height_src", hh.src);
            p.put("lat", r.lat).put("lon", r.lon).put("h", r.h - s.antHeight - s.antPco);
            p.put("ant_height", s.antHeight);
            p.put("solution", r.quality).put("hrms", num(r.hrms)).put("vrms", num(r.vrms)).put("pdop", num(r.pdop));
            p.put("sats", r.sats).put("epochs", r.epochs);
            p.put("sd_n", r.sdN).put("sd_e", r.sdE).put("sd_h", r.sdH);
            p.put("measured_at", isoNow());
            p.put("job_id", s.jobId);
            String target = recordMeta.optString("target_name", "");
            if (!target.isEmpty()) {
                p.put("target_name", target);
                JSONObject t = findDesign(target);
                if (t != null) {
                    p.put("dn", ne[0] - t.optDouble("n"));
                    p.put("de", ne[1] - t.optDouble("e"));
                    if (!t.isNull("z") && t.has("z")) p.put("dz", z - t.optDouble("z"));
                }
            }
            p.put("synced", false);
        } catch (JSONException ignored) {}
        return p;
    }

    private synchronized void storePoint(JSONObject p) {
        String name = p.optString("name");
        // keep the trailing number going (P12 -> P13)
        int i = name.length();
        while (i > 0 && Character.isDigit(name.charAt(i - 1))) i--;
        if (i < name.length()) {
            try {
                s.pointPrefix = name.substring(0, i);
                s.nextIndex = Integer.parseInt(name.substring(i)) + 1;
            } catch (NumberFormatException ignored) { s.nextIndex++; }
        } else {
            s.nextIndex++;
        }
        save();
        File f = file("points_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json");
        JSONArray all = readArray(f);
        all.put(p);
        writeArray(f, all);
        JSONArray q = readArray(file("queue.json"));
        q.put(p);
        writeArray(file("queue.json"), q);
    }

    public synchronized boolean nameExists(String name) {
        JSONArray all = readArray(file("points_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json"));
        for (int i = 0; i < all.length(); i++) if (name.equals(all.optJSONObject(i).optString("name"))) return true;
        return false;
    }

    public synchronized JSONArray localPoints() {
        return readArray(file("points_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json"));
    }

    public synchronized int pendingCount() { return readArray(file("queue.json")).length(); }

    // ---------- design data ----------
    public synchronized List<JSONObject> designPoints() { return new ArrayList<>(design); }
    public synchronized List<JSONObject> designLines() { return new ArrayList<>(lines); }
    public synchronized List<JSONObject> files() { return new ArrayList<>(files); }

    /** Training / screenshot mode only (debug builds): design data kept in memory, never saved or uploaded. */
    public synchronized void demoDesign(List<JSONObject> d, List<JSONObject> l) {
        design.clear(); design.addAll(d);
        lines.clear(); lines.addAll(l);
    }

    public synchronized JSONObject findDesign(String name) {
        for (JSONObject d : design) if (name.equals(d.optString("name"))) return d;
        return null;
    }

    // ---------- server ----------
    public ServerApi api() { return new ServerApi(s.serverUrl, Defaults.ANON_KEY, s.token); }
    public String syncState() { return syncState; }
    public long lastSyncOkMs() { return lastSyncOkMs; }
    public String message() { return message; }

    public synchronized void selectJob(String id, String name, String coordJson) {
        s.jobId = id; s.jobName = name; s.jobCoord = coordJson == null ? "{}" : coordJson;
        geoidKey = "";
        save();
        loadCache();
    }

    /** Download design points, lines and the file list of the current job. */
    public void refreshDesign() throws IOException {
        if (s.jobId.isEmpty() || s.token.isEmpty()) return;
        ServerApi a = api();
        JSONArray d = a.callArray("list_design_points", ServerApi.p("p_job", s.jobId));
        JSONArray l = a.callArray("list_design_lines", ServerApi.p("p_job", s.jobId));
        JSONArray fl = a.callArray("list_files", ServerApi.p("p_job", s.jobId));
        JSONArray js = a.callArray("list_jobs", null);
        synchronized (this) {
            // the drafter may have changed the job's coordinate / height settings
            for (int i = 0; i < js.length(); i++) {
                JSONObject j = js.optJSONObject(i);
                if (s.jobId.equals(j.optString("id"))) {
                    JSONObject coord = j.optJSONObject("coord");
                    String cs = coord == null ? "{}" : coord.toString();
                    if (!cs.equals(s.jobCoord) || !s.jobName.equals(j.optString("name"))) {
                        s.jobCoord = cs; s.jobName = j.optString("name"); save();
                    }
                }
            }
            writeArray(file("design_" + s.jobId + ".json"), d);
            writeArray(file("lines_" + s.jobId + ".json"), l);
            design.clear(); for (int i = 0; i < d.length(); i++) design.add(d.optJSONObject(i));
            lines.clear(); for (int i = 0; i < l.length(); i++) lines.add(l.optJSONObject(i));
            files.clear(); for (int i = 0; i < fl.length(); i++) files.add(fl.optJSONObject(i));
        }
    }

    /** Upload queued points; points are grouped per job and removed from the queue once accepted. */
    public void flushQueue() throws IOException {
        JSONArray q;
        synchronized (this) { q = readArray(file("queue.json")); }
        if (q.length() == 0 || s.token.isEmpty()) return;
        java.util.Map<String, JSONArray> byJob = new java.util.LinkedHashMap<>();
        for (int i = 0; i < q.length(); i++) {
            JSONObject p = q.optJSONObject(i);
            String job = p.optString("job_id", "");
            if (job.isEmpty()) continue; // measured before a job was chosen: stays local
            JSONArray arr = byJob.get(job);
            if (arr == null) { arr = new JSONArray(); byJob.put(job, arr); }
            arr.put(p);
        }
        java.util.Set<String> accepted = new java.util.HashSet<>();
        for (java.util.Map.Entry<String, JSONArray> en : byJob.entrySet()) {
            JSONArray res = api().callArray("rover_add_points", ServerApi.p("p_job", en.getKey(), "p_points", en.getValue()));
            for (int i = 0; i < res.length(); i++) accepted.add(res.optString(i));
        }
        synchronized (this) {
            JSONArray now = readArray(file("queue.json"));
            JSONArray keep = new JSONArray();
            for (int i = 0; i < now.length(); i++) {
                JSONObject p = now.optJSONObject(i);
                if (!accepted.contains(p.optString("uid"))) keep.put(p);
            }
            writeArray(file("queue.json"), keep);
            if (!accepted.isEmpty()) markSynced(accepted);
        }
    }

    private void markSynced(java.util.Set<String> uids) {
        File[] fs = ctx.getFilesDir().listFiles((dir, n) -> n.startsWith("points_") && n.endsWith(".json"));
        if (fs == null) return;
        for (File f : fs) {
            JSONArray a = readArray(f);
            boolean changed = false;
            for (int i = 0; i < a.length(); i++) {
                JSONObject p = a.optJSONObject(i);
                if (uids.contains(p.optString("uid")) && !p.optBoolean("synced")) {
                    try { p.put("synced", true); } catch (JSONException ignored) {}
                    changed = true;
                }
            }
            if (changed) writeArray(f, a);
        }
    }

    private int battery() {
        try {
            BatteryManager bm = (BatteryManager) ctx.getSystemService(Context.BATTERY_SERVICE);
            return bm == null ? -1 : bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY);
        } catch (Exception e) { return -1; }
    }

    private void pushStatus() throws IOException {
        if (s.jobId.isEmpty() || s.token.isEmpty()) return;
        Nmea.Fix f = nmea.snapshot();
        if (Double.isNaN(f.lat) || System.currentTimeMillis() - f.ggaAtMs > 10000) return;
        double[] ne = Geo.toGrid(proj(), f.lat, f.lon);
        JSONObject st = new JSONObject();
        try {
            st.put("lat", f.lat).put("lon", f.lon).put("h", f.ellH()).put("n", ne[0]).put("e", ne[1])
              .put("z", height(f.lat, f.lon, f.ellH(), f.alt, ne[0], ne[1]).z).put("solution", f.quality).put("sats", f.satsUsed)
              .put("ant_height", s.antHeight).put("battery", battery())
              .put("receiver", s.btName + " / " + Build.MODEL);
            if (!Double.isNaN(f.hrms)) st.put("hrms", f.hrms);
            if (!Double.isNaN(f.vrms)) st.put("vrms", f.vrms);
            if (!Double.isNaN(f.pdop)) st.put("pdop", f.pdop);
            if (!Double.isNaN(f.age)) st.put("age", f.age);
        } catch (JSONException ignored) {}
        api().call("rover_push_status", ServerApi.p("p_job", s.jobId, "p", st));
    }

    private void startSync() {
        syncThread = new Thread(() -> {
            long lastDesign = 0;
            while (true) {
                try {
                    if (!s.token.isEmpty()) {
                        pushStatus();
                        flushQueue();
                        long now = System.currentTimeMillis();
                        if (now - lastDesign > 60000) { refreshDesign(); lastDesign = now; }
                        ensureJobGeoid();
                        lastSyncOkMs = now;
                        int pend = pendingCount();
                        syncState = pend == 0 ? "Sinkron OK" : pend + " titik menunggu upload";
                    } else {
                        syncState = "Token belum diisi";
                    }
                } catch (ServerApi.ServerException e) {
                    syncState = "Server: " + e.getMessage();
                } catch (IOException e) {
                    syncState = "Offline (" + pendingCount() + " titik antre)";
                } catch (Exception e) {
                    syncState = "Error: " + e.getMessage();
                }
                try { Thread.sleep(3000); } catch (InterruptedException e) { return; }
            }
        }, "sync");
        syncThread.setDaemon(true);
        syncThread.start();
    }

    public void setMessage(String m) { message = m; }

    /** CSV of the job's local points (for sharing / backup). */
    public String csv() {
        StringBuilder sb = new StringBuilder("Nama,Kode,Northing,Easting,Elevasi,Lintang,Bujur,TinggiElipsoid,TinggiAntena,Solusi,HRMS,VRMS,PDOP,Sat,Epoch,Jenis,Target,dN,dE,dZ,Waktu,Sinkron\n");
        JSONArray a = localPoints();
        for (int i = 0; i < a.length(); i++) {
            JSONObject p = a.optJSONObject(i);
            sb.append(String.format(Locale.US, "%s,%s,%.4f,%.4f,%.4f,%.9f,%.9f,%.4f,%.3f,%s,%.3f,%.3f,%.1f,%d,%d,%s,%s,%s,%s,%s,%s,%s\n",
                    p.optString("name"), p.optString("code"), p.optDouble("n"), p.optDouble("e"), p.optDouble("z"),
                    p.optDouble("lat"), p.optDouble("lon"), p.optDouble("h"), p.optDouble("ant_height"),
                    Nmea.qualityLabel(p.optInt("solution")), p.optDouble("hrms"), p.optDouble("vrms"), p.optDouble("pdop"),
                    p.optInt("sats"), p.optInt("epochs"), p.optString("kind"), p.optString("target_name", ""),
                    p.has("dn") && !p.isNull("dn") ? String.format(Locale.US, "%.3f", p.optDouble("dn")) : "",
                    p.has("de") ? String.format(Locale.US, "%.3f", p.optDouble("de")) : "",
                    p.has("dz") ? String.format(Locale.US, "%.3f", p.optDouble("dz")) : "",
                    p.optString("measured_at"), p.optBoolean("synced") ? "ya" : "belum"));
        }
        return sb.toString();
    }
}
