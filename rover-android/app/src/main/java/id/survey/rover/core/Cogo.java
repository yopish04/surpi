package id.survey.rover.core;

import java.util.ArrayList;
import java.util.List;

/**
 * Coordinate geometry for the field tools. Grid points are {n, e, z} (z may be NaN);
 * azimuths are degrees clockwise from grid north; offsets are positive to the right of the
 * direction of travel; angles at a station are measured clockwise.
 */
public final class Cogo {
    private Cogo() {}

    static double az(double[] a, double[] b) {
        double t = Math.toDegrees(Math.atan2(b[1] - a[1], b[0] - a[0]));
        return t < 0 ? t + 360 : t;
    }

    static double dist(double[] a, double[] b) { return Math.hypot(b[0] - a[0], b[1] - a[1]); }

    public static double norm360(double d) { d %= 360; return d < 0 ? d + 360 : d; }

    static double z(double[] p) { return p.length > 2 ? p[2] : Double.NaN; }

    /** Point at azimuth / horizontal distance from p (z of p). */
    public static double[] polar(double[] p, double azDeg, double d) {
        double t = Math.toRadians(azDeg);
        return new double[]{p[0] + d * Math.cos(t), p[1] + d * Math.sin(t), z(p)};
    }

    // ---------------------------------------------------------------- inverse
    /** {azimuth, horizontal distance, dZ, slope distance, slope %, slope angle deg (+ up)}. */
    public static double[] inverse(double[] a, double[] b) {
        double h = dist(a, b), dz = z(b) - z(a);
        double slopeDist = Double.isNaN(dz) ? Double.NaN : Math.hypot(h, dz);
        double pct = Double.isNaN(dz) || h < 1e-12 ? Double.NaN : dz / h * 100;
        double ang = Double.isNaN(dz) ? Double.NaN : Math.toDegrees(Math.atan2(dz, h));
        return new double[]{az(a, b), h, dz, slopeDist, pct, ang};
    }

    /** Clockwise angle at O from OA to OB, 0..360. */
    public static double includedAngle(double[] o, double[] a, double[] b) { return norm360(az(o, b) - az(o, a)); }

    // ---------------------------------------------------------------- along a line
    /** Station (along A→B from A) and offset (right +) of P; foot of the perpendicular with z on the line A–B. */
    public static double[] stationOffset(double[] a, double[] b, double[] p) {
        double len = dist(a, b);
        if (len < 1e-12) throw new IllegalArgumentException("Titik awal dan akhir sama");
        double un = (b[0] - a[0]) / len, ue = (b[1] - a[1]) / len;
        double st = (p[0] - a[0]) * un + (p[1] - a[1]) * ue;
        double off = (p[1] - a[1]) * un - (p[0] - a[0]) * ue;
        double fz = Double.isNaN(z(a)) || Double.isNaN(z(b)) ? Double.NaN : z(a) + (z(b) - z(a)) * st / len;
        return new double[]{st, off, a[0] + un * st, a[1] + ue * st, fz};
    }

    /** Point at a station along A→B (beyond B or before A too) and an offset (right +); z follows the grade of A–B. */
    public static double[] offsetPoint(double[] a, double[] b, double station, double offset) {
        double len = dist(a, b);
        if (len < 1e-12) throw new IllegalArgumentException("Titik awal dan akhir sama");
        double un = (b[0] - a[0]) / len, ue = (b[1] - a[1]) / len;
        double zz = Double.isNaN(z(a)) || Double.isNaN(z(b)) ? z(a) : z(a) + (z(b) - z(a)) * station / len;
        return new double[]{a[0] + un * station - ue * offset, a[1] + ue * station + un * offset, zz};
    }

    /**
     * Extend the line A→B by L beyond B (negative = back towards A).
     * useZ: L is the slope distance along the 3D line and z follows the grade; otherwise L is horizontal and z = z of B.
     */
    public static double[] extend(double[] a, double[] b, double l, boolean useZ) {
        double h = dist(a, b);
        if (h < 1e-12) throw new IllegalArgumentException("Titik A dan B sama");
        double dz = z(b) - z(a);
        if (useZ && !Double.isNaN(dz)) {
            double s3 = Math.hypot(h, dz);
            double hl = l * h / s3, zl = l * dz / s3;
            double[] p = polar(b, az(a, b), hl);
            p[2] = z(b) + zl;
            return p;
        }
        double[] p = polar(b, az(a, b), l);
        p[2] = z(b);
        return p;
    }

