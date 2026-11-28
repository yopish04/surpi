package id.survey.rover;

import android.content.Context;
import android.content.pm.ApplicationInfo;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Calendar;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

import id.survey.rover.core.Geo;

/**
 * Receiver simulator for debug builds only (used by the emulator screenshots, where there is no
 * Bluetooth receiver). Feeds NMEA GGA/GST/GSA/GSV into the normal parser once per second and puts a
 * few design points in memory. Release builds ignore it.
 */
final class Demo {
    private static Thread thread;

    static boolean allowed(Context c) { return (c.getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0; }

    static synchronized void start(Context c, Engine eng) {
        if (!allowed(c) || thread != null) return;
        Geo.Proj p = eng.proj();
        final double lat0 = -6.200150, lon0 = 106.816650;
        double[] g0 = Geo.toGrid(p, lat0, lon0);
        List<JSONObject> pts = new ArrayList<>();
        double[][] off = {{0, 0}, {0, 20}, {0, 40}, {12, 0}, {12, 20}, {12, 40}};
        try {
            for (int i = 0; i < off.length; i++) {
                JSONObject o = new JSONObject();
                o.put("name", String.format(Locale.US, "PT-%02d", i + 1));
                o.put("code", i < 3 ? "as jalan" : "batas");
                o.put("n", g0[0] + off[i][0]); o.put("e", g0[1] + off[i][1]); o.put("z", 12.150 + 0.01 * i);
                pts.add(o);
            }
            JSONObject l = new JSONObject();
            l.put("name", "AS-JALAN");
            JSONArray vs = new JSONArray();
            vs.put(new JSONArray().put(g0[0] + 6).put(g0[1] - 5).put(12.10));
            vs.put(new JSONArray().put(g0[0] + 6).put(g0[1] + 45).put(12.35));
            l.put("vertices", vs);
            List<JSONObject> ls = new ArrayList<>();
            ls.add(l);
            eng.demoDesign(pts, ls);
        } catch (Exception ignored) {}
        if (eng.s.jobName.isEmpty()) eng.s.jobName = "DEMO Jalan Lingkungan";
        final double[] target = Geo.toGeo(p, g0[0] + 12, g0[1] + 20);   // walk towards PT-05
        thread = new Thread(() -> {
            double lat = lat0 - 0.00006, lon = lon0 + 0.00003;
            java.util.Random r = new java.util.Random(7);
            for (int k = 0; ; k++) {
                double dl = target[0] - lat, dn = target[1] - lon;
                double step = 0.0000040;                           // about 0.45 m per second
                double d = Math.hypot(dl, dn);
                if (k > 4 && d > step) { lat += dl / d * step; lon += dn / d * step; }
                double jl = r.nextGaussian() * 0.000000045, jn = r.nextGaussian() * 0.000000045;
                String t = utc();
                eng.nmea.handle(gga(t, lat + jl, lon + jn, 12.155 + 1.8 + r.nextGaussian() * 0.006));
                eng.nmea.handle(String.format(Locale.US, "$GPGST,%s,0.8,0.010,0.008,30.0,%.3f,%.3f,%.3f", t,
                        0.007 + r.nextDouble() * 0.002, 0.006 + r.nextDouble() * 0.002, 0.012 + r.nextDouble() * 0.004));
                eng.nmea.handle("$GNGSA,A,3,02,05,07,09,13,15,18,20,21,26,29,30,1.4,0.7,1.2");
                eng.nmea.handle("$GPGSV,3,1,12,02,40,045,45");
                eng.nmea.handle("$GLGSV,2,1,7,65,40,045,40");
                eng.nmea.handle("$GBGSV,3,1,11,01,40,045,42");
                eng.nmea.handle("$GAGSV,2,1,6,03,40,045,41");
                try { Thread.sleep(1000); } catch (InterruptedException e) { return; }
            }
        }, "demo-receiver");
        thread.setDaemon(true);
        thread.start();
    }

    private static String utc() {
        Calendar c = Calendar.getInstance(TimeZone.getTimeZone("UTC"));
        return String.format(Locale.US, "%02d%02d%02d.00", c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE), c.get(Calendar.SECOND));
    }

    private static String gga(String t, double lat, double lon, double alt) {
        double a = Math.abs(lat), o = Math.abs(lon);
        int da = (int) a, dO = (int) o;
        return String.format(Locale.US, "$GPGGA,%s,%02d%011.8f,%s,%03d%011.8f,%s,4,24,0.7,%.3f,M,27.512,M,1.0,0001",
                t, da, (a - da) * 60, lat < 0 ? "S" : "N", dO, (o - dO) * 60, lon < 0 ? "W" : "E", alt);
    }
}
