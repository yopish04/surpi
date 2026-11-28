import id.survey.rover.core.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.nio.file.*;

public class CoreTest {
    static int fails = 0;
    static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(String.format("%02x", x & 0xff)); return s.toString(); }
    static byte[] unhex(String h) { byte[] b = new byte[h.length() / 2]; for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(h.substring(2 * i, 2 * i + 2), 16); return b; }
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
        // ---- DXF read / write ----
        {
            String dxf = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nPOHON\n10\n0\n20\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1\n0\nENDBLK\n0\nENDSEC\n"
                    + "0\nSECTION\n2\nENTITIES\n"
                    + "0\nLINE\n8\nJALAN\n10\n700000\n20\n9300000\n11\n700100\n21\n9300000\n"
                    + "0\nLWPOLYLINE\n8\nBANGUNAN\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n5\n10\n0\n20\n5\n"
                    + "0\nLWPOLYLINE\n8\nLENGKUNG\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n10\n20\n0\n"
                    + "0\nTEXT\n8\nTEKS\n10\n5\n20\n2\n40\n1.5\n1\nGedung A\n"
                    + "0\nINSERT\n8\nPOHON\n2\nPOHON\n10\n100\n20\n200\n41\n2\n42\n2\n"
                    + "0\nPOLYLINE\n8\nPAGAR\n66\n1\n70\n0\n0\nVERTEX\n8\nPAGAR\n10\n1\n20\n2\n0\nVERTEX\n8\nPAGAR\n10\n3\n20\n4\n0\nSEQEND\n"
                    + "0\nHATCH\n8\nX\n0\nENDSEC\n0\nEOF\n";
            Dxf.Drawing d = Dxf.read(dxf.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            ok(d.shapes.size() == 6 && d.skipped == 1, "DXF: 6 objek terbaca, hatch dilewati (" + d.shapes.size() + ", " + d.skipped + ")");
            Dxf.Shape line = d.shapes.get(0);
            ok(line.ne[0] == 9300000 && line.ne[1] == 700000 && line.ne[3] == 700100, "DXF: X = Timur, Y = Utara");
            ok(d.shapes.get(1).closed && d.shapes.get(1).vertices() == 4, "DXF: LWPOLYLINE tertutup");
            Dxf.Shape arcS = d.shapes.get(2);
            // bulge 1 from (0,0) to (10,0) = half circle, counter-clockwise: passes below the chord (y = -5 at the middle)
            double minY = 0; for (int k = 0; k < arcS.ne.length; k += 2) minY = Math.min(minY, arcS.ne[k]);
            ok(Math.abs(minY + 5) < 0.05, "DXF: busur dari bulge (" + minY + ")");
            ok("Gedung A".equals(d.shapes.get(3).text), "DXF: teks");
            Dxf.Shape tree = d.shapes.get(4);
            ok(Math.abs(tree.maxE - 102) < 1e-6 && Math.abs(tree.minN - 198) < 1e-6 && "POHON".equals(tree.layer), "DXF: blok INSERT diskala & dipindah");
            ok(d.shapes.get(5).vertices() == 2 && "PAGAR".equals(d.shapes.get(5).layer), "DXF: POLYLINE/VERTEX");
            Dxf.Writer w = new Dxf.Writer(0.5);
            w.point("patok", "P1", 9300000, 700000, 12.5);
            List<double[]> pl = new java.util.ArrayList<>();
            pl.add(new double[]{9300000, 700000, 12}); pl.add(new double[]{9300010, 700000, 12.5}); pl.add(new double[]{9300010, 700010, 13});
            w.polyline("bangunan", pl, true);
            Dxf.Drawing dback = Dxf.read(w.finish().getBytes(java.nio.charset.StandardCharsets.UTF_8));
            ok(dback.shapes.size() == 3 && dback.shapes.get(2).closed && dback.shapes.get(2).vertices() == 3 && "P1".equals(dback.shapes.get(1).text),
                    "DXF: tulis lalu baca ulang");
        }
        // ---- road stakeout ----
        {
            double[][] cl = {{0, 0, 10}, {100, 0, 11}, {100, 50, 12}};
            ok(Math.abs(Road.length(cl) - 150) < 1e-9, "jalan: panjang as");
            double[] ra = Road.at(cl, 25, 3.5);   // heading north, right = east
            ok(Math.abs(ra[0] - 25) < 1e-9 && Math.abs(ra[1] - 3.5) < 1e-9 && Math.abs(ra[2] - 10.25) < 1e-9 && Math.abs(ra[3]) < 1e-9, "jalan: STA 0+025 kanan 3.5");
            double[] b = Road.at(cl, 120, -2);   // heading east, left = north
            ok(Math.abs(b[0] - 102) < 1e-9 && Math.abs(b[1] - 20) < 1e-9 && Math.abs(b[3] - 90) < 1e-9, "jalan: segmen kedua, kiri");
            ok(Road.at(cl, 151, 0) == null && Road.at(cl, 150, 0) != null, "jalan: di luar as = null");
            double[] rso = Geo.stationOffset(cl, ra[0], ra[1]);
            ok(Math.abs(rso[0] - 25) < 1e-9 && Math.abs(rso[1] - 3.5) < 1e-9, "jalan: cocok dengan stationOffset");
            ok("1+025.500".equals(Road.sta(1025.5)) && "0+000.000".equals(Road.sta(0)) && "0+999.999".equals(Road.sta(999.999)), "jalan: format STA");
            ok(Math.abs(Road.designZ(10, -3.5, 2) - 9.93) < 1e-9, "jalan: kemiringan melintang 2%");
        }
        // ---- COGO ----
        {
            double[] iv = Cogo.inverse(new double[]{0, 0, 10}, new double[]{100, 100, 20});
            ok(Math.abs(iv[0] - 45) < 1e-9 && Math.abs(iv[1] - 141.42135623) < 1e-6 && Math.abs(iv[2] - 10) < 1e-9 && Math.abs(iv[4] - 7.0710678) < 1e-6, "cogo: inverse");
            ok(Math.abs(Cogo.includedAngle(new double[]{0, 0}, new double[]{10, 0}, new double[]{0, 10}) - 90) < 1e-9
                    && Math.abs(Cogo.includedAngle(new double[]{0, 0}, new double[]{0, 10}, new double[]{10, 0}) - 270) < 1e-9, "cogo: sudut searah jarum jam");
            double[] cso = Cogo.stationOffset(new double[]{0, 0, 0}, new double[]{10, 0, 1}, new double[]{5, 3});
            ok(Math.abs(cso[0] - 5) < 1e-9 && Math.abs(cso[1] - 3) < 1e-9 && Math.abs(cso[4] - 0.5) < 1e-9, "cogo: titik ke garis (STA, offset, kaki)");
            double[] op = Cogo.offsetPoint(new double[]{0, 0, 0}, new double[]{10, 0, 1}, 15, -2);
            ok(Math.abs(op[0] - 15) < 1e-9 && Math.abs(op[1] + 2) < 1e-9 && Math.abs(op[2] - 1.5) < 1e-9, "cogo: titik offset (di luar B, kiri)");
            double[] ex = Cogo.extend(new double[]{0, 0, 0}, new double[]{10, 0, 10}, Math.sqrt(2) * 10, true);
            double[] ex2 = Cogo.extend(new double[]{0, 0, 0}, new double[]{10, 0, 10}, 5, false);
            ok(Math.abs(ex[0] - 20) < 1e-9 && Math.abs(ex[2] - 20) < 1e-9 && Math.abs(ex2[0] - 15) < 1e-9 && ex2[2] == 10, "cogo: perpanjangan garis");
            List<double[]> dv = Cogo.divide(new double[]{0, 0, 0}, new double[]{10, 0, 4}, 4);
            ok(dv.size() == 3 && Math.abs(dv.get(0)[0] - 2.5) < 1e-9 && Math.abs(dv.get(2)[2] - 3) < 1e-9, "cogo: bagi sama");
            double[] it = Cogo.intersect(new double[]{0, 0}, new double[]{10, 10}, new double[]{0, 10}, new double[]{10, 0});
            ok(Math.abs(it[0] - 5) < 1e-9 && Math.abs(it[1] - 5) < 1e-9 && Math.abs(it[3] - 90) < 1e-9, "cogo: perpotongan dua garis");
            double[] fi = Cogo.forwardIntersection(new double[]{0, 0, 1}, new double[]{0, 100, 3}, 45, 45, true);
            ok(Math.abs(fi[0] - 50) < 1e-9 && Math.abs(fi[1] - 50) < 1e-9 && Math.abs(fi[2] - 2) < 1e-9, "cogo: perpotongan ke muka (sudut)");
            double[] di = Cogo.distanceIntersection(new double[]{0, 0}, new double[]{0, 100}, Math.sqrt(5000), Math.sqrt(5000), true);
            ok(Math.abs(di[0] - 50) < 1e-9 && Math.abs(di[1] - 50) < 1e-9, "cogo: perpotongan jarak");
            double[] ad = Cogo.angleDistance(new double[]{0, 0}, new double[]{10, 0}, 90, 10);
            ok(Math.abs(ad[0]) < 1e-9 && Math.abs(ad[1] - 10) < 1e-9, "cogo: sudut + jarak dari garis acuan");
            double[] bi = Cogo.bisector(new double[]{10, 0}, new double[]{0, 0}, new double[]{0, 10});
            ok(Math.abs(bi[0] - 5) < 1e-9 && Math.abs(bi[1] - 5) < 1e-9 && Math.abs(bi[3] - 45) < 1e-9 && Math.abs(bi[4] - 45) < 1e-9, "cogo: garis bagi sudut");
            List<double[]> rect = new ArrayList<>(Arrays.asList(new double[]{0, 0}, new double[]{0, 10}, new double[]{20, 10}, new double[]{20, 0}));
            List<double[]> cut = Cogo.divideArea(rect, 50, true, 0);
            ok(cut.size() == 3 && Math.abs(cut.get(0)[0] - 5) < 1e-6 && Math.abs(cut.get(1)[0] - 5) < 1e-6 && Math.abs(cut.get(2)[0] - 50) < 1e-6, "cogo: bagi luas sejajar sisi");
            List<double[]> rev = new ArrayList<>(rect); Collections.reverse(rev);   // same sides, other direction: side 2 = (0,10)->(0,0)
            List<double[]> cut2 = Cogo.divideArea(rev, 50, true, 2);
            ok(Math.abs(cut2.get(0)[0] - 5) < 1e-6 && Math.abs(cut2.get(cut2.size() - 1)[0] - 50) < 1e-6, "cogo: bagi luas, urutan titik terbalik");
            List<double[]> sq = new ArrayList<>(Arrays.asList(new double[]{0, 0}, new double[]{0, 10}, new double[]{10, 10}, new double[]{10, 0}));
            List<double[]> cut3 = Cogo.divideArea(sq, 25, false, 0);
            ok(cut3.size() == 3 && Math.abs(cut3.get(1)[0] - 5) < 1e-6 && Math.abs(cut3.get(1)[1] - 10) < 1e-6, "cogo: bagi luas berputar di titik");
            List<double[]> grid = new ArrayList<>();
            for (int gi = 0; gi <= 2; gi++) for (int gj = 0; gj <= 2; gj++) grid.add(new double[]{gi * 5, gj * 5, gi * 5 * 0.1});
            double[] v0 = Cogo.volume(grid, 0, 0), v1 = Cogo.volume(grid, 0.5, 0);
            ok(Math.abs(v0[0] - 50) < 1e-9 && Math.abs(v0[1]) < 1e-9 && Math.abs(v0[2] - 100) < 1e-9, "cogo: volume TIN (galian saja)");
            ok(Math.abs(v1[0] - 12.5) < 1e-9 && Math.abs(v1[1] - 12.5) < 1e-9, "cogo: volume galian & timbunan");
            double[] vin = Cogo.vincenty(-(37 + 57 / 60.0 + 3.72030 / 3600), 144 + 25 / 60.0 + 29.52440 / 3600, -(37 + 39 / 60.0 + 10.15610 / 3600), 143 + 55 / 60.0 + 35.38390 / 3600);
            ok(Math.abs(vin[0] - 54972.271) < 0.002 && Math.abs(vin[1] - (306 + 52 / 60.0 + 5.37 / 3600)) < 1e-5 && Math.abs(vin[2] - (307 + 10 / 60.0 + 25.07 / 3600)) < 1e-5, "cogo: Vincenty (contoh Flinders Peak)");
            double[] xyz = Cogo.toXyz(-6.2, 106.8, 40), xback = Cogo.fromXyz(xyz[0], xyz[1], xyz[2]);
            ok(Math.abs(xback[0] + 6.2) < 1e-10 && Math.abs(xback[1] - 106.8) < 1e-10 && Math.abs(xback[2] - 40) < 1e-4, "cogo: BLH <-> XYZ");
            double[] cv = Cogo.curve(90, 100, 0);
            ok(Math.abs(cv[3] - 100) < 1e-9 && Math.abs(cv[4] - 41.42135624) < 1e-6 && Math.abs(cv[5] - 157.0796327) < 1e-6, "cogo: tikungan lingkaran penuh");
            double[] sc = Cogo.curve(40, 200, 50);
            ok(Math.abs(sc[0] - 7.16197) < 1e-4 && Math.abs(sc[1] - 0.52054) < 1e-4 && Math.abs(sc[2] - 24.98698) < 1e-4 && Math.abs(sc[6] - (sc[5] + 100)) < 1e-9, "cogo: spiral-lingkaran-spiral");
            ok(Math.abs(Cogo.eval("2+3*4^2/(1+1)") - 26) < 1e-12 && Math.abs(Cogo.eval("sin(30)*2") - 1) < 1e-12 && Math.abs(Cogo.eval("-sqrt(16)+2e1") - 16) < 1e-12, "cogo: kalkulator");
            ok(Math.abs(Cogo.parseAngle("123 30 36") - 123.51) < 1e-12 && Math.abs(Cogo.parseAngle("45°30'0\"") - 45.5) < 1e-12, "cogo: baca sudut DMS");
            double k = Cogo.gridScale(Geo.Proj.utm(48, true), -6.2, 105.0 + 1.0);   // 1° east of the UTM 48 central meridian (105°)
            ok(Math.abs(k - 0.9996 * (1 + Math.pow(Math.toRadians(1) * Math.cos(Math.toRadians(6.2)), 2) / 2)) < 2e-6, "cogo: faktor skala grid (" + k + ")");
        }
        // ---- receivers: UBX, RTCM 3, Unicore, NTRIP server ----
        {
            byte[] monver = Ubx.frame(0x0A, 0x04, new byte[0]);
            ok(hex(monver).equals("b5620a0400000e34"), "UBX: frame + checksum (MON-VER)");
            List<byte[]> vs = Ubx.valset(Ubx.LAYER_RAM | Ubx.LAYER_BBR, Ubx.rover(2, 5));
            byte[] v0 = vs.get(0);
            ok(vs.size() == 1 && (v0[2] & 0xff) == 0x06 && (v0[3] & 0xff) == 0x8A && v0[7] == 3, "UBX: CFG-VALSET rover");
            long[] hp = Ubx.hp(-6.123456789 * 1e7);
            ok(hp[0] == -61234567 && hp[1] == -89, "UBX: lintang presisi tinggi (" + hp[0] + ", " + hp[1] + ")");
            byte[] r1005 = unhex("d300133ed7d30202980edeef34b4bd62ac0941986f33360b98");
            ok(Rtcm3.crc24q(r1005, 0, r1005.length - 3) == 0x360b98 && Rtcm3.type(r1005) == 1005, "RTCM3: CRC-24Q dan tipe 1005");
            final List<Integer> types = new ArrayList<>();
            final List<String> ubx = new ArrayList<>();
            Rtcm3 split = new Rtcm3(new Rtcm3.Listener() {
                public void onRtcm(int t, byte[] f, int len) { types.add(t); }
                public void onUbx(int c, int i, byte[] p) { ubx.add(c + "/" + i + "/" + (p.length > 1 ? (p[0] & 0xff) + "-" + (p[1] & 0xff) : "")); }
            });
            ByteArrayOutputStream mix = new ByteArrayOutputStream();
            mix.write("$GPGGA,123519,4807.038,N,01131.000,E,4,08,0.9,545.4,M,46.9,M,1.0,0001*7C\r\n".getBytes());
            mix.write(r1005);
            mix.write(Ubx.frame(0x05, 0x01, new byte[]{0x06, (byte) 0x8A}));
            mix.write(new byte[]{(byte) 0xD3, 0x00, 0x02, 0x01, 0x02, 0x00, 0x00, 0x00});   // broken CRC
            mix.write(r1005);
            byte[] mb = mix.toByteArray();
            for (int i = 0; i < mb.length; i += 7) split.feed(Arrays.copyOfRange(mb, i, Math.min(mb.length, i + 7)), Math.min(7, mb.length - i));
            ok(types.size() == 2 && types.get(0) == 1005 && ubx.size() == 1 && ubx.get(0).equals("5/1/6-138") && split.bad() == 1, "RTCM3/UBX: pisah aliran campuran " + types + ubx);
            List<String> uc = Unicore.rover(5, true);
            ok(uc.contains("MODE ROVER") && uc.contains("GPGGA 0.2") && uc.get(uc.size() - 1).equals("SAVECONFIG"), "Unicore: perintah rover 5 Hz");
            ok(Unicore.baseFixed(-6.2, 106.8, 40.1234, false).get(1).equals("MODE BASE -6.2000000000 106.8000000000 40.1234"), "Unicore: base koordinat tetap");
            // NTRIP server against a local caster
            ServerSocket cs = new ServerSocket(0);
            final String[] got = new String[2];
            Thread caster = new Thread(() -> {
                try (Socket c = cs.accept()) {
                    BufferedReader br = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.ISO_8859_1));
                    got[0] = br.readLine();
                    String l; while ((l = br.readLine()) != null && !l.isEmpty()) {}
                    c.getOutputStream().write("ICY 200 OK\r\n".getBytes()); c.getOutputStream().flush();
                    char[] in = new char[r1005.length]; int k = 0;
                    while (k < in.length) { int rd = br.read(in, k, in.length - k); if (rd < 0) break; k += rd; }
                    byte[] bb = new byte[k]; for (int i = 0; i < k; i++) bb[i] = (byte) in[i];
                    got[1] = hex(bb);
                } catch (Exception e) { e.printStackTrace(); }
            });
            caster.start();
            NtripServer ns = new NtripServer();
            ns.host = "127.0.0.1"; ns.port = cs.getLocalPort(); ns.mount = "BASE1"; ns.pass = "rahasia";
            ns.start();
            for (int w = 0; w < 100 && !ns.isConnected(); w++) Thread.sleep(20);
            ns.offer(r1005, r1005.length);
            caster.join(3000); ns.stop(); cs.close();
            ok("SOURCE rahasia /BASE1".equals(got[0]) && hex(r1005).equals(got[1]), "NTRIP server: SOURCE dan kirim RTCM ke caster");
            if (System.getenv("UBX_DUMP") != null) {
                StringBuilder sb = new StringBuilder();
                for (Map.Entry<String, Long> en : Ubx.KEYS.entrySet()) sb.append("KEY ").append(en.getKey()).append(' ').append(String.format("0x%08x", en.getValue())).append('\n');
                String[] names = {"rover", "survey-in", "fixed", "static"};
                Map<String, Long>[] sets = new Map[]{Ubx.rover(0, 5), Ubx.baseSurveyIn(2, 120, 2.0), Ubx.baseFixed(0, -6.123456789, 106.987654321, 41.2345, 0.02), Ubx.staticRaw(0, true, 1)};
                for (int i = 0; i < sets.length; i++) {
                    for (Map.Entry<String, Long> en : sets[i].entrySet()) sb.append("SET ").append(names[i]).append(' ').append(en.getKey()).append(' ').append(en.getValue()).append('\n');
                    for (byte[] fr : Ubx.valset(Ubx.LAYER_RAM, sets[i])) sb.append("FRAME ").append(names[i]).append(' ').append(hex(fr)).append('\n');
                }
                Files.write(Paths.get(System.getenv("UBX_DUMP")), sb.toString().getBytes(StandardCharsets.UTF_8));
            }
        }
        // ---- receiver data check (any brand) ----
        {
            Nmea rcNm = new Nmea();
            rcNm.handle("$GNGGA,123519,0612.009,S,10649.000,E,5,18,0.9,12.4,M,27.5,M,,*79");
            rcNm.handle("$GNGSA,A,3,02,05,07,09,13,15,18,20,21,26,29,30,1.4,0.7,1.2*26");
            Map<String, long[]> rcSt = rcNm.stats();
            long rcNow = System.currentTimeMillis();
            List<String[]> rcR = RxCheck.check(rcSt, rcNow, rcNm.snapshot(), 0, 5000, null);
            String rcAll = ""; for (String[] x : rcR) rcAll += x[0] + ":" + x[1] + "\n";
            ok(rcAll.contains("OK:GGA") && rcAll.contains("PERINGATAN:GST tidak ada") && rcAll.contains("MASALAH:Koreksi NTRIP dari HP sudah dikirim"), "cek receiver: GGA ada, GST tidak, koreksi tidak dipakai");
            List<String[]> rcR2 = RxCheck.check(new HashMap<>(), rcNow, null, 3000, 0, null);
            ok(rcR2.size() == 1 && rcR2.get(0)[0].equals("MASALAH") && rcR2.get(0)[1].contains("biner format pabrik"), "cek receiver: data biner pabrik tanpa NMEA");
        }
        // ---- antenna height ----
        {
            double an1 = Antenna.arp(Antenna.SLANT_LINE, 1.523, 0.077, 0.038);
            double an2 = Antenna.arp(Antenna.VERTICAL_LINE, 1.521, 0.077, 0.038);
            ok(Math.abs(an1 - (Math.sqrt(1.523 * 1.523 - 0.077 * 0.077) - 0.038)) < 1e-12 && Math.abs(an1 - 1.483052) < 1e-6
                    && Math.abs(an2 - 1.483) < 1e-12 && Antenna.arp(Antenna.VERTICAL_ARP, 1.8, 0.077, 0.038) == 1.8, "antena: tegak / miring / garis ukur ke ARP");
            boolean threw = false;
            try { Antenna.arp(Antenna.SLANT_LINE, 1.5, 0, 0); } catch (IllegalArgumentException e) { threw = true; }
            ok(threw, "antena: ukur miring tanpa R ditolak");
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
