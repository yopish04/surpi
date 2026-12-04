package id.survey.rover.core;

/**
 * Height calibration on local benchmarks (SurPad's "Vertical Adjustment Parameter"):
 *   H_local = H_geoid + dh + northPpm·1e-6·(N − n0) + eastPpm·1e-6·(E − e0)
 * One or two benchmarks give a constant shift; three or more also fit the north/east slopes
 * (least squares). Residuals show how well the benchmarks agree.
 */
public final class VerticalFit {

    public double dh, northPpm, eastPpm, n0, e0;
    public int count;
    public double[] residuals = new double[0];
    public double rms;

    public double correction(double n, double e) {
        return dh + northPpm * 1e-6 * (n - n0) + eastPpm * 1e-6 * (e - e0);
    }

    /**
     * @param n,e     grid coordinates of the benchmarks
     * @param hMeas   height measured with GNSS (after the geoid), m
     * @param hKnown  published benchmark height, m
     */
    public static VerticalFit fit(double[] n, double[] e, double[] hMeas, double[] hKnown) {
        int k = n.length;
        if (k == 0) throw new IllegalArgumentException("Butuh minimal 1 titik BM");
        VerticalFit f = new VerticalFit();
        f.count = k;
        double sn = 0, se = 0, sd = 0;
        for (int i = 0; i < k; i++) { sn += n[i]; se += e[i]; sd += hKnown[i] - hMeas[i]; }
        f.n0 = sn / k; f.e0 = se / k;
        f.dh = sd / k;
        if (k >= 3) {
            // normal equations of d = a + b x + c y with x, y centred: a = mean(d), and a 2x2 system for b, c
            double sxx = 0, syy = 0, sxy = 0, sxd = 0, syd = 0;
            for (int i = 0; i < k; i++) {
                double x = n[i] - f.n0, y = e[i] - f.e0, d = hKnown[i] - hMeas[i] - f.dh;
                sxx += x * x; syy += y * y; sxy += x * y; sxd += x * d; syd += y * d;
            }
            double det = sxx * syy - sxy * sxy;
            // benchmarks almost on one line: the slope across the line is not determined
            if (Math.abs(det) > 1e-9 * Math.max(1, sxx * syy)) {
                f.northPpm = (sxd * syy - syd * sxy) / det * 1e6;
                f.eastPpm = (syd * sxx - sxd * sxy) / det * 1e6;
            }
        }
        f.residuals = new double[k];
        double ss = 0;
        for (int i = 0; i < k; i++) {
            f.residuals[i] = hKnown[i] - (hMeas[i] + f.correction(n[i], e[i]));
            ss += f.residuals[i] * f.residuals[i];
        }
        f.rms = Math.sqrt(ss / k);
        return f;
    }
}