    /** n-1 points dividing A–B into n equal parts (z interpolated). */
    public static List<double[]> divide(double[] a, double[] b, int n) {
        if (n < 2) throw new IllegalArgumentException("Jumlah bagian minimal 2");
        List<double[]> out = new ArrayList<>();
        for (int i = 1; i < n; i++) {
            double t = (double) i / n;
            out.add(new double[]{a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t,
                    Double.isNaN(z(a)) || Double.isNaN(z(b)) ? Double.NaN : z(a) + (z(b) - z(a)) * t});
        }
        return out;
    }

    // ---------------------------------------------------------------- intersections
    /**
     * Intersection of lines A–B and C–D. Returns {n, e, z on A–B, angle between the lines (0..180),
     * t along A–B (0..1 inside), u along C–D}; null when parallel.
     */
    public static double[] intersect(double[] a, double[] b, double[] c, double[] d) {
        double r0 = b[0] - a[0], r1 = b[1] - a[1], s0 = d[0] - c[0], s1 = d[1] - c[1];
        double den = r0 * s1 - r1 * s0;
        if (Math.abs(den) < 1e-12 * Math.max(1, Math.hypot(r0, r1) * Math.hypot(s0, s1))) return null;
        double t = ((c[0] - a[0]) * s1 - (c[1] - a[1]) * s0) / den;
        double u = ((c[0] - a[0]) * r1 - (c[1] - a[1]) * r0) / den;
        double zz = Double.isNaN(z(a)) || Double.isNaN(z(b)) ? Double.NaN : z(a) + (z(b) - z(a)) * t;
        double ang = Math.abs(norm360(az(c, d) - az(a, b)));
        if (ang > 180) ang = 360 - ang;
        return new double[]{a[0] + r0 * t, a[1] + r1 * t, zz, ang, t, u};
    }

    /**
     * Forward intersection: angle alpha at A between A→B and A→P, beta at B between B→A and B→P.
     * left: P lies to the left of A→B. z of P = mean z of A and B.
     */
    public static double[] forwardIntersection(double[] a, double[] b, double alphaDeg, double betaDeg, boolean left) {
        double ab = az(a, b), ba = norm360(ab + 180);
        double aP = left ? ab - alphaDeg : ab + alphaDeg;
        double bP = left ? ba + betaDeg : ba - betaDeg;
        double[] a2 = polar(a, aP, 1000), b2 = polar(b, bP, 1000);
        double[] x = intersect(a, a2, b, b2);
        if (x == null || x[4] <= 0 || x[5] <= 0) throw new IllegalArgumentException("Sudut tidak membentuk segitiga (α + β harus < 180°)");
        return new double[]{x[0], x[1], meanZ(a, b)};
    }

    /** Distance intersection: P at distance l1 from A and l2 from B, on the left (or right) of A→B. */
    public static double[] distanceIntersection(double[] a, double[] b, double l1, double l2, boolean left) {
        double d = dist(a, b);
        if (d < 1e-12) throw new IllegalArgumentException("Titik A dan B sama");
        if (l1 + l2 < d - 1e-9 || Math.abs(l1 - l2) > d + 1e-9) throw new IllegalArgumentException("Jarak L1 dan L2 tidak bertemu (cek panjangnya)");
        double x = (l1 * l1 - l2 * l2 + d * d) / (2 * d);
        double h = Math.sqrt(Math.max(0, l1 * l1 - x * x));
        double[] p = offsetPoint(new double[]{a[0], a[1]}, new double[]{b[0], b[1]}, x, left ? -h : h);
        p[2] = meanZ(a, b);
        return p;
    }

    /** Point from A by angle alpha clockwise from the reference direction A→B, at horizontal distance l. */
    public static double[] angleDistance(double[] a, double[] b, double alphaDeg, double l) {
        return polar(a, az(a, b) + alphaDeg, l);
    }

