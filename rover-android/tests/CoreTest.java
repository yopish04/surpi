import id.survey.rover.core.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

public class CoreTest {
    static int fails = 0;
    static void ok(boolean c, String what) { System.out.println((c ? "PASS " : "FAIL ") + what); if (!c) fails++; }

    static String withSum(String body) {
        int s = 0; for (char c : body.toCharArray()) s ^= c;
        return String.format("$%s*%02X", body, s);
    }

    public static void main(String[] a) throws Exception {
        // ---- geodesy: same numbers as the verified Rust code ----
        Geo.Proj utm = Geo.Proj.utm(48, true);
        double[] g = Geo.toGrid(utm, -6.2, 106.5);
        System.out.printf("UTM48S -6.2,106.5 -> N %.4f E %.4f%n", g[0], g[1]);
        double[] back = Geo.toGeo(utm, g[0], g[1]);
        ok(Math.abs(back[0] + 6.2) < 1e-9 && Math.abs(back[1] - 106.5) < 1e-9, "UTM round trip");
        Geo.Proj tm3 = Geo.Proj.tm3("48.2");
        ok(tm3.cm == 106.5 && tm3.k0 == 0.9999 && tm3.fe == 200000 && tm3.fn == 1500000, "TM-3 48.2 parameters");
        ok(Geo.Proj.tm3("46.2").cm == 94.5 && Geo.Proj.tm3("54.1").cm == 139.5, "TM-3 zone table ends");
        ok(Geo.Proj.tm3ZoneFor(106.8).equals("48.2") && Geo.Proj.tm3ZoneFor(104.0).equals("48.1"), "TM-3 zone for longitude");
        double[] t = Geo.toGrid(tm3, -6.175392, 106.827153);
        System.out.printf("TM3 48.2 Monas -> N %.4f E %.4f%n", t[0], t[1]);
        double[] so = Geo.stationOffset(new double[][]{{0, 0, 10}, {100, 0, 20}, {100, 100, 30}}, 50, 2);
        ok(Math.abs(so[0] - 50) < 1e-9 && Math.abs(so[1] - 2) < 1e-9 && Math.abs(so[3] - 15) < 1e-9, "station/offset on line (right +, z interpolated)");
        double[] so2 = Geo.stationOffset(new double[][]{{0, 0}, {100, 0}, {100, 100}}, 103, 50);
        ok(Math.abs(so2[0] - 150) < 1e-9 && Math.abs(so2[1] + 3) < 1e-9, "station on 2nd segment (left = -)");
        double[] inv = Geo.inverse(0, 0, -10, 10);
        ok(Math.abs(inv[0] - 135) < 1e-9, "azimuth SE = 135");

        // ---- NMEA ----
        Nmea nm = new Nmea();
        String gga = withSum("GNGGA,031502.00,0610.52352,S,10649.62918,E,4,24,0.6,6.123,M,25.500,M,1.0,0042");
        String gst = withSum("GNGST,031502.00,1.2,0.006,0.004,45.0,0.008,0.006,0.015");
        String gsa = withSum("GNGSA,A,3,01,02,03,04,05,06,07,08,,,,,1.3,0.6,1.1,1");
        String gsv1 = withSum("GPGSV,3,1,11,01,40,083,46,02,17,308,41,03,07,344,39,04,22,228,45");
        String gsv2 = withSum("GBGSV,2,1,8,01,40,083,46,02,17,308,41,03,07,344,39,04,22,228,45");
        ByteArrayOutputStream bs = new ByteArrayOutputStream();
        bs.write(new byte[]{(byte) 0xD3, 0x00, 0x13, 0x3E, (byte) 0xD7}); // RTCM bytes before
        bs.write((gst + "\r\n" + gsa + "\r\n" + gsv1 + "\r\n").getBytes(StandardCharsets.US_ASCII));
        bs.write(new byte[]{0x24, (byte) 0xff, 0x0a});                     // broken sentence
        bs.write((gsv2 + "\r\n" + gga + "\r\n").getBytes(StandardCharsets.US_ASCII));
        byte[] all = bs.toByteArray();
        nm.feed(all, 0, 7); nm.feed(all, 7, all.length - 7);               // split across reads
        Nmea.Fix f = nm.snapshot();
        ok(f.quality == Nmea.Q_FIXED && f.satsUsed == 24, "GGA fix/sats");
        ok(Math.abs(f.lat - (-(6 + 10.52352 / 60))) < 1e-12 && Math.abs(f.lon - (106 + 49.62918 / 60)) < 1e-12, "GGA lat/lon");
        ok(Math.abs(f.ellH() - 31.623) < 1e-9, "ellipsoid h = alt + sep");
        ok(Math.abs(f.hrms - Math.hypot(0.008, 0.006)) < 1e-12 && Math.abs(f.vrms - 0.015) < 1e-12, "GST HRMS/VRMS");
        ok(Math.abs(f.pdop - 1.3) < 1e-12 && Math.abs(f.vdop - 1.1) < 1e-12, "GSA PDOP (NMEA 4.1)");
        ok(f.satsInView == 19, "GSV in view across systems (" + f.satsInView + ")");
        ok(Math.abs(f.age - 1.0) < 1e-12 && f.baseId.equals("0042"), "correction age / base id");
        ok(!nm.handle(gga.substring(0, gga.length() - 2) + "00"), "bad checksum rejected");
        String mk = Nmea.makeGga(-6.175392, 106.827153, 30.5, 4, 20);
        Nmea nm2 = new Nmea(); nm2.handle(mk.trim());
        Nmea.Fix f2 = nm2.snapshot();
        ok(Math.abs(f2.lat + 6.175392) < 1e-7 && Math.abs(f2.lon - 106.827153) < 1e-7, "generated GGA parses back");

        // ---- averaging ----
        Averager.Limits lim = new Averager.Limits();
        lim.epochs = 5;
        Averager av = new Averager(lim);
        Random r = new Random(1);
        long now = System.currentTimeMillis();
        for (int i = 0; i < 5; i++) {
            Nmea.Fix e = f.copy();
            e.lat += r.nextGaussian() * 0.01 / 110574.0;
            e.lon += r.nextGaussian() * 0.01 / 110000.0;
            e.ggaAtMs = now;
            av.add(e, now);
        }
        Averager.Result res = av.result();
        System.out.printf("avg sdN %.4f sdE %.4f epochs %d%n", res.sdN, res.sdE, res.epochs);
        ok(av.done() && res.sdN > 0.002 && res.sdN < 0.03 && res.sdE > 0.002 && res.sdE < 0.03, "spread of 1 cm noise is centimetre level");
        Nmea.Fix flt = f.copy(); flt.quality = Nmea.Q_FLOAT; flt.ggaAtMs = now;
        ok(!av.add(flt, now) && av.count() == 0 && av.lastReason().contains("Float"), "float epoch restarts the count");
        Nmea.Fix stale = f.copy(); stale.ggaAtMs = now - 10000;
        ok(Averager.check(stale, lim, now) != null, "stale GGA refused");
        Nmea.Fix hi = f.copy(); hi.hrms = 0.2; hi.ggaAtMs = now;
        ok(Averager.check(hi, lim, now).startsWith("HRMS"), "HRMS limit enforced");

        // ---- NTRIP against local fake casters ----
        ok(fakeCaster(false), "NTRIP Rev1 (ICY 200 OK) receives RTCM and sends GGA");
        ok(fakeCaster(true), "NTRIP Rev2 (HTTP 200 chunked) receives RTCM");
        List<NtripClient.Mount> st = sourceTableTest();
        ok(st.size() == 2 && st.get(0).name.equals("CJKT") && st.get(1).format.startsWith("RTCM 3"), "sourcetable parsed");

        // ---- horizontal local calibration (Helmert 4 parameters) ----
        {
            double hs = 1.000085, ht = Math.toRadians(0.35), hN0 = 5000, hE0 = 3000, hn0 = 9301000, he0 = 701000;
            double[] gn = {9301000, 9301250, 9300800, 9301100}, ge = {701000, 701300, 701150, 700700};
            double[] ln = new double[4], le = new double[4];
            for (int i = 0; i < 4; i++) {
                double dn = gn[i] - hn0, de = ge[i] - he0;
                ln[i] = hN0 + hs * (Math.cos(ht) * dn - Math.sin(ht) * de);
                le[i] = hE0 + hs * (Math.sin(ht) * dn + Math.cos(ht) * de);
            }
            Helmert2D h = Helmert2D.fit(gn, ge, ln, le, false);
            ok(Math.abs(h.scalePpm() - 85) < 1e-3 && Math.abs(h.rotationDeg() - 0.35) < 1e-7 && h.rms < 1e-6, "Helmert 4 param, 4 titik");
            double[] hq = h.apply(9301500, 701500);
            double hdn = 500, hde = 500;
            ok(Math.abs(hq[0] - (hN0 + hs * (Math.cos(ht) * hdn - Math.sin(ht) * hde))) < 1e-6
                    && Math.abs(hq[1] - (hE0 + hs * (Math.sin(ht) * hdn + Math.cos(ht) * hde))) < 1e-6, "Helmert terapkan ke titik baru");
            Helmert2D one = Helmert2D.fit(new double[]{100}, new double[]{200}, new double[]{110.5}, new double[]{190.25}, false);
            double[] hr = one.apply(150, 260);
            ok(Math.abs(hr[0] - 160.5) < 1e-9 && Math.abs(hr[1] - 250.25) < 1e-9, "Helmert 1 titik = geser saja");
            Helmert2D fx = Helmert2D.fit(gn, ge, ln, le, true);
            ok(Math.abs(fx.scale() - 1) < 1e-12 && Math.abs(fx.rotationDeg() - 0.35) < 1e-6, "Helmert skala tetap 1");
            double[][] sq = {{0, 0}, {0, 10}, {20, 10}, {20, 0}};
            ok(Math.abs(Helmert2D.area(sq) - 200) < 1e-9 && Math.abs(Helmert2D.length(sq, true) - 60) < 1e-9
                    && Math.abs(Helmert2D.length(sq, false) - 40) < 1e-9, "luas & panjang poligon");
        }
        System.out.println(fails == 0 ? "ALL PASS" : fails + " FAILED");
        System.exit(fails == 0 ? 0 : 1);
    }

