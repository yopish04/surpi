package id.survey.rover.core;

/**
 * Horizontal local calibration ("localization" / site calibration), 2D similarity (4 parameters):
 *   [N]   [N0]   [a  -b] [n - n0]
 *   [E] = [E0] + [b   a] [e - e0]
 * with a = s·cos θ, b = s·sin θ, (n, e) the GNSS grid and (N, E) the local coordinates.
 * One control point gives a shift only; two or more also rotation and scale (least squares).
 * With fixScale the scale is held at 1 (shift and rotation only).
 */
public final class Helmert2D {
    public double n0, e0, bigN0, bigE0, a = 1, b = 0;
    public int count;
    public double[] resN = new double[0], resE = new double[0];
    public double rms;

    public double scale() { return Math.hypot(a, b); }
    public double scalePpm() { return (scale() - 1) * 1e6; }
    /** Rotation, degrees, positive from grid north towards east. */
    public double rotationDeg() { return Math.toDegrees(Math.atan2(b, a)); }

    public double[] apply(double n, double e) {
        double dn = n - n0, de = e - e0;
        return new double[]{bigN0 + a * dn - b * de, bigE0 + b * dn + a * de};
    }

    /** Local {N, E} back to the GNSS grid {n, e}. */
    public double[] inverse(double bigN, double bigE) {
        double dN = bigN - bigN0, dE = bigE - bigE0, k = a * a + b * b;
        return new double[]{n0 + (a * dN + b * dE) / k, e0 + (-b * dN + a * dE) / k};
    }

    public static Helmert2D fit(double[] n, double[] e, double[] bigN, double[] bigE, boolean fixScale) {
        int k = n.length;
        if (k == 0) throw new IllegalArgumentException("Butuh minimal 1 titik ikat");
        Helmert2D h = new Helmert2D();
        h.count = k;
        for (int i = 0; i < k; i++) { h.n0 += n[i]; h.e0 += e[i]; h.bigN0 += bigN[i]; h.bigE0 += bigE[i]; }
        h.n0 /= k; h.e0 /= k; h.bigN0 /= k; h.bigE0 /= k;
        if (k >= 2) {
            double sxx = 0, sa = 0, sb = 0;
            for (int i = 0; i < k; i++) {
                double dn = n[i] - h.n0, de = e[i] - h.e0, dN = bigN[i] - h.bigN0, dE = bigE[i] - h.bigE0;
                sxx += dn * dn + de * de;
                sa += dn * dN + de * dE;
                sb += dn * dE - de * dN;
            }
            if (sxx > 1e-6) {
                if (fixScale) {
                    double t = Math.atan2(sb, sa);
                    h.a = Math.cos(t); h.b = Math.sin(t);
                } else {
                    h.a = sa / sxx; h.b = sb / sxx;
                }
            }
        }
        h.resN = new double[k]; h.resE = new double[k];
        double ss = 0;
        for (int i = 0; i < k; i++) {
            double[] q = h.apply(n[i], e[i]);
            h.resN[i] = bigN[i] - q[0];
            h.resE[i] = bigE[i] - q[1];
            ss += h.resN[i] * h.resN[i] + h.resE[i] * h.resE[i];
        }
        h.rms = Math.sqrt(ss / k);
        return h;
    }

    /** Length of a polyline {n, e}[]; closed adds the last-to-first side. */
    public static double length(double[][] v, boolean closed) {
        double s = 0;
        for (int i = 1; i < v.length; i++) s += Math.hypot(v[i][0] - v[i - 1][0], v[i][1] - v[i - 1][1]);
        if (closed && v.length > 2) s += Math.hypot(v[0][0] - v[v.length - 1][0], v[0][1] - v[v.length - 1][1]);
        return s;
    }

    /** Area of a polygon {n, e}[] (shoelace), m². */
    public static double area(double[][] v) {
        if (v.length < 3) return 0;
        double s = 0;
        for (int i = 0; i < v.length; i++) {
            double[] p = v[i], q = v[(i + 1) % v.length];
            s += p[1] * q[0] - q[1] * p[0];
        }
        return Math.abs(s) / 2;
    }
}