    /** Bisector of the angle A-B-C at vertex B: {n, e, z of the point where it meets A–C, bisector azimuth, half angle}. */
    public static double[] bisector(double[] a, double[] b, double[] c) {
        double ang = includedAngle(b, a, c);
        double bis = norm360(az(b, a) + ang / 2);
        // angle bisector theorem: the bisector cuts A–C in the ratio |BA| : |BC|
        double ba = dist(b, a), bc = dist(b, c);
        if (ba < 1e-12 || bc < 1e-12) throw new IllegalArgumentException("Titik sudut sama dengan titik lain");
        double t = ba / (ba + bc);
        double zz = Double.isNaN(z(a)) || Double.isNaN(z(c)) ? Double.NaN : z(a) + (z(c) - z(a)) * t;
        double[] p = {a[0] + (c[0] - a[0]) * t, a[1] + (c[1] - a[1]) * t, zz};
        // the cut point lies on the bisector of the interior angle (< 180°); report that direction
        double inner = ang <= 180 ? ang : 360 - ang;
        return new double[]{p[0], p[1], p[2], az(b, p), inner / 2};
    }

    static double meanZ(double[] a, double[] b) {
        if (Double.isNaN(z(a))) return z(b);
        if (Double.isNaN(z(b))) return z(a);
        return (z(a) + z(b)) / 2;
    }

    // ---------------------------------------------------------------- area
    public static double area(List<double[]> v) {
        double s = 0;
        int n = v.size();
        for (int i = 0; i < n; i++) {
            double[] p = v.get(i), q = v.get((i + 1) % n);
            s += p[1] * q[0] - q[1] * p[0];
        }
        return Math.abs(s) / 2;
    }

    public static double perimeter(List<double[]> v) {
        double s = 0;
        for (int i = 0; i < v.size(); i++) s += dist(v.get(i), v.get((i + 1) % v.size()));
        return v.size() > 1 ? s : 0;
    }

    /** Part of a polygon on the left of the directed line through p with direction (dn, de). */
    static List<double[]> clipLeft(List<double[]> poly, double[] p, double dn, double de) {
        List<double[]> out = new ArrayList<>();
        int n = poly.size();
        for (int i = 0; i < n; i++) {
            double[] s = poly.get(i), t = poly.get((i + 1) % n);
            double fs = side(p, dn, de, s), ft = side(p, dn, de, t);
            if (fs >= 0) out.add(s);
            if ((fs >= 0) != (ft >= 0)) {
                double k = fs / (fs - ft);
                out.add(new double[]{s[0] + (t[0] - s[0]) * k, s[1] + (t[1] - s[1]) * k});
            }
        }
        return out;
    }

    /** > 0 when q is on the left of the line through p with direction (dn, de), in the plane with e to the right and n up. */
    static double side(double[] p, double dn, double de, double[] q) {
        return de * (q[0] - p[0]) - dn * (q[1] - p[1]);
    }

    /** Where the line crosses the polygon boundary (all crossings, ordered along the line). */
    static List<double[]> crossings(List<double[]> poly, double[] p, double dn, double de) {
        List<double[]> out = new ArrayList<>();
        int n = poly.size();
        for (int i = 0; i < n; i++) {
            double[] s = poly.get(i), t = poly.get((i + 1) % n);
            double fs = side(p, dn, de, s), ft = side(p, dn, de, t);
            if ((fs >= 0) != (ft >= 0)) {
                double k = fs / (fs - ft);
                out.add(new double[]{s[0] + (t[0] - s[0]) * k, s[1] + (t[1] - s[1]) * k});
            }
        }
        out.sort((x, y) -> Double.compare((x[0] - p[0]) * dn + (x[1] - p[1]) * de, (y[0] - p[0]) * dn + (y[1] - p[1]) * de));
        return out;
    }

