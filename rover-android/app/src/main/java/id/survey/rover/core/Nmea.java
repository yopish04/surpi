package id.survey.rover.core;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/**
 * Brand-independent NMEA 0183 reader. Uses GGA (position, fix quality, satellites, age),
 * GST (precision: HRMS / VRMS), GSA (PDOP / HDOP / VDOP), GSV (satellites in view) and RMC.
 * Works with any talker (GP, GN, GL, GA, GB, BD, GQ...). Binary bytes between sentences
 * (RTCM echoes, proprietary logs) are skipped.
 */
public final class Nmea {

    /** GGA fix quality, as sent by the receiver. */
    public static final int Q_NONE = 0, Q_SINGLE = 1, Q_DGPS = 2, Q_PPS = 3, Q_FIXED = 4, Q_FLOAT = 5, Q_DR = 6;

    public static String qualityLabel(int q) {
        switch (q) {
            case Q_SINGLE: return "Single";
            case Q_DGPS: return "DGPS";
            case Q_PPS: return "PPS";
            case Q_FIXED: return "Fixed";
            case Q_FLOAT: return "Float";
            case Q_DR: return "DR";
            case 0: return "No fix";
            default: return "Q" + q;
        }
    }

    /** The latest state reported by the receiver. All fields are read together under the lock. */
    public static final class Fix {
        public double lat = Double.NaN, lon = Double.NaN;
        public double alt = Double.NaN;      // above the receiver's geoid (MSL), m
        public double sep = Double.NaN;      // geoid separation, m
        public int quality = 0;
        public int satsUsed = 0;
        public int satsInView = 0;
        public double hdop = Double.NaN, pdop = Double.NaN, vdop = Double.NaN;
        public double age = Double.NaN;      // age of differential corrections, s
        public String baseId = "";
        public double hrms = Double.NaN, vrms = Double.NaN; // 1-sigma from GST
        public double sigLat = Double.NaN, sigLon = Double.NaN;
        public double speedKn = Double.NaN, courseDeg = Double.NaN;
        public String utcTime = "";
        public long ggaAtMs = 0;             // phone clock when GGA arrived
        public long gstAtMs = 0;
        public String lastGga = "";          // raw GGA line, sent to NTRIP casters

        /** Ellipsoidal height (WGS84/ITRF) = MSL altitude + geoid separation. */
        public double ellH() {
            if (Double.isNaN(alt)) return Double.NaN;
            return alt + (Double.isNaN(sep) ? 0 : sep);
        }

        public Fix copy() {
            Fix f = new Fix();
            f.lat = lat; f.lon = lon; f.alt = alt; f.sep = sep; f.quality = quality; f.satsUsed = satsUsed;
            f.satsInView = satsInView; f.hdop = hdop; f.pdop = pdop; f.vdop = vdop; f.age = age; f.baseId = baseId;
            f.hrms = hrms; f.vrms = vrms; f.sigLat = sigLat; f.sigLon = sigLon; f.speedKn = speedKn;
            f.courseDeg = courseDeg; f.utcTime = utcTime; f.ggaAtMs = ggaAtMs; f.gstAtMs = gstAtMs; f.lastGga = lastGga;
            return f;
        }
    }

    public interface Listener { void onGga(Fix snapshot); }

    private final Fix fix = new Fix();
    private final StringBuilder line = new StringBuilder(128);
    private final Map<String, Integer> gsvCounts = new HashMap<>();
    private Listener listener;
    private long goodSentences = 0, badSentences = 0;
    /** Per sentence type ("GGA", "GST", ... or the full name of proprietary "$P..." sentences): {count, first ms, last ms}. */
    private final Map<String, long[]> stats = new java.util.TreeMap<>();
    private final Map<String, String> talkers = new HashMap<>();

    public void setListener(Listener l) { listener = l; }

    public synchronized Fix snapshot() { return fix.copy(); }

    public synchronized long goodCount() { return goodSentences; }

    /** Sentence type → {count, first ms, last ms} since the start. */
    public synchronized Map<String, long[]> stats() {
        Map<String, long[]> c = new java.util.TreeMap<>();
        for (Map.Entry<String, long[]> e : stats.entrySet()) c.put(e.getKey(), e.getValue().clone());
        return c;
    }

    public synchronized String talker(String type) { String t = talkers.get(type); return t == null ? "" : t; }

    public synchronized void resetStats() { stats.clear(); talkers.clear(); goodSentences = 0; badSentences = 0; }
    public synchronized long badCount() { return badSentences; }

    /** Feed raw bytes from the receiver. */
    public void feed(byte[] buf, int off, int len) {
        for (int i = off; i < off + len; i++) {
            int b = buf[i] & 0xff;
            if (b == '$') { line.setLength(0); line.append('$'); continue; }
            if (line.length() == 0) continue;
            if (b == '\r' || b == '\n') {
                if (line.length() > 6) handle(line.toString());
                line.setLength(0);
                continue;
            }
            if (b < 0x20 || b > 0x7e || line.length() > 160) { line.setLength(0); continue; }
            line.append((char) b);
        }
    }

