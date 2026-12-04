package id.survey.rover.core;

/**
 * Transverse Mercator (UTM / TM-3 BPN) on WGS84, ported from the desktop app's geo.rs
 * (checked against an order-6 Krüger series: < 0.1 mm inside a zone).
 */
public final class Geo {
    private Geo() {}

    public static final double A = 6378137.0;
    public static final double INV_F = 298.257223563;
    public static final double DEG = Math.PI / 180.0;

    /** Projection parameters of a job. */
    public static final class Proj {
        public String name;
        public double cm;      // central meridian, degrees
        public double k0;      // scale
        public double fe;      // false easting
        public double fn;      // false northing
        public double lat0;    // origin latitude, degrees

        public Proj(String name, double cm, double k0, double fe, double fn) {
            this.name = name; this.cm = cm; this.k0 = k0; this.fe = fe; this.fn = fn; this.lat0 = 0;
        }

        /** BPN TM-3 zone such as "48.2" (zone 46.2 .. 54.1). */
        public static Proj tm3(String zone) {
            String[] p = zone.trim().split("\\.");
            int z = Integer.parseInt(p[0]);
            int half = Integer.parseInt(p[1]);
            double utmCm = z * 6.0 - 183.0;
            double cm = utmCm + (half == 1 ? -1.5 : 1.5);
            return new Proj("TM-3 " + zone, cm, 0.9999, 200000.0, 1500000.0);
        }

        public static Proj utm(int zone, boolean south) {
            return new Proj("UTM " + zone + (south ? "S" : "N"), zone * 6.0 - 183.0, 0.9996, 500000.0, south ? 10000000.0 : 0.0);
        }

        /** The BPN TM-3 zone that contains a longitude, e.g. 106.8 -> "48.2". */
        public static String tm3ZoneFor(double lon) {
            int z = (int) Math.floor((lon + 180.0) / 6.0) + 1;
            double utmCm = z * 6.0 - 183.0;
            return z + (lon < utmCm ? ".1" : ".2");
        }
    }

    private static double e2() {
        double f = 1.0 / INV_F;
        return 2 * f - f * f;
    }

    private static double meridianArc(double a, double e2, double phi) {
        double e4 = e2 * e2, e6 = e4 * e2, e8 = e6 * e2;
        double m0 = 1 - e2 / 4 - 3 * e4 / 64 - 5 * e6 / 256 - 175 * e8 / 16384;
        double m2 = 3.0 / 8 * (e2 + e4 / 4 + 15 * e6 / 128 - 455 * e8 / 4096);
        double m4 = 15.0 / 256 * (e4 + 3 * e6 / 4 - 77 * e8 / 128);
        double m6 = 35.0 / 3072 * (e6 - 41 * e8 / 32);
        double m8 = -315.0 / 131072 * e8;
        return a * (m0 * phi - m2 * Math.sin(2 * phi) + m4 * Math.sin(4 * phi) - m6 * Math.sin(6 * phi) + m8 * Math.sin(8 * phi));
    }

    /** Geographic (deg) to grid; returns {northing, easting}. */
    public static double[] toGrid(Proj p, double lat, double lon) {
        double e2 = e2();
        double ep2 = e2 / (1 - e2);
        double phi = lat * DEG;
        double dl = (lon - p.cm) * DEG;
        double s = Math.sin(phi), c = Math.cos(phi), t = Math.tan(phi);
        double t2 = t * t;
        double eta2 = ep2 * c * c;
        double n = A / Math.sqrt(1 - e2 * s * s);
        double aa = dl * c;
        double a2 = aa * aa;
        double m = meridianArc(A, e2, phi) - meridianArc(A, e2, p.lat0 * DEG);
        double north = p.fn + p.k0 * (m + n * t * (a2 / 2
                + (5 - t2 + 9 * eta2 + 4 * eta2 * eta2) * a2 * a2 / 24
                + (61 - 58 * t2 + t2 * t2 + 600 * eta2 - 330 * ep2) * a2 * a2 * a2 / 720));
        double east = p.fe + p.k0 * n * (aa
                + (1 - t2 + eta2) * a2 * aa / 6
                + (5 - 18 * t2 + t2 * t2 + 72 * eta2 - 58 * ep2) * a2 * a2 * aa / 120);
        return new double[]{north, east};
    }