    /**
     * Divide a polygon: cut off a part with the given area.
     * parallel: the cut line is parallel to side i (vertex i → i+1) and the part is the strip next to that side.
     * pivot: the cut line turns about vertex i and the part is the one that holds side i → i+1.
     * Returns the cut points (where the cut line meets the boundary, along the line), then {area of the part}.
     */
    public static List<double[]> divideArea(List<double[]> poly, double target, boolean parallel, int i) {
        int n = poly.size();
        if (n < 3) throw new IllegalArgumentException("Butuh minimal 3 titik batas");
        double total = area(poly);
        if (!(target > 0 && target < total)) throw new IllegalArgumentException(String.format(java.util.Locale.US, "Luas bagian harus antara 0 dan %.3f m²", total));
        double sg = 0;
        for (int k = 0; k < n; k++) { double[] p = poly.get(k), q = poly.get((k + 1) % n); sg += p[1] * q[0] - q[1] * p[0]; }
        int s = sg > 0 ? 1 : -1;                 // +1: counter-clockwise (inside is on the left of each side)
        double[] a = poly.get(((i % n) + n) % n), b = poly.get((((i % n) + n) % n + 1) % n);
        double dn = b[0] - a[0], de = b[1] - a[1], len = Math.hypot(dn, de);
        if (len < 1e-9) throw new IllegalArgumentException("Sisi acuan terlalu pendek");
        dn /= len; de /= len;
        double[] p0; double cn, ce;
        if (parallel) {
            double lo = 0, hi = 0;
            for (double[] q : poly) hi = Math.max(hi, s * side(a, dn, de, q));
            for (int it = 0; it < 200; it++) {
                double mid = (lo + hi) / 2;
                if (area(keepBehind(poly, shiftLeft(a, dn, de, s * mid), dn, de, s)) < target) lo = mid; else hi = mid;
            }
            p0 = shiftLeft(a, dn, de, s * (lo + hi) / 2); cn = dn; ce = de;
        } else {
            double lo = 0, hi = Math.PI;
            if (area(keepBehind(poly, a, rot(dn, de, s * hi)[0], rot(dn, de, s * hi)[1], s)) < target)
                throw new IllegalArgumentException("Garis lewat titik ini tidak bisa memotong luas sebesar itu; pilih titik putar lain");
            for (int it = 0; it < 200; it++) {
                double mid = (lo + hi) / 2;
                double[] d = rot(dn, de, s * mid);
                if (area(keepBehind(poly, a, d[0], d[1], s)) < target) lo = mid; else hi = mid;
            }
            double[] d = rot(dn, de, s * (lo + hi) / 2);
            p0 = a; cn = d[0]; ce = d[1];
        }
        List<double[]> cut = crossings(poly, p0, cn, ce);
        if (!parallel) {
            List<double[]> far = new ArrayList<>();
            far.add(new double[]{a[0], a[1]});
            for (double[] q : cut) if (Math.hypot(q[0] - a[0], q[1] - a[1]) > 1e-6) far.add(q);
            cut = far;
        }
        cut.add(new double[]{area(keepBehind(poly, p0, cn, ce, s))});
        return cut;
    }

    /** Direction (dn, de) turned counter-clockwise (in the e-right, n-up plane) by ang radians. */
    static double[] rot(double dn, double de, double ang) {
        double c = Math.cos(ang), si = Math.sin(ang);
        double x = de * c - dn * si, y = de * si + dn * c;   // x = e, y = n
        return new double[]{y, x};
    }

    /** The part on the side of the line opposite to the polygon's inside direction s (the part "behind" the line). */
    static List<double[]> keepBehind(List<double[]> poly, double[] p, double dn, double de, int s) {
        return s > 0 ? clipLeft(poly, p, -dn, -de) : clipLeft(poly, p, dn, de);
    }

    /** a moved by d to the left of the direction (dn, de) (e to the right, n up). */
    static double[] shiftLeft(double[] a, double dn, double de, double d) {
        return new double[]{a[0] + de * d, a[1] - dn * d};
    }

