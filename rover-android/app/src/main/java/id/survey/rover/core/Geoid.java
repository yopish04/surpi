package id.survey.rover.core;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.TreeSet;

/**
 * Geoid undulation grid (N, metres): orthometric height H = ellipsoidal height h − N.
 * Reads the formats used in the field:
 *  - .ggf  "TNL GRID FILE" (SurPad / Trimble; e.g. EGM96.ggf shipped in SurPad)
 *  - .gtx  NOAA/PROJ vertical grid (e.g. INAGeoid2020 in EPSG)
 *  - text  "lon lat N" or "lat lon N" rows of a regular grid (e.g. grids published by BIG)
 * Interpolation modes match SurPad's Geoid File screen: Bilinear, Quadratic, Bi Cubic Spline.
 */
public final class Geoid {

    public enum Mode { BILINEAR, BIQUADRATIC, BICUBIC }

    public String name = "";
    /** South-west node and spacing, degrees. Row 0 is the southern row. */
    public double lat0, lon0, dlat, dlon;
    public int rows, cols;
    public float[] n;            // rows * cols, NaN = no data
    boolean global;              // longitudes wrap around 360°

    public double latMax() { return lat0 + (rows - 1) * dlat; }
    public double lonMax() { return lon0 + (cols - 1) * dlon; }

    private float node(int r, int c) {
        if (global) { c %= cols - (closesCircle() ? 1 : 0); if (c < 0) c += cols - (closesCircle() ? 1 : 0); }
        if (r < 0 || r >= rows || c < 0 || c >= cols) return Float.NaN;
        return n[r * cols + c];
    }

    private boolean closesCircle() { return Math.abs((cols - 1) * dlon - 360.0) < 1e-6; }

    /** True when the point lies inside the grid (with data around it). */
    public boolean covers(double lat, double lon) { return !Double.isNaN(undulation(lat, lon, Mode.BILINEAR)); }

    private double colOf(double lon) {
        double x = lon - lon0;
        if (global) { x %= 360.0; if (x < 0) x += 360.0; }
        else if (x < -1e-9 && lon0 >= 0) { x += 360.0; }  // grid stored as 0..360, point in -180..180
        return x / dlon;
    }

    /** Undulation N at (lat, lon) in degrees, or NaN outside the grid. */
    public double undulation(double lat, double lon, Mode mode) {
        double y = (lat - lat0) / dlat;
        double x = colOf(lon);
        if (y < -1e-9 || y > rows - 1 + 1e-9) return Double.NaN;
        if (!global && (x < -1e-9 || x > cols - 1 + 1e-9)) return Double.NaN;
        int r = (int) Math.floor(y), c = (int) Math.floor(x);
        if (r >= rows - 1) r = rows - 2;
        if (!global && c >= cols - 1) c = cols - 2;
        double fy = y - r, fx = x - c;
        switch (mode) {
            case BIQUADRATIC: {
                // 3x3 nodes around the nearest node, quadratic Lagrange in each direction
                int rc = (int) Math.round(y), cc = (int) Math.round(x);
                rc = Math.max(1, Math.min(rows - 2, rc));
                if (!global) cc = Math.max(1, Math.min(cols - 2, cc));
                double ty = y - rc, tx = x - cc;
                double[] col = new double[3];
                for (int i = -1; i <= 1; i++) {
                    double a = node(rc + i, cc - 1), b = node(rc + i, cc), d = node(rc + i, cc + 1);
                    col[i + 1] = quad(a, b, d, tx);
                }
                double v = quad(col[0], col[1], col[2], ty);
                return Double.isNaN(v) ? bilinear(r, c, fy, fx) : v;
            }
            case BICUBIC: {
                double[] col = new double[4];
                for (int i = -1; i <= 2; i++) {
                    col[i + 1] = spline4(node(r + i, c - 1), node(r + i, c), node(r + i, c + 1), node(r + i, c + 2), fx);
                }
                double v = spline4(col[0], col[1], col[2], col[3], fy);
                return Double.isNaN(v) ? bilinear(r, c, fy, fx) : v;
            }
            default:
                return bilinear(r, c, fy, fx);
        }
    }

    private double bilinear(int r, int c, double fy, double fx) {
        double a = node(r, c), b = node(r, c + 1), d = node(r + 1, c), e = node(r + 1, c + 1);
        return a * (1 - fx) * (1 - fy) + b * fx * (1 - fy) + d * (1 - fx) * fy + e * fx * fy;
    }

    /** Quadratic through (-1,a), (0,b), (1,c) evaluated at t. */
    static double quad(double a, double b, double c, double t) {
        return b + t * (c - a) / 2 + t * t * (a - 2 * b + c) / 2;
    }

