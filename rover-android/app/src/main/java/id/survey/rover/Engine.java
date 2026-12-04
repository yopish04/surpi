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

import id.survey.rover.core.Antenna;
import id.survey.rover.core.Averager;
import id.survey.rover.core.Dxf;
import id.survey.rover.core.Geo;
import id.survey.rover.core.Geoid;
import id.survey.rover.core.Helmert2D;
import id.survey.rover.core.Nmea;
import id.survey.rover.core.NtripServer;
import id.survey.rover.core.Rtcm3;
import id.survey.rover.core.Ubx;
import id.survey.rover.core.Unicore;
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
        public double antPco = 0.0;          // ARP to L1 phase centre, m (from the antenna model)
        public int antMethod = 0;            // Antenna.VERTICAL_ARP / SLANT_LINE / VERTICAL_LINE
        public double antMeasured = 1.8;     // what was measured in the field, m
        public String antModel = "";         // antenna model name, "" = none (R = H = L1 = 0)
        public int baseAntMethod = 1;        // tripod antenna (base and static): slant by default
        public double baseAntMeasured = 1.5;
        public String baseAntModel = "";
        public int heightMode = H_RECEIVER;  // used when the job does not set the heights
        public String geoidFile = "";        // "" = built-in EGM96 Indonesia, else a file in files/geoid/
        public int geoidInterp = 2;          // 0 bilinear, 1 quadratic, 2 bicubic spline
        public double stakeTol = 0.02;
        public String pointPrefix = "P";
        public int nextIndex = 1;
        public Averager.Limits lim = new Averager.Limits();
        public int geomType = 0;             // survey page: 0 point, 1 line, 2 polygon
        public String feature = "";          // current line / polygon name
        public int featureSeq = 1;
        public int autoMode = 1;             // auto record: 1 every X metres, 2 every X seconds
        public double autoValue = 2.0;
        public boolean showBasemap = true;
        public String hiddenLayers = "";     // base map layers switched off, separated by \n
        public double roadStart = 0, roadInterval = 25, roadOffset = 0, roadFall = 0;
        public int rxProfile = 0;            // 0 any brand (NMEA), 1 u-blox F9, 2 Unicore UM9xx
        public int rxPort = 0;               // u-blox port: 0 all UARTs + USB, 1 UART1, 2 UART2, 3 USB
        public int rxRate = 1;               // Hz
        public boolean rxSave = false;       // keep the settings after power off
        public int svinDur = 120;            // s
        public double svinAcc = 2.0;         // m
        public String tcpAddr = "";          // host:port of a WiFi / TCP receiver
        public String nsHost = "", nsMount = "", nsUser = "", nsPass = "";
        public int nsPort = 2101;
        public boolean nsRev2 = false;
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
            @Override public void onBytes(byte[] buf, int len) {
                nmea.feed(buf, 0, len);
                bin.feed(buf, len);
                rawWrite(buf, len);
            }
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
        s.antMethod = prefs.getInt("antMethod", 0);
        s.antMeasured = pf("antMeasured", (float) s.antHeight);
        s.antModel = prefs.getString("antModel", "");
        s.baseAntMethod = prefs.getInt("baseAntMethod", 1);
        s.baseAntMeasured = pf("baseAntMeasured", 1.5f);
        s.baseAntModel = prefs.getString("baseAntModel", "");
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
        s.geomType = prefs.getInt("geomType", 0);
        s.feature = prefs.getString("feature", "");
        s.featureSeq = prefs.getInt("featureSeq", 1);
        s.autoMode = prefs.getInt("autoMode", 1);
        s.autoValue = pf("autoValue", 2f);
        s.showBasemap = prefs.getBoolean("showBasemap", true);
        s.hiddenLayers = prefs.getString("hiddenLayers", "");
        s.roadStart = pf("roadStart", 0f); s.roadInterval = pf("roadInterval", 25f);
        s.roadOffset = pf("roadOffset", 0f); s.roadFall = pf("roadFall", 0f);
        s.rxProfile = prefs.getInt("rxProfile", 0); s.rxPort = prefs.getInt("rxPort", 0); s.rxRate = prefs.getInt("rxRate", 1);
        s.rxSave = prefs.getBoolean("rxSave", false); s.svinDur = prefs.getInt("svinDur", 120); s.svinAcc = pf("svinAcc", 2f);
        s.tcpAddr = prefs.getString("tcpAddr", "");
        s.nsHost = prefs.getString("nsHost", ""); s.nsPort = prefs.getInt("nsPort", 2101); s.nsMount = prefs.getString("nsMount", "");
        s.nsUser = prefs.getString("nsUser", ""); s.nsPass = prefs.getString("nsPass", ""); s.nsRev2 = prefs.getBoolean("nsRev2", false);
    }

    public synchronized void save() {
        prefs.edit()
                .putString("serverUrl", s.serverUrl).putString("token", s.token).putString("roverName", s.roverName)
                .putString("jobId", s.jobId).putString("jobName", s.jobName).putString("jobCoord", s.jobCoord)
                .putString("btMac", s.btMac).putString("btName", s.btName).putString("initCommands", s.initCommands)
                .putString("ntripHost", s.ntripHost).putInt("ntripPort", s.ntripPort).putString("ntripMount", s.ntripMount)
                .putString("ntripUser", s.ntripUser).putString("ntripPass", s.ntripPass).putBoolean("ntripAuto", s.ntripAuto)
                .putFloat("antHeight", (float) s.antHeight).putFloat("antPco", (float) s.antPco)
                .putInt("antMethod", s.antMethod).putFloat("antMeasured", (float) s.antMeasured).putString("antModel", s.antModel)
                .putInt("baseAntMethod", s.baseAntMethod).putFloat("baseAntMeasured", (float) s.baseAntMeasured).putString("baseAntModel", s.baseAntModel).putInt("heightMode", s.heightMode).putString("geoidFile", s.geoidFile).putInt("geoidInterp", s.geoidInterp)
                .putFloat("stakeTol", (float) s.stakeTol).putString("pointPrefix", s.pointPrefix).putInt("nextIndex", s.nextIndex)
                .putBoolean("fixedOnly", s.lim.fixedOnly).putFloat("maxHrms", (float) s.lim.maxHrms).putFloat("maxVrms", (float) s.lim.maxVrms)
                .putFloat("maxPdop", (float) s.lim.maxPdop).putInt("minSats", s.lim.minSats).putFloat("maxAge", (float) s.lim.maxAge)
                .putBoolean("requireGst", s.lim.requireGst).putInt("epochs", s.lim.epochs)
                .putInt("geomType", s.geomType).putString("feature", s.feature).putInt("featureSeq", s.featureSeq)
                .putInt("autoMode", s.autoMode).putFloat("autoValue", (float) s.autoValue)
                .putBoolean("showBasemap", s.showBasemap).putString("hiddenLayers", s.hiddenLayers)
                .putFloat("roadStart", (float) s.roadStart).putFloat("roadInterval", (float) s.roadInterval)
                .putFloat("roadOffset", (float) s.roadOffset).putFloat("roadFall", (float) s.roadFall)
                .putInt("rxProfile", s.rxProfile).putInt("rxPort", s.rxPort).putInt("rxRate", s.rxRate).putBoolean("rxSave", s.rxSave)
                .putInt("svinDur", s.svinDur).putFloat("svinAcc", (float) s.svinAcc).putString("tcpAddr", s.tcpAddr)
                .putString("nsHost", s.nsHost).putInt("nsPort", s.nsPort).putString("nsMount", s.nsMount)
                .putString("nsUser", s.nsUser).putString("nsPass", s.nsPass).putBoolean("nsRev2", s.nsRev2)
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

    // ---------- receiver modes (u-blox / Unicore), base → caster, raw logging ----------
    public final NtripServer ntripSrv = new NtripServer();
    public final Rtcm3 bin = new Rtcm3(new Rtcm3.Listener() {
        @Override public void onRtcm(int type, byte[] frame, int len) { ntripSrv.offer(frame, len); }
        @Override public void onUbx(int cls, int id, byte[] p) {
            if (cls == 0x05 && p.length >= 2) rxLog((id == 1 ? "Diterima receiver (ACK): " : "DITOLAK receiver (NAK): ") + Ubx.name(p[0] & 0xff, p[1] & 0xff));
            else if (cls == 0x01 && id == 0x3B) svin = Ubx.svin(p);
        }
    });
    private volatile double[] svin;
    private final java.util.LinkedList<String> rxLog = new java.util.LinkedList<>();
    public static final String[] RX_PROFILES = {"Semua merek (NMEA saja)", "u-blox ZED-F9P / F9R", "Unicore UM980 / UM982 / UM960"};

    private synchronized void rxLog(String m) {
        rxLog.addFirst(new SimpleDateFormat("HH:mm:ss", Locale.US).format(new Date()) + "  " + m);
        while (rxLog.size() > 8) rxLog.removeLast();
    }

    public synchronized String rxLogText() { return android.text.TextUtils.join("\n", rxLog); }

    /** u-blox survey-in progress {duration s, accuracy m, observations, valid, active}, or null. */
    public double[] svin() { return svin; }

    private int layers() { return Ubx.LAYER_RAM | Ubx.LAYER_BBR | (s.rxSave ? Ubx.LAYER_FLASH : 0); }

    private String sendUbx(java.util.Map<String, Long> cfg, String what) {
        if (!bt.isConnected()) return "Receiver belum terhubung";
        for (byte[] f : Ubx.valset(layers(), cfg)) { bt.write(f, f.length); try { Thread.sleep(120); } catch (InterruptedException ignored) {} }
        rxLog("Dikirim: " + what + " (" + cfg.size() + " setelan)");
        return null;
    }

    private String sendLines(List<String> cmds, String what) {
        if (!bt.isConnected()) return "Receiver belum terhubung";
        for (String c : cmds) { sendCommand(c); try { Thread.sleep(150); } catch (InterruptedException ignored) {} }
        rxLog("Dikirim: " + what + " (" + cmds.size() + " perintah)");
        return null;
    }

    /** Returns a problem text, or null when the commands were sent. */
    public String applyRover() {
        svin = null;
        switch (s.rxProfile) {
            case 1: return sendUbx(Ubx.rover(s.rxPort, s.rxRate), "mode Rover");
            case 2: return sendLines(Unicore.rover(s.rxRate, s.rxSave), "mode Rover");
            default: return "Pilih merek/chip receiver dulu; untuk merek lain atur mode lewat aplikasi bawaan receiver";
        }
    }

    public String applyBaseSurveyIn() {
        svin = null;
        bin.reset();
        switch (s.rxProfile) {
            case 1: return sendUbx(Ubx.baseSurveyIn(s.rxPort, s.svinDur, s.svinAcc), "Base survey-in " + s.svinDur + " s");
            case 2: return sendLines(Unicore.baseSurveyIn(s.svinDur, s.svinAcc, s.svinAcc * 1.5, s.rxSave), "Base survey-in " + s.svinDur + " s");
            default: return "Pilih merek/chip receiver dulu";
        }
    }

    /** Base on a known point: latitude, longitude (deg) and ellipsoidal height of the antenna (m). */
    public String applyBaseFixed(double lat, double lon, double hEll) {
        svin = null;
        bin.reset();
        switch (s.rxProfile) {
            case 1: return sendUbx(Ubx.baseFixed(s.rxPort, lat, lon, hEll, 0.02), String.format(Locale.US, "Base tetap %.8f, %.8f, %.3f", lat, lon, hEll));
            case 2: return sendLines(Unicore.baseFixed(lat, lon, hEll, s.rxSave), String.format(Locale.US, "Base tetap %.8f, %.8f, %.3f", lat, lon, hEll));
            default: return "Pilih merek/chip receiver dulu";
        }
    }

    public void startNtripServer() {
        ntripSrv.host = s.nsHost; ntripSrv.port = s.nsPort; ntripSrv.mount = s.nsMount;
        ntripSrv.user = s.nsUser; ntripSrv.pass = s.nsPass; ntripSrv.rev2 = s.nsRev2;
        ntripSrv.start();
    }

    // raw (static) logging
    private java.io.OutputStream raw;
    private File rawFile;
    private long rawStart, rawBytes;

    File rawDir() {
        File d = new File(ctx.getFilesDir(), "raw");
        if (!d.exists()) d.mkdirs();
        return d;
    }

    private void rawWrite(byte[] b, int len) {
        boolean failed = false;
        synchronized (this) {
            if (raw == null) return;
            try { raw.write(b, 0, len); rawBytes += len; } catch (IOException e) { failed = true; }
        }
        if (failed) stopRaw();
    }

    public synchronized boolean rawOn() { return raw != null; }
    public synchronized String rawState() {
        if (raw == null) return "Tidak merekam";
        long sec = (System.currentTimeMillis() - rawStart) / 1000;
        return String.format(Locale.US, "Merekam %s · %02d:%02d:%02d · %.1f KB", rawFile.getName(), sec / 3600, sec / 60 % 60, sec % 60, rawBytes / 1024.0);
    }

    /** Start a static session: switch on raw output (u-blox / Unicore) and write every byte from the receiver to a file. */
    public String startRaw(String point, double antH, String antText) {
        String err = null;
        if (s.rxProfile == 1) err = sendUbx(Ubx.staticRaw(s.rxPort, true, s.rxRate), "data mentah RAWX/SFRBX");
        else if (s.rxProfile == 2) err = sendLines(Unicore.staticRaw(true, s.rxRate), "data mentah RTCM MSM7");
        if (err != null && s.rxProfile != 0) return err;
        String ext = s.rxProfile == 1 ? "ubx" : s.rxProfile == 2 ? "rtcm3" : "raw";
        String nm = (point == null || point.trim().isEmpty() ? "STATIK" : point.trim()).replaceAll("[^A-Za-z0-9_-]", "_")
                + "_" + new SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(new Date()) + "." + ext;
        synchronized (this) {
            try {
                rawFile = new File(rawDir(), nm);
                raw = new java.io.BufferedOutputStream(new FileOutputStream(rawFile), 65536);
                rawStart = System.currentTimeMillis(); rawBytes = 0;
                JSONObject meta = new JSONObject().put("point", point).put("antenna_height_arp", antH).put("antenna", antText).put("receiver", RX_PROFILES[s.rxProfile])
                        .put("start", isoNow()).put("job", s.jobName);
                try (FileOutputStream o = new FileOutputStream(new File(rawDir(), nm + ".json"))) { o.write(meta.toString(1).getBytes(StandardCharsets.UTF_8)); }
            } catch (Exception e) { raw = null; return "Tidak bisa membuat file: " + e.getMessage(); }
        }
        return null;
    }

    public void stopRaw() {
        synchronized (this) {
            if (raw == null) return;
            try { raw.close(); } catch (IOException ignored) {}
            raw = null;
            try {
                File mf = new File(rawDir(), rawFile.getName() + ".json");
                JSONObject meta = new JSONObject(new String(Files.readAllBytes(mf.toPath()), StandardCharsets.UTF_8));
                meta.put("end", isoNow()).put("bytes", rawBytes);
                try (FileOutputStream o = new FileOutputStream(mf)) { o.write(meta.toString(1).getBytes(StandardCharsets.UTF_8)); }
            } catch (Exception ignored) {}
        }
        if (s.rxProfile == 1 && bt.isConnected()) sendUbx(Ubx.staticRaw(s.rxPort, false, s.rxRate), "matikan data mentah");
        else if (s.rxProfile == 2 && bt.isConnected()) sendLines(Unicore.staticRaw(false, s.rxRate), "matikan data mentah");
    }

    public List<File> rawFiles() {
        List<File> out = new ArrayList<>();
        File[] fs = rawDir().listFiles((d, n) -> !n.endsWith(".json"));
        if (fs != null) { java.util.Arrays.sort(fs, (a, b) -> Long.compare(b.lastModified(), a.lastModified())); java.util.Collections.addAll(out, fs); }
        return out;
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
        public VerticalFit vertical;  // benchmark fit of the job (or of this phone's calibration), or null
        public boolean verticalFromPhone;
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
        if (c.vertical == null) {
            JSONObject pc = phoneCal();
            JSONObject v = pc.optBoolean("on") && pc.optJSONObject("params") != null ? pc.optJSONObject("params").optJSONObject("vertical") : null;
            if (v != null) {
                VerticalFit f = new VerticalFit();
                f.dh = v.optDouble("dh", 0); f.northPpm = v.optDouble("north_ppm", 0); f.eastPpm = v.optDouble("east_ppm", 0);
                f.n0 = v.optDouble("n0", 0); f.e0 = v.optDouble("e0", 0); f.count = v.optInt("count", 0); f.rms = v.optDouble("rms", Double.NaN);
                c.vertical = f;
                c.verticalFromPhone = true;
            }
        }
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
            sb.append(String.format(Locale.US, c.verticalFromPhone ? "\nKalibrasi tinggi HP: %+.3f m, U %.1f ppm, T %.1f ppm (%d titik, rms %.3f m)" : "\nKalibrasi BM pekerjaan: %+.3f m, U %.1f ppm, T %.1f ppm (%d BM, rms %.3f m)",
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
        double[] l = localize(ne[0], ne[1]);
        return new double[]{l[0], l[1], height(f.lat, f.lon, f.ellH(), f.alt, ne[0], ne[1]).z, ne[0], ne[1]};
    }

    public boolean positionFresh() {
        Nmea.Fix f = nmea.snapshot();
        return f.quality > 0 && System.currentTimeMillis() - f.ggaAtMs < 3000;
    }

    // ---------- recording ----------
    public String recordState() { return recordState; }
    public synchronized boolean recording() { return averager != null; }

    // ---------- horizontal local calibration ----------
    /** Calibration in force: the job's (from the drafter) first, else this phone's when switched on; null = none. */
    public Helmert2D horizontal() {
        try {
            JSONObject o = new JSONObject(s.jobCoord == null || s.jobCoord.isEmpty() ? "{}" : s.jobCoord);
            JSONObject h = o.optJSONObject("horizontal");
            if (h != null) return helmertFrom(h);
        } catch (Exception ignored) {}
        JSONObject pc = phoneCal();
        if (pc.optBoolean("on") && pc.optJSONObject("params") != null && pc.optJSONObject("params").optJSONObject("horizontal") != null)
            return helmertFrom(pc.optJSONObject("params").optJSONObject("horizontal"));
        return null;
    }

    public boolean horizontalFromJob() {
        try { return new JSONObject(s.jobCoord == null || s.jobCoord.isEmpty() ? "{}" : s.jobCoord).optJSONObject("horizontal") != null; }
        catch (Exception e) { return false; }
    }

    static Helmert2D helmertFrom(JSONObject h) {
        Helmert2D t = new Helmert2D();
        t.n0 = h.optDouble("n0", 0); t.e0 = h.optDouble("e0", 0);
        t.bigN0 = h.optDouble("N0", t.n0); t.bigE0 = h.optDouble("E0", t.e0);
        t.a = h.optDouble("a", 1); t.b = h.optDouble("b", 0);
        t.count = h.optInt("count", 0); t.rms = h.optDouble("rms", Double.NaN);
        return t;
    }

    static JSONObject helmertJson(Helmert2D t) throws JSONException {
        return new JSONObject().put("n0", t.n0).put("e0", t.e0).put("N0", t.bigN0).put("E0", t.bigE0).put("a", t.a).put("b", t.b)
                .put("count", t.count).put("rms", t.rms).put("scale_ppm", t.scalePpm()).put("rot_deg", t.rotationDeg());
    }

    /** Local grid back to the GNSS grid (inverse of the local calibration). */
    public double[] unlocalize(double n, double e) {
        Helmert2D h = horizontal();
        return h == null ? new double[]{n, e} : h.inverse(n, e);
    }

    /** Local grid of the job to lat/lon (deg). */
    public double[] gridToGeo(double n, double e) {
        double[] r = unlocalize(n, e);
        return Geo.toGeo(proj(), r[0], r[1]);
    }

    /** Lat/lon (deg) to the local grid of the job. */
    public double[] geoToGrid(double lat, double lon) {
        double[] g = Geo.toGrid(proj(), lat, lon);
        return localize(g[0], g[1]);
    }

    /**
     * A named point for the tools: measured or computed on this phone, or a design point.
     * Returns {n, e, z, lat, lon} (z, lat, lon may be NaN), or null.
     */
    public synchronized double[] lookup(String name) {
        if (name == null || name.trim().isEmpty()) return null;
        String t = name.trim();
        JSONArray a = localPoints();
        for (int i = a.length() - 1; i >= 0; i--) {
            JSONObject p = a.optJSONObject(i);
            if (t.equals(p.optString("name")))
                return new double[]{p.optDouble("n"), p.optDouble("e"), p.isNull("z") ? Double.NaN : p.optDouble("z"),
                        p.optDouble("lat", Double.NaN), p.optDouble("lon", Double.NaN)};
        }
        for (JSONObject d : design) if (t.equals(d.optString("name")))
            return new double[]{d.optDouble("n"), d.optDouble("e"), d.isNull("z") || !d.has("z") ? Double.NaN : d.optDouble("z"), Double.NaN, Double.NaN};
        return null;
    }

    /** Names for the point pickers: points of this phone (newest first), then design points. */
    public synchronized List<String> pointNames() {
        List<String> out = new ArrayList<>();
        JSONArray a = localPoints();
        for (int i = a.length() - 1; i >= 0; i--) out.add(a.optJSONObject(i).optString("name"));
        for (JSONObject d : design) if (!out.contains(d.optString("name"))) out.add(d.optString("name"));
        return out;
    }

    /** Store a point computed with the tools (kind "hitung"); it is sent to the server like a measured point. */
    public void saveCalcPoint(String name, String code, double n, double e, double z) throws IOException {
        if (name == null || name.trim().isEmpty()) throw new IOException("Nama titik kosong");
        if (nameExists(name.trim()) ) throw new IOException("Nama " + name.trim() + " sudah dipakai");
        JSONObject p = new JSONObject();
        try {
            double[] g = gridToGeo(n, e);
            p.put("uid", UUID.randomUUID().toString()).put("name", name.trim()).put("code", code == null ? "" : code).put("kind", "hitung")
             .put("n", n).put("e", e).put("z", num(z)).put("lat", g[0]).put("lon", g[1]).put("geom", "point").put("feature", "")
             .put("epochs", 0).put("solution", 0).put("measured_at", isoNow()).put("job_id", s.jobId).put("synced", false);
        } catch (JSONException x) { throw new IOException(x.getMessage()); }
        synchronized (this) {
            File f = file("points_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json");
            JSONArray all = readArray(f);
            all.put(p);
            writeArray(f, all);
            JSONArray q = readArray(file("queue.json"));
            q.put(p);
            writeArray(file("queue.json"), q);
        }
    }

    public double[] localize(double n, double e) {
        Helmert2D h = horizontal();
        return h == null ? new double[]{n, e} : h.apply(n, e);
    }

    private File calFile() { return file("cal_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json"); }

    /** This phone's calibration of the current job: {"pairs":[...], "fix_scale":bool, "on":bool, "params":{...}}. */
    private String calText = null, calKey = null;

    public synchronized JSONObject phoneCal() {
        String key = s.jobId;
        if (calText == null || !key.equals(calKey)) {
            calKey = key;
            calText = "{}";
            try {
                File f = calFile();
                if (f.exists()) calText = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
            } catch (Exception ignored) {}
        }
        try { return new JSONObject(calText); } catch (JSONException e) { return new JSONObject(); }
    }

    public synchronized void savePhoneCal(JSONObject c) {
        calText = c.toString(); calKey = s.jobId;
        try (FileOutputStream o = new FileOutputStream(calFile())) { o.write(calText.getBytes(StandardCharsets.UTF_8)); } catch (IOException ignored) {}
    }

    /** One line describing the horizontal calibration in force. */
    public String horizontalStatus() {
        Helmert2D h = horizontal();
        if (h == null) return "Kalibrasi lokal: tidak dipakai (koordinat grid langsung)";
        return String.format(Locale.US, "Kalibrasi lokal %s: %d titik, skala %+.1f ppm, rotasi %+.5f°, rms %.3f m",
                horizontalFromJob() ? "dari drafter" : "HP ini", h.count, h.scalePpm(), h.rotationDeg(), h.rms);
    }

    private synchronized JSONObject localPoint(String name) {
        JSONArray a = localPoints();
        for (int i = a.length() - 1; i >= 0; i--) if (name.equals(a.optJSONObject(i).optString("name"))) return a.optJSONObject(i);
        return null;
    }

    /**
     * Compute the calibration from the pairs (known local point ↔ point measured on this phone).
     * Pair: {"measured":"P5","known":"BM1","N":..,"E":..,"Z":.. or null,"use_h":true,"use_v":true}.
     * Fills each pair's residuals (rn, re, rz) and "params"; returns a problem text or null.
     */
    public synchronized String computePhoneCal(JSONObject cal) {
        JSONArray pairs = cal.optJSONArray("pairs");
        if (pairs == null || pairs.length() == 0) return "Belum ada pasangan titik";
        List<double[]> hv = new ArrayList<>(), vv = new ArrayList<>();
        List<JSONObject> hp = new ArrayList<>(), vp = new ArrayList<>();
        for (int i = 0; i < pairs.length(); i++) {
            JSONObject q = pairs.optJSONObject(i);
            q.remove("rn"); q.remove("re"); q.remove("rz");
            JSONObject m = localPoint(q.optString("measured"));
            if (m == null) return "Titik ukur " + q.optString("measured") + " tidak ada di HP";
            double rn = m.has("n_raw") && !m.isNull("n_raw") ? m.optDouble("n_raw") : m.optDouble("n");
            double re = m.has("e_raw") && !m.isNull("e_raw") ? m.optDouble("e_raw") : m.optDouble("e");
            double zr = m.has("z_raw") && !m.isNull("z_raw") ? m.optDouble("z_raw") : m.optDouble("z");
            if (q.optBoolean("use_h", true)) { hv.add(new double[]{rn, re, q.optDouble("N"), q.optDouble("E")}); hp.add(q); }
            if (q.optBoolean("use_v", true) && q.has("Z") && !q.isNull("Z") && !Double.isNaN(zr)) {
                vv.add(new double[]{rn, re, zr, q.optDouble("Z")}); vp.add(q);
            }
        }
        JSONObject params = new JSONObject();
        try {
            if (!hv.isEmpty()) {
                int k = hv.size();
                double[] n = new double[k], e = new double[k], bn = new double[k], be = new double[k];
                for (int i = 0; i < k; i++) { n[i] = hv.get(i)[0]; e[i] = hv.get(i)[1]; bn[i] = hv.get(i)[2]; be[i] = hv.get(i)[3]; }
                Helmert2D h = Helmert2D.fit(n, e, bn, be, cal.optBoolean("fix_scale", false));
                params.put("horizontal", helmertJson(h));
                for (int i = 0; i < k; i++) hp.get(i).put("rn", h.resN[i]).put("re", h.resE[i]);
            }
            if (!vv.isEmpty()) {
                int k = vv.size();
                double[] n = new double[k], e = new double[k], hm = new double[k], hk = new double[k];
                for (int i = 0; i < k; i++) { n[i] = vv.get(i)[0]; e[i] = vv.get(i)[1]; hm[i] = vv.get(i)[2]; hk[i] = vv.get(i)[3]; }
                VerticalFit f = VerticalFit.fit(n, e, hm, hk);
                params.put("vertical", new JSONObject().put("dh", f.dh).put("north_ppm", f.northPpm).put("east_ppm", f.eastPpm)
                        .put("n0", f.n0).put("e0", f.e0).put("count", f.count).put("rms", f.rms));
                for (int i = 0; i < k; i++) vp.get(i).put("rz", f.residuals[i]);
            }
            cal.put("params", params);
        } catch (JSONException e) { return e.getMessage(); }
        return null;
    }

    // ---------- base map (DXF) ----------
    private Dxf.Drawing basemap;
    private String basemapKey = "";

    private File basemapFile() { return file("basemap_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".dxf"); }
    private File basemapMeta() { return file("basemap_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".name"); }

    public String basemapName() {
        try { return basemapFile().exists() ? new String(Files.readAllBytes(basemapMeta().toPath()), StandardCharsets.UTF_8) : ""; }
        catch (IOException e) { return basemapFile().exists() ? "peta latar" : ""; }
    }

    /** Parsed base map of the current job, or null. Parsing a large file takes a moment: call off the UI thread first. */
    public synchronized Dxf.Drawing basemap() {
        File f = basemapFile();
        String key = f.getPath() + ":" + f.lastModified() + ":" + f.length();
        if (!f.exists()) { basemap = null; basemapKey = ""; return null; }
        if (!key.equals(basemapKey)) {
            basemapKey = key;
            try { basemap = Dxf.read(Files.readAllBytes(f.toPath())); } catch (Exception e) { basemap = null; }
        }
        return basemap;
    }

    /** Parsed base map only if it is already loaded (for drawing on the UI thread). */
    public synchronized Dxf.Drawing basemapIfLoaded() {
        File f = basemapFile();
        return f.exists() && basemapKey.equals(f.getPath() + ":" + f.lastModified() + ":" + f.length()) ? basemap : null;
    }

    public String importBasemap(String name, byte[] data) throws IOException {
        Dxf.Drawing d;
        try { d = Dxf.read(data); } catch (IllegalArgumentException e) { throw new IOException(e.getMessage()); }
        if (d.isEmpty()) throw new IOException("Tidak ada garis atau titik yang bisa dibaca di " + name);
        try (FileOutputStream o = new FileOutputStream(basemapFile())) { o.write(data); }
        try (FileOutputStream o = new FileOutputStream(basemapMeta())) { o.write(name.getBytes(StandardCharsets.UTF_8)); }
        synchronized (this) { basemap = d; File f = basemapFile(); basemapKey = f.getPath() + ":" + f.lastModified() + ":" + f.length(); }
        return d.describe();
    }

    public String downloadBasemap(String fileId, String name) throws IOException {
        JSONObject o = api().callObject("get_file", ServerApi.p("p_id", fileId));
        byte[] data = java.util.Base64.getDecoder().decode(o.optString("content_b64").replaceAll("\\s", ""));
        return importBasemap(name, data);
    }

    public synchronized void removeBasemap() {
        basemapFile().delete(); basemapMeta().delete();
        basemap = null; basemapKey = "";
    }

    public synchronized boolean layerHidden(String layer) { return ("\n" + s.hiddenLayers + "\n").contains("\n" + layer + "\n"); }

    public synchronized void setLayerHidden(String layer, boolean hidden) {
        List<String> l = new ArrayList<>();
        for (String x : s.hiddenLayers.split("\n")) if (!x.isEmpty() && !x.equals(layer)) l.add(x);
        if (hidden) l.add(layer);
        s.hiddenLayers = android.text.TextUtils.join("\n", l);
        save();
    }

    // ---------- export ----------
    /** Measured points, lines and polygons as DXF R12 (layer = code). */
    public String exportDxf() {
        JSONArray a = localPoints();
        Dxf.Writer w = new Dxf.Writer(0.3);
        for (int i = 0; i < a.length(); i++) {
            JSONObject p = a.optJSONObject(i);
            String code = p.optString("code");
            w.point(code.isEmpty() ? (p.optString("kind").equals("stakeout") ? "STAKEOUT" : "TITIK") : code, p.optString("name"),
                    p.optDouble("n"), p.optDouble("e"), p.optDouble("z"));
        }
        java.util.Map<String, List<double[]>> fv = new java.util.LinkedHashMap<>();
        java.util.Map<String, String> fl = new java.util.HashMap<>();
        for (int i = 0; i < a.length(); i++) {
            JSONObject p = a.optJSONObject(i);
            String g = p.optString("geom", "point");
            if (!g.equals("line") && !g.equals("polygon")) continue;
            String key = g + "|" + p.optString("feature");
            if (!fv.containsKey(key)) { fv.put(key, new ArrayList<>()); fl.put(key, (g.equals("polygon") ? "POLIGON_" : "GARIS_") + p.optString("feature")); }
            fv.get(key).add(new double[]{p.optDouble("n"), p.optDouble("e"), p.optDouble("z")});
        }
        for (String k : fv.keySet()) w.polyline(fl.get(k), fv.get(k), k.startsWith("polygon"));
        return w.finish();
    }

    /** Measured points, lines and polygons as KML (WGS84) for Google Earth / Maps. */
    public String exportKml() {
        JSONArray a = localPoints();
        StringBuilder sb = new StringBuilder("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document>\n");
        sb.append("<name>").append(Dxf.xml(s.jobName.isEmpty() ? "Titik ukur" : s.jobName)).append("</name>\n");
        sb.append("<Style id=\"g\"><LineStyle><color>ffee6e43</color><width>3</width></LineStyle><PolyStyle><color>40ee6e43</color></PolyStyle></Style>\n");
        sb.append("<Folder><name>Titik</name>\n");
        java.util.Map<String, StringBuilder> coords = new java.util.LinkedHashMap<>();
        for (int i = 0; i < a.length(); i++) {
            JSONObject p = a.optJSONObject(i);
            if (Double.isNaN(p.optDouble("lat")) || Double.isNaN(p.optDouble("lon"))) continue;
            String c = String.format(Locale.US, "%.9f,%.9f,%.3f", p.optDouble("lon"), p.optDouble("lat"), p.optDouble("h", 0));
            sb.append("<Placemark><name>").append(Dxf.xml(p.optString("name"))).append("</name><description>")
              .append(Dxf.xml(String.format(Locale.US, "%s · N %.3f E %.3f Z %.3f · %s", p.optString("code"), p.optDouble("n"), p.optDouble("e"), p.optDouble("z"), Nmea.qualityLabel(p.optInt("solution")))))
              .append("</description><Point><coordinates>").append(c).append("</coordinates></Point></Placemark>\n");
            String g = p.optString("geom", "point");
            if (g.equals("line") || g.equals("polygon")) {
                String key = g + "|" + p.optString("feature");
                if (!coords.containsKey(key)) coords.put(key, new StringBuilder());
                coords.get(key).append(c).append(' ');
            }
        }
        sb.append("</Folder>\n<Folder><name>Garis dan poligon</name>\n");
        for (java.util.Map.Entry<String, StringBuilder> en : coords.entrySet()) {
            boolean poly = en.getKey().startsWith("polygon");
            String name = en.getKey().substring(en.getKey().indexOf('|') + 1);
            String cs = en.getValue().toString().trim();
            sb.append("<Placemark><name>").append(Dxf.xml(name)).append("</name><styleUrl>#g</styleUrl>");
            if (poly) {
                String first = cs.split(" ")[0];
                sb.append("<Polygon><outerBoundaryIs><LinearRing><coordinates>").append(cs).append(' ').append(first)
                  .append("</coordinates></LinearRing></outerBoundaryIs></Polygon>");
            } else {
                sb.append("<LineString><coordinates>").append(cs).append("</coordinates></LineString>");
            }
            sb.append("</Placemark>\n");
        }
        sb.append("</Folder></Document></kml>\n");
        return sb.toString();
    }

    // ---------- antenna models and height ----------
    /** Antenna models of this phone: {name, external, r, h, l1, l2} in metres. */
    public synchronized List<JSONObject> antennaModels() {
        List<JSONObject> out = new ArrayList<>();
        JSONArray a = readArray(file("antennas.json"));
        for (int i = 0; i < a.length(); i++) out.add(a.optJSONObject(i));
        return out;
    }

    public synchronized JSONObject antennaModel(String name) {
        if (name == null || name.isEmpty()) return null;
        for (JSONObject m : antennaModels()) if (name.equals(m.optString("name"))) return m;
        return null;
    }

    public synchronized void saveAntennaModel(String oldName, JSONObject m) {
        JSONArray a = readArray(file("antennas.json")), keep = new JSONArray();
        for (int i = 0; i < a.length(); i++) {
            String n = a.optJSONObject(i).optString("name");
            if (!n.equals(oldName) && !n.equals(m.optString("name"))) keep.put(a.optJSONObject(i));
        }
        keep.put(m);
        writeArray(file("antennas.json"), keep);
        if (oldName != null && oldName.equals(s.antModel)) s.antModel = m.optString("name");
        if (oldName != null && oldName.equals(s.baseAntModel)) s.baseAntModel = m.optString("name");
        save();
    }

    public synchronized void removeAntennaModel(String name) {
        JSONArray a = readArray(file("antennas.json")), keep = new JSONArray();
        for (int i = 0; i < a.length(); i++) if (!name.equals(a.optJSONObject(i).optString("name"))) keep.put(a.optJSONObject(i));
        writeArray(file("antennas.json"), keep);
        if (name.equals(s.antModel)) s.antModel = "";
        if (name.equals(s.baseAntModel)) s.baseAntModel = "";
        save();
    }

    /** {ARP height, L1 phase centre height} for a measurement with a model (null = none). */
    public double[] antennaHeights(int method, double measured, String model) {
        JSONObject m = antennaModel(model);
        double r = m == null ? 0 : m.optDouble("r", 0), h = m == null ? 0 : m.optDouble("h", 0), l1 = m == null ? 0 : m.optDouble("l1", 0);
        double arp = Antenna.arp(method, measured, r, h);
        return new double[]{arp, arp + l1};
    }

    /** Set the antenna in use: what was measured, how, and the model; recomputes the ARP height and the L1 offset. */
    public synchronized void setAntenna(int method, double measured, String model) {
        double[] hh = antennaHeights(method, measured, model);   // throws on bad input
        JSONObject m = antennaModel(model);
        s.antMethod = method; s.antMeasured = measured; s.antModel = model == null ? "" : model;
        s.antHeight = hh[0]; s.antPco = m == null ? 0 : m.optDouble("l1", 0);
        save();
    }

    public String antennaText() {
        return String.format(Locale.US, "%s %.3f → ARP %.3f m · pusat fase %.3f m%s", Antenna.SHORT[Math.max(0, Math.min(2, s.antMethod))],
                s.antMeasured, s.antHeight, s.antHeight + s.antPco, s.antModel.isEmpty() ? "" : " · " + s.antModel);
    }

    // ---------- code library ----------
    static final String[][] DEFAULT_CODES = {
            {"PATOK", "Patok / titik kontrol", "point"}, {"BM", "Benchmark", "point"}, {"AS_JLN", "As jalan", "line"},
            {"TEPI_JLN", "Tepi perkerasan jalan", "line"}, {"BAHU_JLN", "Bahu jalan", "line"}, {"SALURAN", "Saluran / drainase", "line"},
            {"PAGAR", "Pagar", "line"}, {"SUNGAI", "Tepi sungai", "line"}, {"BANGUNAN", "Bangunan", "polygon"},
            {"BATAS", "Batas bidang", "polygon"}, {"KOLAM", "Kolam / genangan", "polygon"}, {"POHON", "Pohon", "point"},
            {"TIANG", "Tiang listrik / telepon", "point"}, {"GORONG", "Gorong-gorong", "point"}, {"SPOT", "Titik tinggi (topo)", "point"}};

    /** Codes of the job (from the drafter) first, then this phone's own codes, else the built-in list. Each: {code, desc, geom, src}. */
    public synchronized List<JSONObject> codes() {
        List<JSONObject> out = new ArrayList<>();
        java.util.Set<String> seen = new java.util.HashSet<>();
        try {
            JSONArray jc = new JSONObject(s.jobCoord == null || s.jobCoord.isEmpty() ? "{}" : s.jobCoord).optJSONArray("codes");
            if (jc != null) for (int i = 0; i < jc.length(); i++) {
                JSONObject c = jc.optJSONObject(i);
                if (c != null && seen.add(c.optString("code"))) out.add(new JSONObject(c.toString()).put("src", "job"));
            }
        } catch (Exception ignored) {}
        JSONArray mine = readArray(file("codes.json"));
        for (int i = 0; i < mine.length(); i++) {
            JSONObject c = mine.optJSONObject(i);
            if (c != null && seen.add(c.optString("code"))) {
                try { out.add(new JSONObject(c.toString()).put("src", "phone")); } catch (JSONException ignored) {}
            }
        }
        if (out.isEmpty()) for (String[] d : DEFAULT_CODES) {
            try { out.add(new JSONObject().put("code", d[0]).put("desc", d[1]).put("geom", d[2]).put("src", "default")); } catch (JSONException ignored) {}
        }
        return out;
    }

    public synchronized void addPhoneCode(String code, String desc, String geom) {
        JSONArray a = readArray(file("codes.json")), keep = new JSONArray();
        for (int i = 0; i < a.length(); i++) if (!code.equals(a.optJSONObject(i).optString("code"))) keep.put(a.optJSONObject(i));
        try { keep.put(new JSONObject().put("code", code).put("desc", desc).put("geom", geom)); } catch (JSONException ignored) {}
        writeArray(file("codes.json"), keep);
    }

    public synchronized void removePhoneCode(String code) {
        JSONArray a = readArray(file("codes.json")), keep = new JSONArray();
        for (int i = 0; i < a.length(); i++) if (!code.equals(a.optJSONObject(i).optString("code"))) keep.put(a.optJSONObject(i));
        writeArray(file("codes.json"), keep);
    }

    public synchronized String geomOfCode(String code) {
        for (JSONObject c : codes()) if (c.optString("code").equalsIgnoreCase(code)) return c.optString("geom", "point");
        return null;
    }

    // ---------- point photos ----------
    File photosDir() {
        File d = new File(ctx.getFilesDir(), "photos");
        if (!d.exists()) d.mkdirs();
        return d;
    }

    /** Where the camera app writes a new picture (served by PhotoProvider). */
    public File cameraFile() { return new File(photosDir(), "camera.jpg"); }

    public synchronized List<File> photos(String uid) {
        List<File> out = new ArrayList<>();
        File[] fs = photosDir().listFiles((d, n) -> n.startsWith(uid + "_") && n.endsWith(".jpg"));
        if (fs != null) { java.util.Arrays.sort(fs); java.util.Collections.addAll(out, fs); }
        return out;
    }

    public synchronized int pendingPhotos() { return readArray(file("photo_queue.json")).length(); }

    /**
     * Attach a picture to a point: turned upright (EXIF), scaled to at most 1600 px, saved as JPEG and
     * queued for the server. Returns the number of photos of the point.
     */
    public int addPhoto(JSONObject point, byte[] data) throws IOException {
        android.graphics.BitmapFactory.Options o = new android.graphics.BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        android.graphics.BitmapFactory.decodeByteArray(data, 0, data.length, o);
        if (o.outWidth <= 0) throw new IOException("Bukan file gambar");
        int sample = 1;
        while (Math.max(o.outWidth, o.outHeight) / (sample * 2) >= 1600) sample *= 2;
        android.graphics.BitmapFactory.Options o2 = new android.graphics.BitmapFactory.Options();
        o2.inSampleSize = sample;
        android.graphics.Bitmap bm = android.graphics.BitmapFactory.decodeByteArray(data, 0, data.length, o2);
        if (bm == null) throw new IOException("Gambar tidak bisa dibaca");
        int rot = 0;
        try {
            android.media.ExifInterface ex = new android.media.ExifInterface(new java.io.ByteArrayInputStream(data));
            int or = ex.getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, android.media.ExifInterface.ORIENTATION_NORMAL);
            rot = or == android.media.ExifInterface.ORIENTATION_ROTATE_90 ? 90 : or == android.media.ExifInterface.ORIENTATION_ROTATE_180 ? 180
                    : or == android.media.ExifInterface.ORIENTATION_ROTATE_270 ? 270 : 0;
        } catch (Exception ignored) {}
        float sc = Math.min(1f, 1600f / Math.max(bm.getWidth(), bm.getHeight()));
        android.graphics.Matrix m = new android.graphics.Matrix();
        m.postScale(sc, sc);
        m.postRotate(rot);
        android.graphics.Bitmap out = android.graphics.Bitmap.createBitmap(bm, 0, 0, bm.getWidth(), bm.getHeight(), m, true);
        String uid = point.optString("uid");
        File f;
        int n;
        synchronized (this) {
            n = photos(uid).size() + 1;
            f = new File(photosDir(), uid + "_" + n + ".jpg");
        }
        try (FileOutputStream fo = new FileOutputStream(f)) { out.compress(android.graphics.Bitmap.CompressFormat.JPEG, 82, fo); }
        synchronized (this) {
            JSONArray q = readArray(file("photo_queue.json"));
            try {
                q.put(new JSONObject().put("uid", uid).put("job_id", point.optString("job_id")).put("file", f.getName())
                        .put("name", point.optString("name").replaceAll("[^A-Za-z0-9._+-]", "_") + "_" + n + ".jpg"));
            } catch (JSONException ignored) {}
            writeArray(file("photo_queue.json"), q);
        }
        return n;
    }

    /** Send queued photos; a photo waits until its point has a job. */
    public void flushPhotos() throws IOException {
        JSONArray q;
        synchronized (this) { q = readArray(file("photo_queue.json")); }
        if (q.length() == 0 || s.token.isEmpty()) return;
        java.util.Set<String> done = new java.util.HashSet<>();
        for (int i = 0; i < q.length(); i++) {
            JSONObject e = q.optJSONObject(i);
            if (e.optString("job_id").isEmpty()) continue;
            File f = new File(photosDir(), e.optString("file"));
            if (!f.exists()) { done.add(e.optString("file")); continue; }
            String b64 = android.util.Base64.encodeToString(Files.readAllBytes(f.toPath()), android.util.Base64.NO_WRAP);
            api().call("rover_add_photo", ServerApi.p("p_job", e.optString("job_id"), "p_point_uid", e.optString("uid"),
                    "p_name", e.optString("name"), "p_b64", b64));
            done.add(e.optString("file"));
        }
        synchronized (this) {
            JSONArray now = readArray(file("photo_queue.json")), keep = new JSONArray();
            for (int i = 0; i < now.length(); i++) if (!done.contains(now.optJSONObject(i).optString("file"))) keep.put(now.optJSONObject(i));
            writeArray(file("photo_queue.json"), keep);
        }
    }

    /** A line or polygon measured on this phone, vertices in recording order. */
    public static final class Feature {
        public String name, geom;
        public final List<double[]> v = new ArrayList<>();
        public double[][] arr() { return v.toArray(new double[0][]); }
    }

    public static List<Feature> features(JSONArray pts) {
        List<Feature> out = new ArrayList<>();
        java.util.Map<String, Feature> by = new java.util.HashMap<>();
        for (int i = 0; i < pts.length(); i++) {
            JSONObject p = pts.optJSONObject(i);
            String g = p.optString("geom", "point");
            if (!g.equals("line") && !g.equals("polygon")) continue;
            String key = g + "|" + p.optString("feature");
            Feature f = by.get(key);
            if (f == null) { f = new Feature(); f.name = p.optString("feature"); f.geom = g; by.put(key, f); out.add(f); }
            f.v.add(new double[]{p.optDouble("n"), p.optDouble("e")});
        }
        return out;
    }

    public synchronized String nextName() { return s.pointPrefix + s.nextIndex; }

    public synchronized void startRecord(String name, String code, String kind, String target, RecordDone cb) {
        startRecord(name, code, kind, target, "point", "", 0, cb);
    }

    /** epochs &gt; 0 overrides the number of epochs of the recording limits (auto recording uses 1). */
    public synchronized void startRecord(String name, String code, String kind, String target, String geom, String feature, int epochs, RecordDone cb) {
        Averager.Limits l = s.lim;
        if (epochs > 0) {
            l = new Averager.Limits();
            l.fixedOnly = s.lim.fixedOnly; l.maxHrms = s.lim.maxHrms; l.maxVrms = s.lim.maxVrms; l.maxPdop = s.lim.maxPdop;
            l.minSats = s.lim.minSats; l.maxAge = s.lim.maxAge; l.requireGst = s.lim.requireGst; l.epochs = epochs;
        }
        averager = new Averager(l);
        recordEpochs = l.epochs;
        recordMeta = new JSONObject();
        try {
            recordMeta.put("name", name).put("code", code).put("kind", kind)
                    .put("geom", geom == null || geom.isEmpty() ? "point" : geom).put("feature", feature == null ? "" : feature);
            if (target != null) recordMeta.put("target_name", target);
            if (recordTarget != null) {
                recordMeta.put("t_n", recordTarget[0]).put("t_e", recordTarget[1]);
                if (recordTarget.length > 2 && !Double.isNaN(recordTarget[2])) recordMeta.put("t_z", recordTarget[2]);
                recordTarget = null;
            }
        } catch (JSONException ignored) {}
        recordCallback = cb;
        recordState = "Menunggu epoch 1/" + l.epochs;
    }

    // ---------- automatic recording (continuous topo / line survey) ----------
    private JSONObject auto;            // {code, geom, feature} while auto recording is on
    private RecordDone autoCb;
    private double autoLastN = Double.NaN, autoLastE = Double.NaN;
    private long autoLastMs = 0;
    private int recordEpochs = 1;
    private double[] recordTarget;

    /** Target {n, e[, z]} that is not a design point (road stakeout); set right before startRecord. */
    public synchronized void setRecordTarget(double[] t) { recordTarget = t; }

    /** Record a point (1 epoch, recording limits apply) every s.autoValue metres or seconds. */
    public synchronized void startAuto(String code, String geom, String feature, RecordDone cb) {
        auto = new JSONObject();
        try { auto.put("code", code).put("geom", geom).put("feature", feature); } catch (JSONException ignored) {}
        autoCb = cb;
        autoLastN = Double.NaN; autoLastE = Double.NaN; autoLastMs = 0;
        recordState = "Otomatis: menunggu posisi";
    }

    public synchronized void stopAuto() { auto = null; averager = null; recordState = "Otomatis berhenti"; }
    public synchronized boolean autoOn() { return auto != null; }

    private String freeName() {
        String n = nextName();
        while (nameExists(n)) { s.nextIndex++; n = nextName(); }
        return n;
    }

    /** Called with the lock held, before the epoch goes to the averager. */
    private void autoTrigger(Nmea.Fix f) {
        if (auto == null || averager != null || Double.isNaN(f.lat)) return;
        double[] ne = Geo.toGrid(proj(), f.lat, f.lon);
        double[] l = localize(ne[0], ne[1]);
        long now = System.currentTimeMillis();
        boolean go = autoLastMs == 0
                || (s.autoMode == 1 && Math.hypot(l[0] - autoLastN, l[1] - autoLastE) >= s.autoValue)
                || (s.autoMode == 2 && now - autoLastMs >= s.autoValue * 1000);
        if (!go) {
            recordState = s.autoMode == 1
                    ? String.format(Locale.US, "Otomatis: %.1f / %.1f m", Double.isNaN(autoLastN) ? 0 : Math.hypot(l[0] - autoLastN, l[1] - autoLastE), s.autoValue)
                    : String.format(Locale.US, "Otomatis: %.0f / %.0f s", (now - autoLastMs) / 1000.0, s.autoValue);
            return;
        }
        startRecord(freeName(), auto.optString("code"), "survey", null, auto.optString("geom"), auto.optString("feature"), 1, autoCb);
    }

    public synchronized void cancelRecord() {
        averager = null;
        recordState = "Dibatalkan";
    }

    private void onEpoch(Nmea.Fix f) {
        JSONObject done = null;
        RecordDone cb = null;
        synchronized (this) {
            autoTrigger(f);
            if (averager == null) return;
            boolean okEpoch = averager.add(f, System.currentTimeMillis());
            if (!okEpoch) {
                recordState = "Menunggu: " + averager.lastReason();
                return;
            }
            recordState = "Epoch " + averager.count() + "/" + recordEpochs;
            if (!averager.done()) return;
            done = buildPoint(averager.result());
            averager = null;
            cb = recordCallback;
            recordState = "Tersimpan " + done.optString("name");
            if (auto != null) {
                autoLastN = done.optDouble("n"); autoLastE = done.optDouble("e"); autoLastMs = System.currentTimeMillis();
            }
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
            double[] raw = Geo.toGrid(proj(), r.lat, r.lon);
            Height hh = height(r.lat, r.lon, r.h, r.alt, raw[0], raw[1]);
            double[] ne = localize(raw[0], raw[1]);
            double z = hh.z;
            p.put("uid", UUID.randomUUID().toString());
            p.put("name", recordMeta.optString("name"));
            p.put("code", recordMeta.optString("code"));
            p.put("kind", recordMeta.optString("kind", "survey"));
            p.put("geom", recordMeta.optString("geom", "point")).put("feature", recordMeta.optString("feature", ""));
            p.put("n_raw", raw[0]).put("e_raw", raw[1]);
            p.put("n", ne[0]).put("e", ne[1]).put("z", z).put("z_raw", hh.zRaw).put("geoid_n", num(hh.geoidN)).put("height_src", hh.src);
            p.put("lat", r.lat).put("lon", r.lon).put("h", r.h - s.antHeight - s.antPco);
            p.put("ant_height", s.antHeight).put("ant_method", Antenna.SHORT[Math.max(0, Math.min(2, s.antMethod))])
             .put("ant_measured", s.antMeasured).put("ant_model", s.antModel).put("ant_pco", s.antPco);
            p.put("solution", r.quality).put("hrms", num(r.hrms)).put("vrms", num(r.vrms)).put("pdop", num(r.pdop));
            p.put("sats", r.sats).put("epochs", r.epochs);
            p.put("sd_n", r.sdN).put("sd_e", r.sdE).put("sd_h", r.sdH);
            p.put("measured_at", isoNow());
            p.put("job_id", s.jobId);
            String target = recordMeta.optString("target_name", "");
            if (!target.isEmpty()) {
                p.put("target_name", target);
                JSONObject t = recordMeta.has("t_n")
                        ? new JSONObject().put("n", recordMeta.optDouble("t_n")).put("e", recordMeta.optDouble("t_e")).put("z", recordMeta.has("t_z") ? recordMeta.opt("t_z") : JSONObject.NULL)
                        : findDesign(target);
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

    /** Screenshot mode only (debug builds): example points when this phone has none for the current job. */
    synchronized void demoSeed(JSONArray pts) {
        File f = file("points_" + (s.jobId.isEmpty() ? "nojob" : s.jobId) + ".json");
        if (readArray(f).length() == 0) writeArray(f, pts);
    }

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
        double[] raw = Geo.toGrid(proj(), f.lat, f.lon);
        double[] ne = localize(raw[0], raw[1]);
        JSONObject st = new JSONObject();
        try {
            st.put("lat", f.lat).put("lon", f.lon).put("h", f.ellH()).put("n", ne[0]).put("e", ne[1])
              .put("z", height(f.lat, f.lon, f.ellH(), f.alt, raw[0], raw[1]).z).put("solution", f.quality).put("sats", f.satsUsed)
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
                        flushPhotos();
                        long now = System.currentTimeMillis();
                        if (now - lastDesign > 60000) { refreshDesign(); lastDesign = now; }
                        ensureJobGeoid();
                        lastSyncOkMs = now;
                        int pend = pendingCount(), ph = pendingPhotos();
                        syncState = pend == 0 && ph == 0 ? "Sinkron OK" : (pend > 0 ? pend + " titik " : "") + (ph > 0 ? ph + " foto " : "") + "menunggu upload";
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
        StringBuilder sb = new StringBuilder("Nama,Kode,Northing,Easting,Elevasi,Lintang,Bujur,TinggiElipsoid,TinggiAntena,Solusi,HRMS,VRMS,PDOP,Sat,Epoch,Jenis,Target,dN,dE,dZ,Waktu,Sinkron,Geometri,Fitur\n");
        JSONArray a = localPoints();
        for (int i = 0; i < a.length(); i++) {
            JSONObject p = a.optJSONObject(i);
            sb.append(String.format(Locale.US, "%s,%s,%.4f,%.4f,%.4f,%.9f,%.9f,%.4f,%.3f,%s,%.3f,%.3f,%.1f,%d,%d,%s,%s,%s,%s,%s,%s,%s,%s,%s\n",
                    p.optString("name"), p.optString("code"), p.optDouble("n"), p.optDouble("e"), p.optDouble("z"),
                    p.optDouble("lat"), p.optDouble("lon"), p.optDouble("h"), p.optDouble("ant_height"),
                    Nmea.qualityLabel(p.optInt("solution")), p.optDouble("hrms"), p.optDouble("vrms"), p.optDouble("pdop"),
                    p.optInt("sats"), p.optInt("epochs"), p.optString("kind"), p.optString("target_name", ""),
                    p.has("dn") && !p.isNull("dn") ? String.format(Locale.US, "%.3f", p.optDouble("dn")) : "",
                    p.has("de") ? String.format(Locale.US, "%.3f", p.optDouble("de")) : "",
                    p.has("dz") ? String.format(Locale.US, "%.3f", p.optDouble("dz")) : "",
                    p.optString("measured_at"), p.optBoolean("synced") ? "ya" : "belum",
                    p.optString("geom", "point"), p.optString("feature", "")));
        }
        return sb.toString();
    }
}