    // ---------------------------------------------------------------- volume (TIN)
    /** Delaunay triangulation (Bowyer–Watson) of points {n, e, ...}; returns index triples. */
    public static List<int[]> delaunay(List<double[]> pts) {
        int n = pts.size();
        List<int[]> tris = new ArrayList<>();
        if (n < 3) return tris;
        double minN = Double.MAX_VALUE, minE = Double.MAX_VALUE, maxN = -Double.MAX_VALUE, maxE = -Double.MAX_VALUE;
        for (double[] p : pts) { minN = Math.min(minN, p[0]); maxN = Math.max(maxN, p[0]); minE = Math.min(minE, p[1]); maxE = Math.max(maxE, p[1]); }
        double dm = Math.max(maxN - minN, maxE - minE) * 20 + 1, cn = (minN + maxN) / 2, ce = (minE + maxE) / 2;
        // work in coordinates relative to the centre for numerical safety
        double[][] v = new double[n + 3][];
        for (int i = 0; i < n; i++) v[i] = new double[]{pts.get(i)[0] - cn, pts.get(i)[1] - ce};
        v[n] = new double[]{-dm, -dm}; v[n + 1] = new double[]{-dm, 2 * dm}; v[n + 2] = new double[]{2 * dm, -dm};
        List<int[]> t = new ArrayList<>();
        t.add(new int[]{n, n + 1, n + 2});
        for (int i = 0; i < n; i++) {
            List<int[]> bad = new ArrayList<>();
            for (int[] tr : t) if (inCircle(v[tr[0]], v[tr[1]], v[tr[2]], v[i])) bad.add(tr);
            List<int[]> edges = new ArrayList<>();
            for (int[] tr : bad) {
                int[][] es = {{tr[0], tr[1]}, {tr[1], tr[2]}, {tr[2], tr[0]}};
                for (int[] e : es) {
                    boolean shared = false;
                    for (int[] o : bad) {
                        if (o == tr) continue;
                        if (hasEdge(o, e[0], e[1])) { shared = true; break; }
                    }
                    if (!shared) edges.add(e);
                }
            }
            t.removeAll(bad);
            for (int[] e : edges) t.add(new int[]{e[0], e[1], i});
        }
        for (int[] tr : t) if (tr[0] < n && tr[1] < n && tr[2] < n) tris.add(tr);
        return tris;
    }

    private static boolean hasEdge(int[] t, int a, int b) {
        int c = 0;
        for (int x : t) if (x == a || x == b) c++;
        return c == 2;
    }

    private static boolean inCircle(double[] a, double[] b, double[] c, double[] p) {
        double ax = a[1] - p[1], ay = a[0] - p[0], bx = b[1] - p[1], by = b[0] - p[0], cx = c[1] - p[1], cy = c[0] - p[0];
        double det = (ax * ax + ay * ay) * (bx * cy - cx * by) - (bx * bx + by * by) * (ax * cy - cx * ay) + (cx * cx + cy * cy) * (ax * by - bx * ay);
        double orient = (b[1] - a[1]) * (c[0] - a[0]) - (c[1] - a[1]) * (b[0] - a[0]);
        return orient > 0 ? det > 0 : det < 0;
    }

    /**
     * Cut and fill between a TIN through the points {n, e, z} and the level reference height, exact per triangle
     * (prisms split where the surface crosses the reference). Triangles with a side longer than maxEdge (0 = no
     * limit) are left out (they bridge gaps at the outline). Returns {cut m³, fill m³, plan area m², triangles}.
     */
    public static double[] volume(List<double[]> pts, double ref, double maxEdge) {
        double cut = 0, fill = 0, area = 0;
        int used = 0;
        for (int[] t : delaunay(pts)) {
            double[] a = pts.get(t[0]), b = pts.get(t[1]), c = pts.get(t[2]);
            if (maxEdge > 0 && (dist(a, b) > maxEdge || dist(b, c) > maxEdge || dist(c, a) > maxEdge)) continue;
            double A = Math.abs((b[1] - a[1]) * (c[0] - a[0]) - (c[1] - a[1]) * (b[0] - a[0])) / 2;
            if (A < 1e-12) continue;
            double[] h = {a[2] - ref, b[2] - ref, c[2] - ref};
            double total = A * (h[0] + h[1] + h[2]) / 3;
            int pos = 0;
            for (double x : h) if (x > 0) pos++;
            double c1, f1;
            if (pos == 3 || (pos == 0 && h[0] >= 0 && h[1] >= 0 && h[2] >= 0)) { c1 = Math.max(0, total); f1 = 0; }
            else if (pos == 0) { c1 = 0; f1 = -total; }
            else {
                // the vertex alone on its side forms a small pyramid: V = A·h³ / (3·(h−h1)(h−h2))
                double lone, o1, o2;
                if (pos == 1) {
                    int k = h[0] > 0 ? 0 : h[1] > 0 ? 1 : 2;
                    lone = h[k]; o1 = h[(k + 1) % 3]; o2 = h[(k + 2) % 3];
                    c1 = A * lone * lone * lone / (3 * (lone - o1) * (lone - o2));
                    f1 = c1 - total;
                } else {
                    int k = h[0] <= 0 ? 0 : h[1] <= 0 ? 1 : 2;
                    lone = h[k]; o1 = h[(k + 1) % 3]; o2 = h[(k + 2) % 3];
                    f1 = -A * lone * lone * lone / (3 * (lone - o1) * (lone - o2));
                    c1 = total + f1;
                }
            }
            cut += c1; fill += f1; area += A; used++;
        }
        return new double[]{cut, fill, area, used};
    }

