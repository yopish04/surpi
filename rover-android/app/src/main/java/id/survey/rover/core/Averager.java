package id.survey.rover.core;

/**
 * Collects consecutive epochs for one point and checks them against the quality limits.
 * A point is only accepted when every epoch meets the limits; one bad epoch restarts the count
 * (the same rule field controllers apply for "Fixed only + N epochs").
 */
public final class Averager {

    public static final class Limits {
        public boolean fixedOnly = true;
        public double maxHrms = 0.03;     // m, 1-sigma horizontal
        public double maxVrms = 0.05;     // m, 1-sigma vertical
        public double maxPdop = 4.0;
        public int minSats = 7;
        public double maxAge = 10.0;      // s
        public boolean requireGst = false;// refuse receivers that send no GST precision
        public int epochs = 5;
    }

    public static final class Result {
        public double lat, lon, h;        // mean ellipsoidal position
        public double alt;                // mean MSL altitude from the receiver
        public double sdN, sdE, sdH;      // spread of the epochs, m
        public double hrms, vrms, pdop;   // worst values seen (NaN when the receiver sent none)
        public int quality, sats, epochs;
    }

    private final Limits lim;
    private int n = 0;
    private double rLat, rLon, rH;          // first epoch, sums are kept relative to it
    private double sLat, sLon, sH, sAlt, qLat, qLon, qH;
    private double worstH, worstV, worstP;
    private int minSats, worstQ;
    private String lastReason = "";

    public Averager(Limits lim) { this.lim = lim; reset(); }

    public void reset() {
        n = 0; sLat = sLon = sH = sAlt = qLat = qLon = qH = 0;
        worstH = worstV = worstP = Double.NaN; minSats = Integer.MAX_VALUE; worstQ = Nmea.Q_FIXED;
    }

    public int count() { return n; }
    public boolean done() { return n >= lim.epochs; }
    public String lastReason() { return lastReason; }

    /** Why an epoch does not meet the limits, or null when it does. */
    public static String check(Nmea.Fix f, Limits lim, long nowMs) {
        if (nowMs - f.ggaAtMs > 3000) return "Tidak ada data GGA dari receiver";
        if (f.quality == 0 || Double.isNaN(f.lat)) return "Belum ada posisi";
        if (lim.fixedOnly && f.quality != Nmea.Q_FIXED) return "Solusi " + Nmea.qualityLabel(f.quality) + ", butuh Fixed";
        if (f.satsUsed < lim.minSats) return "Satelit " + f.satsUsed + " < " + lim.minSats;
        if (!Double.isNaN(f.pdop) && f.pdop > lim.maxPdop) return String.format(java.util.Locale.US, "PDOP %.1f > %.1f", f.pdop, lim.maxPdop);
        if (Double.isNaN(f.hrms)) {
            if (lim.requireGst) return "Receiver tidak mengirim GST (ketelitian)";
        } else {
            if (f.hrms > lim.maxHrms) return String.format(java.util.Locale.US, "HRMS %.3f > %.3f m", f.hrms, lim.maxHrms);
            if (!Double.isNaN(f.vrms) && f.vrms > lim.maxVrms) return String.format(java.util.Locale.US, "VRMS %.3f > %.3f m", f.vrms, lim.maxVrms);
        }
        if (f.quality == Nmea.Q_FIXED || f.quality == Nmea.Q_FLOAT || f.quality == Nmea.Q_DGPS) {
            if (!Double.isNaN(f.age) && f.age > lim.maxAge) return String.format(java.util.Locale.US, "Umur koreksi %.0f s > %.0f s", f.age, lim.maxAge);
        }
        return null;
    }

    /** Add one epoch. Returns false (and restarts) when the epoch fails the limits. */
    public boolean add(Nmea.Fix f, long nowMs) {
        String why = check(f, lim, nowMs);
        if (why != null) { lastReason = why; reset(); return false; }
        lastReason = "";
        n++;
        double h = f.ellH();
        if (n == 1) { rLat = f.lat; rLon = f.lon; rH = h; }
        double dLat = f.lat - rLat, dLon = f.lon - rLon, dH = h - rH;
        sLat += dLat; sLon += dLon; sH += dH; sAlt += f.alt;
        qLat += dLat * dLat; qLon += dLon * dLon; qH += dH * dH;
        worstH = worst(worstH, f.hrms);
        worstV = worst(worstV, f.vrms);
        worstP = worst(worstP, f.pdop);
        minSats = Math.min(minSats, f.satsUsed);
        if (rank(f.quality) < rank(worstQ)) worstQ = f.quality;
        return true;
    }

    /** Largest of the values seen; NaN only while none was reported. */
    private static double worst(double cur, double v) {
        if (Double.isNaN(v)) return cur;
        return Double.isNaN(cur) ? v : Math.max(cur, v);
    }

    private static int rank(int q) {
        switch (q) { case Nmea.Q_FIXED: return 5; case Nmea.Q_FLOAT: return 4; case Nmea.Q_DGPS: return 3; case Nmea.Q_SINGLE: return 2; default: return 1; }
    }

    public Result result() {
        Result r = new Result();
        r.epochs = n;
        double mLat = sLat / n, mLon = sLon / n, mH = sH / n;
        r.lat = rLat + mLat; r.lon = rLon + mLon; r.h = rH + mH; r.alt = sAlt / n;
        double mPerDegLat = 110574.0, mPerDegLon = 111320.0 * Math.cos(r.lat * Geo.DEG);
        r.sdN = Math.sqrt(Math.max(0, qLat / n - mLat * mLat)) * mPerDegLat;
        r.sdE = Math.sqrt(Math.max(0, qLon / n - mLon * mLon)) * mPerDegLon;
        r.sdH = Math.sqrt(Math.max(0, qH / n - mH * mH));
        r.hrms = worstH; r.vrms = worstV; r.pdop = worstP;
        r.quality = worstQ; r.sats = minSats == Integer.MAX_VALUE ? 0 : minSats;
        return r;
    }
}