    /** Parse one complete sentence (with or without checksum). Returns true if it was used. */
    public boolean handle(String s) {
        if (!s.startsWith("$")) return false;
        int star = s.indexOf('*');
        String body = star > 0 ? s.substring(1, star) : s.substring(1);
        if (star > 0) {
            if (star + 3 > s.length()) { bad(); return false; }
            int want;
            try { want = Integer.parseInt(s.substring(star + 1, star + 3), 16); } catch (NumberFormatException e) { bad(); return false; }
            int sum = 0;
            for (int i = 0; i < body.length(); i++) sum ^= body.charAt(i);
            if (sum != want) { bad(); return false; }
        }
        String[] f = body.split(",", -1);
        if (f[0].length() < 5) return false;
        String type = f[0].startsWith("P") ? f[0] : f[0].substring(f[0].length() - 3);
        Fix snap = null;
        synchronized (this) {
            goodSentences++;
            long now = System.currentTimeMillis();
            long[] st = stats.get(type);
            if (st == null) { st = new long[]{0, now, now}; stats.put(type, st); }
            st[0]++; st[2] = now;
            if (!f[0].startsWith("P")) talkers.put(type, f[0].substring(0, f[0].length() - 3));
            switch (type) {
                case "GGA": gga(f, s); snap = fix.copy(); break;
                case "GST": gst(f); break;
                case "GSA": gsa(f); break;
                case "GSV": gsv(f); break;
                case "RMC": rmc(f); break;
                default: return false;
            }
        }
        if (snap != null && listener != null) listener.onGga(snap);
        return true;
    }

    private synchronized void bad() { badSentences++; }

    private void gga(String[] f, String raw) {
        if (f.length < 10) return;
        fix.utcTime = f[1];
        fix.quality = toInt(f[6], 0);
        fix.satsUsed = toInt(f[7], 0);
        fix.hdop = toD(f[8]);
        if (fix.quality > 0) {
            fix.lat = latLon(f[2], f[3]);
            fix.lon = latLon(f[4], f[5]);
            fix.alt = toD(f[9]);
            fix.sep = f.length > 11 ? toD(f[11]) : Double.NaN;
        }
        fix.age = f.length > 13 ? toD(f[13]) : Double.NaN;
        fix.baseId = f.length > 14 ? f[14] : "";
        fix.ggaAtMs = System.currentTimeMillis();
        fix.lastGga = raw;
        // a GST older than 5 s no longer describes this epoch
        if (fix.ggaAtMs - fix.gstAtMs > 5000) { fix.hrms = Double.NaN; fix.vrms = Double.NaN; }
    }

    private void gst(String[] f) {
        if (f.length < 9) return;
        double sLat = toD(f[6]), sLon = toD(f[7]), sAlt = toD(f[8]);
        if (Double.isNaN(sLat) || Double.isNaN(sLon)) return;
        fix.sigLat = sLat; fix.sigLon = sLon;
        fix.hrms = Math.sqrt(sLat * sLat + sLon * sLon);
        fix.vrms = sAlt;
        fix.gstAtMs = System.currentTimeMillis();
    }

    private void gsa(String[] f) {
        if (f.length < 18) return;
        double p = toD(f[15]), h = toD(f[16]);
        String v = f[17];
        if (!Double.isNaN(p)) fix.pdop = p;
        if (!Double.isNaN(h)) fix.hdop = h;
        double vd = toD(v);
        if (!Double.isNaN(vd)) fix.vdop = vd;
    }

    private void gsv(String[] f) {
        if (f.length < 4) return;
        String talker = f[0].substring(0, f[0].length() - 3);
        // NMEA 4.1 adds a signal id after the satellites; count per talker+signal and keep the largest signal
        String key = talker;
        int inView = toInt(f[3], -1);
        if (inView < 0) return;
        gsvCounts.put(key, inView);
        int total = 0;
        for (int c : gsvCounts.values()) total += c;
        fix.satsInView = total;
    }

    private void rmc(String[] f) {
        if (f.length < 9) return;
        fix.speedKn = toD(f[7]);
        fix.courseDeg = toD(f[8]);
    }

    static double latLon(String v, String hemi) {
        if (v == null || v.isEmpty()) return Double.NaN;
        int dot = v.indexOf('.');
        int degLen = (dot < 0 ? v.length() : dot) - 2;
        if (degLen < 1) return Double.NaN;
        double deg = Double.parseDouble(v.substring(0, degLen));
        double min = Double.parseDouble(v.substring(degLen));
        double r = deg + min / 60.0;
        if ("S".equals(hemi) || "W".equals(hemi)) r = -r;
        return r;
    }

    static double toD(String s) {
        if (s == null || s.isEmpty()) return Double.NaN;
        try { return Double.parseDouble(s); } catch (NumberFormatException e) { return Double.NaN; }
    }

    static int toInt(String s, int dflt) {
        if (s == null || s.isEmpty()) return dflt;
        try { return Integer.parseInt(s.trim()); } catch (NumberFormatException e) { return dflt; }
    }

    /** Build a GGA sentence (used when the receiver gives none but a caster needs a position). */
    public static String makeGga(double lat, double lon, double alt, int quality, int sats) {
        java.util.Calendar c = java.util.Calendar.getInstance(java.util.TimeZone.getTimeZone("UTC"));
        String t = String.format(Locale.US, "%02d%02d%02d.00", c.get(java.util.Calendar.HOUR_OF_DAY), c.get(java.util.Calendar.MINUTE), c.get(java.util.Calendar.SECOND));
        double alat = Math.abs(lat), alon = Math.abs(lon);
        int dlat = (int) alat, dlon = (int) alon;
        String body = String.format(Locale.US, "GPGGA,%s,%02d%010.7f,%s,%03d%010.7f,%s,%d,%02d,1.0,%.3f,M,0.0,M,,",
                t, dlat, (alat - dlat) * 60, lat < 0 ? "S" : "N", dlon, (alon - dlon) * 60, lon < 0 ? "W" : "E",
                Math.max(1, quality), sats, alt);
        int sum = 0;
        for (int i = 0; i < body.length(); i++) sum ^= body.charAt(i);
        return String.format(Locale.US, "$%s*%02X\r\n", body, sum);
    }
}