    /** Natural cubic spline through 4 equally spaced nodes (-1,0,1,2), evaluated at t in [0,1]. */
    static double spline4(double p0, double p1, double p2, double p3, double t) {
        if (Double.isNaN(p0)) p0 = 2 * p1 - p2;
        if (Double.isNaN(p3)) p3 = 2 * p2 - p1;
        // second derivatives at the two interior nodes (natural ends: M0 = M3 = 0)
        double r1 = 6 * (p0 - 2 * p1 + p2), r2 = 6 * (p1 - 2 * p2 + p3);
        double m1 = (4 * r1 - r2) / 15.0, m2 = (4 * r2 - r1) / 15.0;
        double u = 1 - t;
        return u * p1 + t * p2 + ((u * u * u - u) * m1 + (t * t * t - t) * m2) / 6.0;
    }

    // ---------------- readers ----------------

    public static Geoid read(String fileName, byte[] data) throws IOException {
        String l = fileName.toLowerCase(Locale.ROOT);
        if (data.length > 16 && new String(data, 2, 13, StandardCharsets.US_ASCII).equals("TNL GRID FILE")) return readGgf(fileName, data);
        if (l.endsWith(".gtx")) return readGtx(fileName, data);
        if (l.endsWith(".ggf")) return readGgf(fileName, data);
        return readText(fileName, data);
    }

    public static byte[] readAll(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        byte[] buf = new byte[65536];
        int k;
        while ((k = in.read(buf)) > 0) b.write(buf, 0, k);
        return b.toByteArray();
    }