    // ---------------------------------------------------------------- ellipsoid (WGS84)
    /** Vincenty inverse: {distance m, initial azimuth, final azimuth} between two lat/lon (deg). */
    public static double[] vincenty(double lat1, double lon1, double lat2, double lon2) {
        double a = Geo.A, f = 1 / Geo.INV_F, b = a * (1 - f);
        double L = Math.toRadians(lon2 - lon1);
        double U1 = Math.atan((1 - f) * Math.tan(Math.toRadians(lat1))), U2 = Math.atan((1 - f) * Math.tan(Math.toRadians(lat2)));
        double sinU1 = Math.sin(U1), cosU1 = Math.cos(U1), sinU2 = Math.sin(U2), cosU2 = Math.cos(U2);
        double lambda = L, lp, sinS, cosS, sig, sinA, cos2A, cos2Sm;
        int it = 0;
        do {
            double sinL = Math.sin(lambda), cosL = Math.cos(lambda);
            sinS = Math.sqrt(Math.pow(cosU2 * sinL, 2) + Math.pow(cosU1 * sinU2 - sinU1 * cosU2 * cosL, 2));
            if (sinS == 0) return new double[]{0, 0, 0};
            cosS = sinU1 * sinU2 + cosU1 * cosU2 * cosL;
            sig = Math.atan2(sinS, cosS);
            sinA = cosU1 * cosU2 * sinL / sinS;
            cos2A = 1 - sinA * sinA;
            cos2Sm = cos2A == 0 ? 0 : cosS - 2 * sinU1 * sinU2 / cos2A;
            double C = f / 16 * cos2A * (4 + f * (4 - 3 * cos2A));
            lp = lambda;
            lambda = L + (1 - C) * f * sinA * (sig + C * sinS * (cos2Sm + C * cosS * (-1 + 2 * cos2Sm * cos2Sm)));
        } while (Math.abs(lambda - lp) > 1e-12 && ++it < 200);
        double u2 = cos2A * (a * a - b * b) / (b * b);
        double A2 = 1 + u2 / 16384 * (4096 + u2 * (-768 + u2 * (320 - 175 * u2)));
        double B2 = u2 / 1024 * (256 + u2 * (-128 + u2 * (74 - 47 * u2)));
        double dS = B2 * sinS * (cos2Sm + B2 / 4 * (cosS * (-1 + 2 * cos2Sm * cos2Sm) - B2 / 6 * cos2Sm * (-3 + 4 * sinS * sinS) * (-3 + 4 * cos2Sm * cos2Sm)));
        double s = b * A2 * (sig - dS);
        double sinL = Math.sin(lambda), cosL = Math.cos(lambda);
        double a1 = Math.toDegrees(Math.atan2(cosU2 * sinL, cosU1 * sinU2 - sinU1 * cosU2 * cosL));
        double a2 = Math.toDegrees(Math.atan2(cosU1 * sinL, -sinU1 * cosU2 + cosU1 * sinU2 * cosL));
        return new double[]{s, norm360(a1), norm360(a2)};
    }