    static boolean fakeCaster(boolean rev2) throws Exception {
        ServerSocket ss = new ServerSocket(0);
        byte[] rtcm = new byte[300];
        for (int i = 0; i < rtcm.length; i++) rtcm[i] = (byte) i;
        final String[] gotReq = {""};
        Thread srv = new Thread(() -> {
            try (Socket c = ss.accept()) {
                c.setSoTimeout(5000);
                BufferedReader br = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.ISO_8859_1));
                StringBuilder req = new StringBuilder(); String l;
                while ((l = br.readLine()) != null && !l.isEmpty()) req.append(l).append('\n');
                String ggaLine = br.readLine();
                gotReq[0] = req + "GGA:" + ggaLine;
                OutputStream o = c.getOutputStream();
                if (rev2) {
                    o.write("HTTP/1.1 200 OK\r\nNtrip-Version: Ntrip/2.0\r\nTransfer-Encoding: chunked\r\n\r\n".getBytes());
                    o.write(("64\r\n").getBytes()); o.write(rtcm, 0, 100); o.write("\r\n".getBytes());
                    o.write(("C8\r\n").getBytes()); o.write(rtcm, 100, 200); o.write("\r\n".getBytes());
                } else {
                    o.write("ICY 200 OK\r\n".getBytes()); o.write(rtcm);
                }
                o.flush(); Thread.sleep(500);
            } catch (Exception e) { e.printStackTrace(); }
        });
        srv.start();
        ByteArrayOutputStream got = new ByteArrayOutputStream();
        NtripClient nc = new NtripClient((d, n) -> { synchronized (got) { got.write(d, 0, n); } },
                () -> "$GPGGA,TEST*00", null);
        nc.host = "127.0.0.1"; nc.port = ss.getLocalPort(); nc.mount = "CJKT"; nc.user = "u"; nc.pass = "p";
        nc.start();
        for (int i = 0; i < 40 && got.size() < 300; i++) Thread.sleep(50);
        nc.stop(); srv.join(2000); ss.close();
        boolean authOk = gotReq[0].contains("GET /CJKT") && gotReq[0].contains("Authorization: Basic " + Base64.getEncoder().encodeToString("u:p".getBytes()));
        boolean ggaOk = gotReq[0].contains("GGA:$GPGGA,TEST*00");
        boolean dataOk = Arrays.equals(got.toByteArray(), rtcm);
        if (!(authOk && ggaOk && dataOk)) System.out.println("  req=" + gotReq[0].replace("\n", " | ") + " got=" + got.size());
        return authOk && ggaOk && dataOk;
    }

    static List<NtripClient.Mount> sourceTableTest() throws Exception {
        ServerSocket ss = new ServerSocket(0);
        Thread srv = new Thread(() -> {
            try (Socket c = ss.accept()) {
                BufferedReader br = new BufferedReader(new InputStreamReader(c.getInputStream()));
                String l; while ((l = br.readLine()) != null && !l.isEmpty()) {}
                OutputStream o = c.getOutputStream();
                o.write(("SOURCETABLE 200 OK\r\nContent-Type: text/plain\r\n\r\n"
                        + "STR;CJKT;Jakarta;RTCM 3.2;1004(1),1012(1);2;GPS+GLO;InaCORS;IDN;-6.20;106.85;1;0;sNTRIP;none;B;N;9600;\r\n"
                        + "STR;VRS32;Network;RTCM 3;1074,1084;2;GPS;BPN;IDN;-6.0;106.0;1;1;x;none;B;N;0;\r\n"
                        + "ENDSOURCETABLE\r\n").getBytes());
                o.flush();
            } catch (Exception e) { e.printStackTrace(); }
        });
        srv.start();
        List<NtripClient.Mount> m = NtripClient.sourceTable("127.0.0.1", ss.getLocalPort(), "", "");
        srv.join(2000); ss.close();
        return m;
    }
}