    /** "TNL GRID FILE" (.ggf): little-endian header, float32 rows from north to south. */
    static Geoid readGgf(String fileName, byte[] d) throws IOException {
        if (d.length < 162) throw new IOException("File GGF terlalu pendek");
        ByteBuffer b = ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN);
        Geoid g = new Geoid();
        int end = 16;
        while (end < 48 && d[end] != 0) end++;
        g.name = new String(d, 16, end - 16, StandardCharsets.US_ASCII).trim();
        if (g.name.isEmpty()) g.name = fileName;
        double latMin = b.getDouble(48), latMax = b.getDouble(56), lonMin = b.getDouble(64), lonMax = b.getDouble(72);
        g.dlat = b.getDouble(80); g.dlon = b.getDouble(88);
        g.rows = b.getInt(96); g.cols = b.getInt(100);
        check(g);
        long need = 146L + 4L * g.rows * g.cols;
        if (d.length < need) throw new IOException("Isi file GGF kurang (" + d.length + " < " + need + " byte)");
        if (Math.abs(latMin + (g.rows - 1) * g.dlat - latMax) > g.dlat * 0.01) throw new IOException("Header GGF tidak konsisten (lintang)");
        if (Math.abs(lonMin + (g.cols - 1) * g.dlon - lonMax) > g.dlon * 0.01) throw new IOException("Header GGF tidak konsisten (bujur)");
        g.lat0 = latMin; g.lon0 = lonMin;
        g.n = new float[g.rows * g.cols];
        for (int fileRow = 0; fileRow < g.rows; fileRow++) {
            int r = g.rows - 1 - fileRow;   // first row in the file is the northern one
            int base = 146 + fileRow * g.cols * 4;
            for (int c = 0; c < g.cols; c++) g.n[r * g.cols + c] = clean(b.getFloat(base + c * 4));
        }
        g.global = Math.abs((g.cols - 1) * g.dlon - 360.0) < 1e-6 || Math.abs(g.cols * g.dlon - 360.0) < 1e-6;
        return g;
    }

    /** .gtx: big-endian lat0, lon0, dlat, dlon (double), rows, cols (int32), float32 rows from south. */
    static Geoid readGtx(String fileName, byte[] d) throws IOException {
        if (d.length < 40) throw new IOException("File GTX terlalu pendek");
        ByteBuffer b = ByteBuffer.wrap(d).order(ByteOrder.BIG_ENDIAN);
        Geoid g = new Geoid();
        g.name = fileName;
        g.lat0 = b.getDouble(0); g.lon0 = b.getDouble(8); g.dlat = b.getDouble(16); g.dlon = b.getDouble(24);
        g.rows = b.getInt(32); g.cols = b.getInt(36);
        check(g);
        long need = 40L + 4L * g.rows * g.cols;
        if (d.length < need) throw new IOException("Isi file GTX kurang (" + d.length + " < " + need + " byte)");
        if (g.lon0 > 180) g.lon0 -= 360;
        g.n = new float[g.rows * g.cols];
        for (int i = 0; i < g.rows * g.cols; i++) g.n[i] = clean(b.getFloat(40 + i * 4));
        g.global = Math.abs(g.cols * g.dlon - 360.0) < 1e-6 || Math.abs((g.cols - 1) * g.dlon - 360.0) < 1e-6;
        return g;
    }

    /** Text grid: one node per line, "lon lat N" (default) or "lat lon N" (when the first column fits latitude and the second does not). */
    static Geoid readText(String fileName, byte[] d) throws IOException {
        String text = new String(d, StandardCharsets.UTF_8);
        List<double[]> pts = new ArrayList<>();
        for (String line : text.split("\r?\n")) {
            String t = line.trim();
            if (t.isEmpty() || t.startsWith("#") || t.startsWith("//")) continue;
            String[] f = t.split("[,;\\s]+");
            if (f.length < 3) continue;
            double a = Nmea.toD(f[0]), b = Nmea.toD(f[1]), c = Nmea.toD(f[2]);
            if (Double.isNaN(a) || Double.isNaN(b) || Double.isNaN(c)) continue;
            pts.add(new double[]{a, b, c});
        }
        if (pts.size() < 4) throw new IOException("File teks tidak berisi grid (butuh baris: bujur lintang undulasi)");
        boolean latFirst = true, lonFirst = true;
        for (double[] p : pts) {
            if (Math.abs(p[0]) > 90) latFirst = false;
            if (Math.abs(p[1]) > 90) lonFirst = false;
        }
        boolean lonIsFirst = !latFirst || lonFirst; // ambiguous (both fit) -> "lon lat N", as BIG publishes
        TreeSet<Double> lats = new TreeSet<>(), lons = new TreeSet<>();
        for (double[] p : pts) {
            double lon = lonIsFirst ? p[0] : p[1], lat = lonIsFirst ? p[1] : p[0];
            lats.add(round9(lat)); lons.add(round9(lon));
        }
        Geoid g = new Geoid();
        g.name = fileName;
        g.rows = lats.size(); g.cols = lons.size();
        if (g.rows < 2 || g.cols < 2) throw new IOException("Grid teks butuh minimal 2 lintang dan 2 bujur");
        g.lat0 = lats.first(); g.lon0 = lons.first();
        g.dlat = (lats.last() - lats.first()) / (g.rows - 1);
        g.dlon = (lons.last() - lons.first()) / (g.cols - 1);
        check(g);
        g.n = new float[g.rows * g.cols];
        java.util.Arrays.fill(g.n, Float.NaN);
        for (double[] p : pts) {
            double lon = lonIsFirst ? p[0] : p[1], lat = lonIsFirst ? p[1] : p[0];
            int r = (int) Math.round((lat - g.lat0) / g.dlat), c = (int) Math.round((lon - g.lon0) / g.dlon);
            if (Math.abs(g.lat0 + r * g.dlat - lat) > g.dlat * 0.01 || Math.abs(g.lon0 + c * g.dlon - lon) > g.dlon * 0.01) {
                throw new IOException("Titik grid tidak beraturan pada " + lat + ", " + lon);
            }
            g.n[r * g.cols + c] = (float) p[2];
        }
        return g;
    }

    private static double round9(double v) { return Math.round(v * 1e9) / 1e9; }

    private static float clean(float v) {
        return (Float.isNaN(v) || v < -1000 || v > 1000 || Math.abs(v + 88.8888f) < 1e-3) ? Float.NaN : v;
    }

    private static void check(Geoid g) throws IOException {
        if (g.rows < 2 || g.cols < 2 || g.rows > 20000 || g.cols > 40000 || !(g.dlat > 0) || !(g.dlon > 0)) {
            throw new IOException("Header grid tidak masuk akal (" + g.rows + "x" + g.cols + ")");
        }
    }

    /** Cut a smaller area (e.g. Indonesia) out of a larger grid. */
    public Geoid crop(double latS, double latN, double lonW, double lonE) throws IOException {
        Geoid g = new Geoid();
        g.name = name;
        g.dlat = dlat; g.dlon = dlon;
        int r0 = (int) Math.floor((latS - lat0) / dlat), r1 = (int) Math.ceil((latN - lat0) / dlat);
        r0 = Math.max(0, r0); r1 = Math.min(rows - 1, r1);
        double c0f = Math.floor(colOf(lonW)), c1f = Math.ceil(colOf(lonE));
        int c0 = (int) c0f, c1 = (int) c1f;
        if (!global) { c0 = Math.max(0, c0); c1 = Math.min(cols - 1, c1); }
        if (r1 <= r0 || c1 <= c0) throw new IOException("Area potong di luar grid");
        g.rows = r1 - r0 + 1; g.cols = c1 - c0 + 1;
        g.lat0 = lat0 + r0 * dlat;
        g.lon0 = lon0 + c0 * dlon;
        if (g.lon0 >= 180) g.lon0 -= 360;
        g.n = new float[g.rows * g.cols];
        for (int r = 0; r < g.rows; r++) for (int c = 0; c < g.cols; c++) g.n[r * g.cols + c] = node(r0 + r, c0 + c);
        return g;
    }

    /** Write as .gtx (the compact form kept on the phone). */
    public byte[] toGtx() {
        ByteBuffer b = ByteBuffer.allocate(40 + 4 * rows * cols).order(ByteOrder.BIG_ENDIAN);
        b.putDouble(lat0).putDouble(lon0).putDouble(dlat).putDouble(dlon).putInt(rows).putInt(cols);
        for (float v : n) b.putFloat(Float.isNaN(v) ? -88.8888f : v);
        return b.array();
    }

    public String describe() {
        return String.format(Locale.US, "%s · %.4f..%.4f°, %.4f..%.4f° · grid %.4f° (%dx%d)",
                name, lat0, latMax(), lon0, lonMax(), dlat, rows, cols);
    }
}
