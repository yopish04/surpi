package id.survey.rover.core;

import java.util.Locale;

/**
 * Road stakeout along a centre line (polyline {n, e[, z]}): station (chainage) and offset,
 * right of the direction of travel positive.
 */
public final class Road {

    /** Total length of the centre line. */
    public static double length(double[][] line) {
        double s = 0;
        for (int i = 1; i < line.length; i++) s += Math.hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]);
        return s;
    }

    /**
     * Point at a chainage measured from the start of the line, moved sideways by offset (right +).
     * Returns {n, e, design z or NaN, azimuth of the line there in degrees}; null beyond the line.
     */
    public static double[] at(double[][] line, double chain, double offset) {
        if (line.length < 2 || chain < -1e-9) return null;
        double run = 0;
        for (int i = 0; i + 1 < line.length; i++) {
            double an = line[i][0], ae = line[i][1], bn = line[i + 1][0], be = line[i + 1][1];
            double len = Math.hypot(bn - an, be - ae);
            if (len < 1e-9) continue;
            boolean lastSeg = i + 2 == line.length;
            if (chain <= run + len + 1e-9 || lastSeg && chain <= run + len + 1e-6) {
                double t = Math.max(0, Math.min(1, (chain - run) / len));
                double un = (bn - an) / len, ue = (be - ae) / len;
                double n = an + (bn - an) * t - ue * offset;
                double e = ae + (be - ae) * t + un * offset;
                double z = line[i].length > 2 && line[i + 1].length > 2 ? line[i][2] + (line[i + 1][2] - line[i][2]) * t : Double.NaN;
                double az = Math.toDegrees(Math.atan2(ue, un));
                if (az < 0) az += 360;
                return new double[]{n, e, z, az};
            }
            run += len;
        }
        return null;
    }

    /**
     * Design height at an offset: centre line height minus the cross fall (percent, positive = falls
     * away from the centre on both sides).
     */
    public static double designZ(double centreZ, double offset, double crossFallPct) {
        if (Double.isNaN(centreZ)) return Double.NaN;
        return centreZ - Math.abs(offset) * crossFallPct / 100.0;
    }

    /** 1025.5 → "1+025.500". */
    public static String sta(double chain) {
        String sign = chain < 0 ? "-" : "";
        double a = Math.abs(chain);
        long km = (long) Math.floor(a / 1000 + 1e-9);
        double m = a - km * 1000;
        if (m >= 999.9995) { km++; m = 0; }
        return String.format(Locale.US, "%s%d+%07.3f", sign, km, m);
    }
}