    /** Grid to geographic; returns {lat, lon} degrees. */
    public static double[] toGeo(Proj p, double north, double east) {
        double e2 = e2();
        double ep2 = e2 / (1 - e2);
        double m = meridianArc(A, e2, p.lat0 * DEG) + (north - p.fn) / p.k0;
        double phi1 = m / A;
        for (int i = 0; i < 20; i++) {
            double f = meridianArc(A, e2, phi1) - m;
            double d = A * (1 - e2) / Math.pow(1 - e2 * Math.sin(phi1) * Math.sin(phi1), 1.5);
            phi1 -= f / d;
            if (Math.abs(f) < 1e-6) break;
        }
        double s = Math.sin(phi1), c = Math.cos(phi1), t = Math.tan(phi1);
        double t2 = t * t;
        double eta2 = ep2 * c * c;
        double n1 = A / Math.sqrt(1 - e2 * s * s);
        double r1 = A * (1 - e2) / Math.pow(1 - e2 * s * s, 1.5);
        double d = (east - p.fe) / (n1 * p.k0);
        double d2 = d * d;
        double lat = phi1 - (n1 * t / r1) * (d2 / 2
                - (5 + 3 * t2 + 10 * eta2 - 4 * eta2 * eta2 - 9 * ep2) * d2 * d2 / 24
                + (61 + 90 * t2 + 298 * eta2 + 45 * t2 * t2 - 252 * ep2 - 3 * eta2 * eta2) * d2 * d2 * d2 / 720);
        double lon = (d - (1 + 2 * t2 + eta2) * d2 * d / 6
                + (5 - 2 * eta2 + 28 * t2 - 3 * eta2 * eta2 + 8 * ep2 + 24 * t2 * t2) * d2 * d2 * d / 120) / c;
        return new double[]{lat / DEG, p.cm + lon / DEG};
    }

    /** Azimuth (deg from grid north, clockwise) and distance from (n1,e1) to (n2,e2). */
    public static double[] inverse(double n1, double e1, double n2, double e2) {
        double dn = n2 - n1, de = e2 - e1;
        double az = Math.atan2(de, dn) / DEG;
        if (az < 0) az += 360;
        return new double[]{az, Math.hypot(dn, de)};
    }

    /**
     * Station and offset of point P against a polyline (vertices {n,e}).
     * Returns {station from start, offset (right +), segment index, design z at foot or NaN}.
     */
    public static double[] stationOffset(double[][] line, double pn, double pe) {
        double best = Double.MAX_VALUE;
        double[] out = {Double.NaN, Double.NaN, -1, Double.NaN};
        double run = 0;
        for (int i = 0; i + 1 < line.length; i++) {
            double an = line[i][0], ae = line[i][1], bn = line[i + 1][0], be = line[i + 1][1];
            double dn = bn - an, de = be - ae;
            double len = Math.hypot(dn, de);
            if (len < 1e-9) continue;
            double un = dn / len, ue = de / len;
            double along = (pn - an) * un + (pe - ae) * ue;
            double clamped = Math.max(0, Math.min(len, along));
            double fn = an + un * clamped, fe = ae + ue * clamped;
            double dist = Math.hypot(pn - fn, pe - fe);
            if (dist < best) {
                best = dist;
                double off = (pe - ae) * un - (pn - an) * ue;
                double z = Double.NaN;
                if (line[i].length > 2 && line[i + 1].length > 2) {
                    z = line[i][2] + (line[i + 1][2] - line[i][2]) * (clamped / len);
                }
                out = new double[]{run + clamped, off, i, z};
            }
            run += len;
        }
        return out;
    }

    public static String dms(double deg) {
        String sign = deg < 0 ? "-" : "";
        double v = Math.abs(deg);
        int d = (int) Math.floor(v);
        double mf = (v - d) * 60;
        int m = (int) Math.floor(mf);
        double s = (mf - m) * 60;
        if (s >= 59.99995) { s = 0; m++; }
        if (m >= 60) { m = 0; d++; }
        return String.format(java.util.Locale.US, "%s%d°%02d'%07.4f\"", sign, d, m, s);
    }
}