    /** Great-circle distance on the mean sphere R = 6371008.8 m (haversine). */
    public static double greatCircle(double lat1, double lon1, double lat2, double lon2) {
        double p1 = Math.toRadians(lat1), p2 = Math.toRadians(lat2), dp = p2 - p1, dl = Math.toRadians(lon2 - lon1);
        double h = Math.sin(dp / 2) * Math.sin(dp / 2) + Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) * Math.sin(dl / 2);
        return 2 * 6371008.8 * Math.asin(Math.min(1, Math.sqrt(h)));
    }

    /** Geographic (deg, ellipsoidal height) to Earth-centred XYZ on WGS84. */
    public static double[] toXyz(double lat, double lon, double h) {
        double f = 1 / Geo.INV_F, e2 = 2 * f - f * f;
        double p = Math.toRadians(lat), l = Math.toRadians(lon);
        double N = Geo.A / Math.sqrt(1 - e2 * Math.sin(p) * Math.sin(p));
        return new double[]{(N + h) * Math.cos(p) * Math.cos(l), (N + h) * Math.cos(p) * Math.sin(l), (N * (1 - e2) + h) * Math.sin(p)};
    }

    public static double[] fromXyz(double x, double y, double zz) {
        double f = 1 / Geo.INV_F, e2 = 2 * f - f * f;
        double lon = Math.atan2(y, x), p = Math.hypot(x, y);
        double lat = Math.atan2(zz, p * (1 - e2)), h = 0;
        for (int i = 0; i < 10; i++) {
            double N = Geo.A / Math.sqrt(1 - e2 * Math.sin(lat) * Math.sin(lat));
            h = p / Math.cos(lat) - N;
            lat = Math.atan2(zz, p * (1 - e2 * N / (N + h)));
        }
        return new double[]{Math.toDegrees(lat), Math.toDegrees(lon), h};
    }

    /** Mean radius of curvature sqrt(M·N) at a latitude. */
    public static double meanRadius(double lat) {
        double f = 1 / Geo.INV_F, e2 = 2 * f - f * f, s = Math.sin(Math.toRadians(lat));
        double w = Math.sqrt(1 - e2 * s * s);
        double M = Geo.A * (1 - e2) / (w * w * w), N = Geo.A / w;
        return Math.sqrt(M * N);
    }

    /** Point scale factor of a projection at lat/lon (numerically, from 50 m steps east and north). */
    public static double gridScale(Geo.Proj p, double lat, double lon) {
        double d = 50;
        double[] g0 = Geo.toGrid(p, lat, lon);
        double dLat = Math.toDegrees(d / meanRadius(lat)), dLon = dLat / Math.cos(Math.toRadians(lat));
        double[] gn = Geo.toGrid(p, lat + dLat, lon), ge = Geo.toGrid(p, lat, lon + dLon);
        double sn = Math.hypot(gn[0] - g0[0], gn[1] - g0[1]) / vincenty(lat, lon, lat + dLat, lon)[0];
        double se = Math.hypot(ge[0] - g0[0], ge[1] - g0[1]) / vincenty(lat, lon, lat, lon + dLon)[0];
        return (sn + se) / 2;
    }

    // ---------------------------------------------------------------- curves
    /**
     * Horizontal curve with equal spirals (Spiral–Circle–Spiral, Bina Marga / AASHTO formulas).
     * delta: deflection angle (deg), r: radius, ls: spiral length (0 = simple circular curve).
     * Returns {θs deg, p, k, Ts, Es, Lc, L total, Xs, Ys}.
     */
    public static double[] curve(double delta, double r, double ls) {
        if (r <= 0) throw new IllegalArgumentException("Jari-jari harus > 0");
        double d = Math.toRadians(delta);
        double ts = ls / (2 * r);
        if (2 * ts > d) throw new IllegalArgumentException("Lengkung peralihan terlalu panjang untuk sudut ini (2θs > Δ)");
        double p = ls == 0 ? 0 : ls * ls / (24 * r) - Math.pow(ls, 4) / (2688 * r * r * r);
        double k = ls == 0 ? 0 : ls / 2 - Math.pow(ls, 3) / (240 * r * r);
        double T = (r + p) * Math.tan(d / 2) + k;
        double E = (r + p) / Math.cos(d / 2) - r;
        double lc = r * (d - 2 * ts);
        double xs = ls - Math.pow(ls, 3) / (40 * r * r), ys = ls * ls / (6 * r) - Math.pow(ls, 4) / (336 * r * r * r);
        return new double[]{Math.toDegrees(ts), p, k, T, E, lc, lc + 2 * ls, xs, ys};
    }

    // ---------------------------------------------------------------- calculator
    /** Expression with + − × ÷ ^ ( ), pi, sqrt, sin cos tan asin acos atan (degrees), abs, ln, log. */
    public static double eval(String s) {
        Expr e = new Expr(s.replace('×', '*').replace('÷', '/').replace(',', '.').replace('−', '-'));
        double v = e.sum();
        e.ws();
        if (e.i < e.s.length()) throw new IllegalArgumentException("Tidak dimengerti di: " + e.s.substring(e.i));
        return v;
    }

    private static final class Expr {
        final String s; int i;
        Expr(String s) { this.s = s; }
        void ws() { while (i < s.length() && s.charAt(i) == ' ') i++; }
        boolean eat(char c) { ws(); if (i < s.length() && s.charAt(i) == c) { i++; return true; } return false; }
        double sum() { double v = prod(); while (true) { if (eat('+')) v += prod(); else if (eat('-')) v -= prod(); else return v; } }
        double prod() { double v = pow(); while (true) { if (eat('*')) v *= pow(); else if (eat('/')) v /= pow(); else return v; } }
        double pow() { double b = unary(); if (eat('^')) return Math.pow(b, pow()); return b; }
        double unary() { if (eat('-')) return -unary(); if (eat('+')) return unary(); return atom(); }
        double atom() {
            ws();
            if (eat('(')) { double v = sum(); if (!eat(')')) throw new IllegalArgumentException("Kurung tutup kurang"); return v; }
            int st = i;
            if (i < s.length() && (Character.isDigit(s.charAt(i)) || s.charAt(i) == '.')) {
                while (i < s.length() && (Character.isDigit(s.charAt(i)) || s.charAt(i) == '.')) i++;
                if (i < s.length() && (s.charAt(i) == 'e' || s.charAt(i) == 'E')) {
                    int save = i; i++;
                    if (i < s.length() && (s.charAt(i) == '+' || s.charAt(i) == '-')) i++;
                    if (i < s.length() && Character.isDigit(s.charAt(i))) { while (i < s.length() && Character.isDigit(s.charAt(i))) i++; } else i = save;
                }
                return Double.parseDouble(s.substring(st, i));
            }
            while (i < s.length() && Character.isLetter(s.charAt(i))) i++;
            String f = s.substring(st, i).toLowerCase(java.util.Locale.ROOT);
            if (f.equals("pi")) return Math.PI;
            if (f.isEmpty()) throw new IllegalArgumentException("Ekspresi tidak lengkap");
            double x = atom();
            switch (f) {
                case "sqrt": return Math.sqrt(x);
                case "sin": return Math.sin(Math.toRadians(x));
                case "cos": return Math.cos(Math.toRadians(x));
                case "tan": return Math.tan(Math.toRadians(x));
                case "asin": return Math.toDegrees(Math.asin(x));
                case "acos": return Math.toDegrees(Math.acos(x));
                case "atan": return Math.toDegrees(Math.atan(x));
                case "abs": return Math.abs(x);
                case "ln": return Math.log(x);
                case "log": return Math.log10(x);
                default: throw new IllegalArgumentException("Fungsi tidak dikenal: " + f);
            }
        }
    }

    /** "dd.mmss" or "dd mm ss" or decimal → decimal degrees. Accepts "123°45'6.7\"" too. */
    public static double parseAngle(String t) {
        String s = t.trim().replace('°', ' ').replace('\'', ' ').replace('"', ' ').replace(',', '.');
        String[] p = s.trim().split("\\s+");
        if (p.length >= 2) {
            double d = Double.parseDouble(p[0]), m = Double.parseDouble(p[1]), sec = p.length > 2 ? Double.parseDouble(p[2]) : 0;
            double sign = p[0].startsWith("-") ? -1 : 1;
            return sign * (Math.abs(d) + m / 60 + sec / 3600);
        }
        return Double.parseDouble(p[0]);
    }
}
