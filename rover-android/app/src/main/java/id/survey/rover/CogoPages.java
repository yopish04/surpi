package id.survey.rover;

import android.app.AlertDialog;
import android.graphics.Typeface;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

import id.survey.rover.core.Cogo;
import id.survey.rover.core.Geo;
import id.survey.rover.core.Nmea;

/**
 * The calculation tools (COGO) of the Alat tab. Each tool: point inputs (typed, picked from the points of
 * this phone and the design, or the current GNSS position), a Hitung button, the result, and Simpan for
 * computed points (kind "hitung", sent to the server like measured points).
 */
final class CogoPages {

    static final String[] NAMES = {
            "Kalkulator", "Azimut & Jarak", "Sudut Dua Garis", "Garis Bagi Sudut", "Titik ke Garis", "Titik Offset",
            "Perpanjangan Garis", "Bagi Sama", "Perpotongan Garis", "Sudut & Jarak", "Perpotongan ke Muka", "Perpotongan Jarak",
            "Luas & Keliling", "Bagi Luas", "Volume Galian/Timbunan", "Konversi Koordinat", "Jarak Geodesi", "Faktor Skala",
            "Tikungan Jalan", "Cek Geoid"};
    static final Icons.G[] GLYPHS = {
            Icons.G.CALC, Icons.G.INVERSE, Icons.G.ANGLE, Icons.G.BISECT, Icons.G.PERP, Icons.G.OFFSETPT,
            Icons.G.EXTEND, Icons.G.DIVIDE, Icons.G.CROSS, Icons.G.POLAR, Icons.G.FWD, Icons.G.DISTX,
            Icons.G.POLYGON, Icons.G.AREACUT, Icons.G.VOLUME, Icons.G.CONVERT, Icons.G.GLOBE, Icons.G.SCALE,
            Icons.G.CURVE, Icons.G.GEOID};

    private final MainActivity a;
    private final Engine eng;

    CogoPages(MainActivity a) { this.a = a; this.eng = a.eng; }

    // references for the screenshot demo (debug builds)
    private final List<Pt> pts = new ArrayList<>();
    private EditText dList, dNum, dNum2, dNum3, dNum4;
    private Button calcBtn;

    /** Debug screenshots only: fill a tool with the example data and press Hitung. */
    void demo(int tool) {
        String poly = "T6, T7, T8, T9, T10";
        switch (tool) {
            case 1: pts.get(0).fill("CP1"); pts.get(1).fill("CP3"); break;
            case 12: dList.setText(poly); break;
            case 13: dList.setText(poly); dNum.setText("12"); break;
            case 14: dList.setText("T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, CP1, CP2, CP3"); dNum.setText("12.2"); break;
            case 18: dNum.setText("35 20 00"); dNum2.setText("150"); dNum3.setText("40"); dNum4.setText("1250"); break;
            default: return;
        }
        if (calcBtn != null) calcBtn.performClick();
        if (a.content.getParent() instanceof android.widget.ScrollView) {
            android.widget.ScrollView sv = (android.widget.ScrollView) a.content.getParent();
            sv.postDelayed(() -> sv.scrollTo(0, Math.max(0, a.content.getHeight() - sv.getHeight())), 300);
        }
    }

    void show(int tool) {
        switch (tool) {
            case 0: calculator(); break;
            case 1: inverse(); break;
            case 2: angle(); break;
            case 3: bisector(); break;
            case 4: pointToLine(); break;
            case 5: offsetPoint(); break;
            case 6: extend(); break;
            case 7: divide(); break;
            case 8: intersect(); break;
            case 9: angleDistance(); break;
            case 10: forward(); break;
            case 11: distanceIntersection(); break;
            case 12: area(); break;
            case 13: areaCut(); break;
            case 14: volume(); break;
            case 15: convert(); break;
            case 16: geodesic(); break;
            case 17: scale(); break;
            case 18: curve(); break;
            default: geoid(); break;
        }
    }

    // ------------------------------------------------------------------ building blocks
    private static String f3(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.3f", v); }
    private static String f4(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.4f", v); }
    private static String dms(double v) { return Double.isNaN(v) ? "-" : Geo.dms(v); }

    private void note(String s) { a.text(s, 13, MainActivity.MUTED, false); }

    private Button small(LinearLayout r, String label) {
        Button b = a.styled(label, 0xFF606A78);
        b.setTextSize(12.5f);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(a.dp(64), a.dp(40));
        lp.setMargins(a.dp(4), 0, 0, 0);
        r.addView(b, lp);
        return b;
    }

    private void pickPoint(java.util.function.Consumer<String> done) {
        List<String> names = eng.pointNames();
        if (names.isEmpty()) { a.toast("Belum ada titik di HP atau desain"); return; }
        new AlertDialog.Builder(a).setTitle("Pilih titik").setItems(names.toArray(new String[0]), (d, w) -> done.accept(names.get(w))).show();
    }

    /** A grid point input: name (pick / GPS), N, E, Z. */
    final class Pt {
        final String label;
        EditText name, n, e, z;

        Pt(String label, boolean withZ) {
            this.label = label;
            pts.add(this);
            a.section(label);
            LinearLayout r = a.row();
            name = a.inlineEdit(r, "Nama", "", MainActivity.TXT, 1);
            small(r, "Pilih").setOnClickListener(v -> pickPoint(this::fill));
            small(r, "GPS").setOnClickListener(v -> {
                double[] g = eng.currentGrid();
                if (g == null) { a.toast("Belum ada posisi dari receiver"); return; }
                name.setText("GPS");
                set(g[0], g[1], g[2]);
            });
            LinearLayout r2 = a.row();
            n = a.inlineEdit(r2, "N", "", MainActivity.NUM, 1);
            e = a.inlineEdit(r2, " E", "", MainActivity.NUM, 1);
            if (withZ) z = a.inlineEdit(r2, " Z", "", MainActivity.NUM, 0.8f);
            name.setOnFocusChangeListener((v, has) -> { if (!has && n.getText().toString().trim().isEmpty()) fill(name.getText().toString()); });
        }

        void fill(String nm) {
            double[] p = eng.lookup(nm);
            if (p == null) return;
            name.setText(nm.trim());
            set(p[0], p[1], p[2]);
        }

        void set(double nn, double ee, double zz) {
            n.setText(f4(nn)); e.setText(f4(ee));
            if (z != null) z.setText(Double.isNaN(zz) ? "" : f4(zz));
        }

        double[] get() {
            if (n.getText().toString().trim().isEmpty() || e.getText().toString().trim().isEmpty()) fill(name.getText().toString());
            double nn = MainActivity.num(n, Double.NaN), ee = MainActivity.num(e, Double.NaN);
            if (Double.isNaN(nn) || Double.isNaN(ee)) throw new IllegalArgumentException("Isi koordinat " + label);
            return new double[]{nn, ee, z == null ? Double.NaN : MainActivity.num(z, Double.NaN)};
        }

        String nm() { String t = name.getText().toString().trim(); return t.isEmpty() ? label : t; }
    }

    /** A lat / lon / height input for the geodetic tools. */
    final class Geod {
        final String label;
        EditText lat, lon, h, name;

        Geod(String label) {
            this.label = label;
            a.section(label);
            LinearLayout r = a.row();
            name = a.inlineEdit(r, "Nama", "", MainActivity.TXT, 1);
            small(r, "Pilih").setOnClickListener(v -> pickPoint(nm -> {
                double[] p = eng.lookup(nm);
                if (p == null) return;
                double la = p[3], lo = p[4];
                if (Double.isNaN(la) || Double.isNaN(lo)) { double[] g = eng.gridToGeo(p[0], p[1]); la = g[0]; lo = g[1]; }
                name.setText(nm);
                lat.setText(String.format(Locale.US, "%.9f", la)); lon.setText(String.format(Locale.US, "%.9f", lo));
            }));
            small(r, "GPS").setOnClickListener(v -> {
                Nmea.Fix f = eng.nmea.snapshot();
                if (Double.isNaN(f.lat)) { a.toast("Belum ada posisi dari receiver"); return; }
                name.setText("GPS");
                lat.setText(String.format(Locale.US, "%.9f", f.lat)); lon.setText(String.format(Locale.US, "%.9f", f.lon));
                h.setText(f4(f.ellH()));
            });
            LinearLayout r2 = a.row();
            lat = a.inlineEdit(r2, "Lintang", "", MainActivity.TXT, 1);
            lon = a.inlineEdit(r2, " Bujur", "", MainActivity.TXT, 1);
            LinearLayout r3 = a.row();
            h = a.inlineEdit(r3, "Tinggi elipsoid (m)", "", MainActivity.NUM, 1);
            note("Lintang/bujur: derajat desimal (selatan/barat negatif) atau \"-6 12 30.5\".");
        }

        double[] get() {
            try {
                double la = Cogo.parseAngle(lat.getText().toString()), lo = Cogo.parseAngle(lon.getText().toString());
                return new double[]{la, lo, MainActivity.num(h, 0)};
            } catch (Exception x) {
                throw new IllegalArgumentException("Isi lintang dan bujur " + label);
            }
        }
    }

    private TextView result() {
        TextView t = a.liveText(15.5f, MainActivity.INK, true);
        t.setTypeface(Typeface.MONOSPACE);
        t.setPadding(0, a.dp(10), 0, a.dp(6));
        return t;
    }

    private interface Calc { void run() throws Exception; }

    private void calcButton(TextView out, Calc c) {
        calcBtn = a.button("Hitung", MainActivity.BLUE, v -> {
            try { c.run(); }
            catch (Exception x) { out.setText("⚠ " + (x.getMessage() == null ? x.toString() : x.getMessage())); out.setTextColor(MainActivity.RED); return; }
            out.setTextColor(MainActivity.INK);
        });
    }

    /** Save row for a computed point: name + Simpan. last[0] holds {n, e, z} after a calculation. */
    private void saveRow(double[][] last, String code) {
        LinearLayout r = a.row();
        EditText nm = a.inlineEdit(r, "Simpan sebagai", "", MainActivity.TXT, 1);
        Button b = small(r, "Simpan");
        b.setOnClickListener(v -> {
            if (last[0] == null) { a.toast("Hitung dulu"); return; }
            try {
                eng.saveCalcPoint(nm.getText().toString(), code, last[0][0], last[0][1], last[0][2]);
                a.toast(nm.getText().toString().trim() + " tersimpan di Titik Ukur (jenis: hitung)");
                nm.setText("");
            } catch (Exception x) { a.toast(x.getMessage()); }
        });
    }

    private EditText field(String label, String value, int type) { return a.edit(label, value, type); }

    private static double angle(EditText e) {
        try { return Cogo.parseAngle(e.getText().toString()); }
        catch (Exception x) { throw new IllegalArgumentException("Sudut belum benar (contoh: 45.5 atau 45 30 00)"); }
    }

    private static double val(EditText e, String what) {
        double v = MainActivity.num(e, Double.NaN);
        if (Double.isNaN(v)) throw new IllegalArgumentException("Isi " + what);
        return v;
    }

    private RadioGroup radios(String... labels) {
        RadioGroup g = new RadioGroup(a);
        g.setOrientation(LinearLayout.HORIZONTAL);
        for (int i = 0; i < labels.length; i++) {
            RadioButton rb = new RadioButton(a);
            rb.setText(labels[i]); rb.setTextColor(MainActivity.INK); rb.setId(300 + i);
            g.addView(rb, new RadioGroup.LayoutParams(0, -2, 1));
        }
        g.check(300);
        a.content.addView(g, new LinearLayout.LayoutParams(-1, -2));
        return g;
    }

    private static int sel(RadioGroup g) { return g.getCheckedRadioButtonId() - 300; }

    /** List of point names (boundary, volume): typed, picked one by one, or from a measured line/polygon. */
    private EditText pointList(String label, boolean allButton) {
        a.section(label);
        EditText t = new EditText(a);
        t.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        t.setMinLines(2);
        t.setTextColor(MainActivity.INK);
        t.setHint("P1, P2, P3, …");
        a.content.addView(t);
        LinearLayout r = a.row();
        Button add = a.styled("+ Titik", 0xFF606A78); add.setTextSize(12.5f);
        Button feat = a.styled("Dari garis/poligon", 0xFF606A78); feat.setTextSize(12.5f);
        r.addView(add, new LinearLayout.LayoutParams(0, a.dp(40), 1));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, a.dp(40), 1.6f); lp.setMargins(a.dp(6), 0, 0, 0);
        r.addView(feat, lp);
        add.setOnClickListener(v -> pickPoint(nm -> {
            String cur = t.getText().toString().trim();
            t.setText(cur.isEmpty() ? nm : cur + ", " + nm);
        }));
        feat.setOnClickListener(v -> {
            JSONArray pts = eng.localPoints();
            List<Engine.Feature> fs = Engine.features(pts);
            if (fs.isEmpty()) { a.toast("Belum ada garis/poligon yang diukur"); return; }
            String[] its = new String[fs.size()];
            for (int i = 0; i < fs.size(); i++) its[i] = (fs.get(i).geom.equals("polygon") ? "Poligon " : "Garis ") + fs.get(i).name + " (" + fs.get(i).v.size() + " titik)";
            new AlertDialog.Builder(a).setTitle("Ambil titik dari").setItems(its, (d, w) -> {
                Engine.Feature f = fs.get(w);
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < pts.length(); i++) {
                    JSONObject p = pts.optJSONObject(i);
                    if (p.optString("geom").equals(f.geom) && p.optString("feature").equals(f.name)) sb.append(sb.length() == 0 ? "" : ", ").append(p.optString("name"));
                }
                t.setText(sb.toString());
            }).show();
        });
        if (allButton) {
            Button all = a.styled("Semua titik ukur di HP", 0xFF606A78); all.setTextSize(12.5f);
            LinearLayout.LayoutParams l2 = new LinearLayout.LayoutParams(-1, a.dp(40)); l2.setMargins(0, a.dp(6), 0, 0);
            a.content.addView(all, l2);
            all.setOnClickListener(v -> {
                JSONArray pts = eng.localPoints();
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < pts.length(); i++) {
                    JSONObject p = pts.optJSONObject(i);
                    if (p.optString("kind").equals("stakeout") || p.isNull("z")) continue;
                    sb.append(sb.length() == 0 ? "" : ", ").append(p.optString("name"));
                }
                t.setText(sb.toString());
            });
        }
        return t;
    }

    private List<double[]> readList(EditText t, boolean needZ) {
        List<double[]> out = new ArrayList<>();
        for (String nm : t.getText().toString().split("[,;\\s]+")) {
            if (nm.trim().isEmpty()) continue;
            double[] p = eng.lookup(nm);
            if (p == null) throw new IllegalArgumentException("Titik " + nm + " tidak ditemukan");
            if (needZ && Double.isNaN(p[2])) throw new IllegalArgumentException("Titik " + nm + " tidak punya elevasi");
            out.add(new double[]{p[0], p[1], p[2]});
        }
        return out;
    }

    // ------------------------------------------------------------------ tools
    private void calculator() {
        note("Operasi + − × ÷ ^ dan kurung; fungsi sqrt, sin, cos, tan, asin, acos, atan (dalam derajat), abs, ln, log, pi.");
        EditText ex = field("Ekspresi", "", InputType.TYPE_CLASS_TEXT);
        TextView out = result();
        calcButton(out, () -> {
            double v = Cogo.eval(ex.getText().toString());
            out.setText(String.format(Locale.US, "= %.10g", v) + (Math.abs(v) <= 360 ? "\n  sebagai sudut: " + Geo.dms(v) : ""));
        });
    }

    private void inverse() {
        Pt p1 = new Pt("Titik awal", true), p2 = new Pt("Titik akhir", true);
        TextView out = result();
        calcButton(out, () -> {
            double[] r = Cogo.inverse(p1.get(), p2.get());
            out.setText(String.format(Locale.US, "Azimut          %s\nAzimut balik    %s\nJarak datar     %.3f m\nBeda tinggi     %s m\nJarak miring    %s m\nKemiringan      %s %%  (%s)\nΔN %.3f   ΔE %.3f",
                    dms(r[0]), dms(Cogo.norm360(r[0] + 180)), r[1], f3(r[2]), f3(r[3]), Double.isNaN(r[4]) ? "-" : String.format(Locale.US, "%.3f", r[4]),
                    Double.isNaN(r[4]) || r[4] == 0 ? "-" : String.format(Locale.US, "1 : %.2f", Math.abs(100 / r[4])),
                    p2.get()[0] - p1.get()[0], p2.get()[1] - p1.get()[1])
                    + (Double.isNaN(r[5]) ? "" : "\nSudut lereng    " + dms(r[5])));
        });
    }

    private void angle() {
        note("Sudut di titik O dari garis O→A ke garis O→B, diukur searah jarum jam.");
        Pt o = new Pt("Titik O (titik sudut)", false), pa = new Pt("Titik A", false), pb = new Pt("Titik B", false);
        TextView out = result();
        calcButton(out, () -> {
            double ang = Cogo.includedAngle(o.get(), pa.get(), pb.get());
            out.setText(String.format(Locale.US, "Sudut (searah jarum jam)  %s\nSudut pelengkap (360°−)    %s\nSudut dalam (≤ 180°)       %s",
                    dms(ang), dms(360 - ang), dms(ang <= 180 ? ang : 360 - ang)));
        });
    }

    private void bisector() {
        note("Garis bagi sudut A–B–C dengan titik sudut di B. Hasil: titik potong garis bagi dengan garis A–C.");
        Pt pa = new Pt("Titik A", true), pb = new Pt("Titik B (titik sudut)", true), pc = new Pt("Titik C", true);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] r = Cogo.bisector(pa.get(), pb.get(), pc.get());
            last[0] = new double[]{r[0], r[1], r[2]};
            out.setText(String.format(Locale.US, "Azimut garis bagi  %s\nSetengah sudut     %s\nTitik di A–C\nN %.4f\nE %.4f\nZ %s", dms(r[3]), dms(r[4]), r[0], r[1], f4(r[2])));
        });
        saveRow(last, "garis bagi");
    }

    private void pointToLine() {
        note("Jarak tegak lurus titik P ke garis A→B: STA dari A, offset (kanan +), dan titik kakinya. Elevasi kaki mengikuti kemiringan A–B.");
        Pt pa = new Pt("Titik awal A", true), pb = new Pt("Titik akhir B", true), pp = new Pt("Titik P", true);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] r = Cogo.stationOffset(pa.get(), pb.get(), pp.get());
            last[0] = new double[]{r[2], r[3], r[4]};
            double dz = pp.get()[2] - r[4];
            out.setText(String.format(Locale.US, "STA (dari A)     %.3f m\nOffset           %s %.3f m\nJarak tegak lurus %.3f m\nKaki tegak lurus\nN %.4f\nE %.4f\nZ %s%s",
                    r[0], r[1] >= 0 ? "kanan" : "kiri", Math.abs(r[1]), Math.abs(r[1]), r[2], r[3], f4(r[4]),
                    Double.isNaN(dz) ? "" : String.format(Locale.US, "\nBeda tinggi P − kaki %+.3f m", dz)));
        });
        saveRow(last, "kaki");
    }

    private void offsetPoint() {
        note("Titik pada STA tertentu sepanjang A→B (boleh di luar A–B) lalu digeser tegak lurus: offset kanan +, kiri −.");
        Pt pa = new Pt("Titik awal A", true), pb = new Pt("Titik akhir B", true);
        LinearLayout r = a.row();
        EditText st = a.inlineEdit(r, "STA (m)", "", MainActivity.NUM, 1);
        EditText off = a.inlineEdit(r, " Offset (m)", "", MainActivity.NUM, 1);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] p = Cogo.offsetPoint(pa.get(), pb.get(), val(st, "STA"), val(off, "offset"));
            last[0] = p;
            out.setText(String.format(Locale.US, "N %.4f\nE %.4f\nZ %s", p[0], p[1], f4(p[2])));
        });
        saveRow(last, "offset");
    }

    private void extend() {
        note("Memperpanjang garis A→B sejauh L dari B (L negatif = mundur ke arah A).");
        Pt pa = new Pt("Titik A", true), pb = new Pt("Titik B", true);
        EditText l = field("Panjang L (m)", "", MainActivity.NUM);
        CheckBox useZ = a.check("Pakai Z: L adalah jarak miring dan elevasi mengikuti kemiringan A–B", false);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] p = Cogo.extend(pa.get(), pb.get(), val(l, "panjang L"), useZ.isChecked());
            last[0] = p;
            out.setText(String.format(Locale.US, "N %.4f\nE %.4f\nZ %s", p[0], p[1], f4(p[2])));
        });
        saveRow(last, "perpanjangan");
    }

    private void divide() {
        Pt pa = new Pt("Titik awal", true), pb = new Pt("Titik akhir", true);
        LinearLayout r = a.row();
        EditText cnt = a.inlineEdit(r, "Jumlah bagian", "4", MainActivity.INT, 1);
        EditText pre = a.inlineEdit(r, " Awalan nama", "B", MainActivity.TXT, 1);
        TextView out = result();
        List<double[]> last = new ArrayList<>();
        calcButton(out, () -> {
            last.clear();
            last.addAll(Cogo.divide(pa.get(), pb.get(), MainActivity.inum(cnt, 0)));
            StringBuilder sb = new StringBuilder(String.format(Locale.US, "Panjang tiap bagian %.3f m\n", Cogo.inverse(pa.get(), pb.get())[1] / (last.size() + 1)));
            for (int i = 0; i < last.size(); i++)
                sb.append(String.format(Locale.US, "%s%d  N %.3f  E %.3f  Z %s\n", pre.getText().toString().trim(), i + 1, last.get(i)[0], last.get(i)[1], f3(last.get(i)[2])));
            out.setText(sb.toString().trim());
        });
        a.button("Simpan semua titik", MainActivity.GREEN, v -> {
            if (last.isEmpty()) { a.toast("Hitung dulu"); return; }
            int ok = 0;
            String err = null;
            for (int i = 0; i < last.size(); i++) {
                try { eng.saveCalcPoint(pre.getText().toString().trim() + (i + 1), "bagi sama", last.get(i)[0], last.get(i)[1], last.get(i)[2]); ok++; }
                catch (Exception x) { err = x.getMessage(); }
            }
            a.toast(ok + " titik tersimpan" + (err == null ? "" : " · " + err));
        });
    }

    private void intersect() {
        note("Perpotongan garis A–B dengan garis C–D (garis dianggap tak terbatas). Elevasi mengikuti kemiringan A–B.");
        Pt pa = new Pt("Titik A", true), pb = new Pt("Titik B", true), pc = new Pt("Titik C", false), pd = new Pt("Titik D", false);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] r = Cogo.intersect(pa.get(), pb.get(), pc.get(), pd.get());
            if (r == null) throw new IllegalArgumentException("Kedua garis sejajar");
            last[0] = new double[]{r[0], r[1], r[2]};
            boolean inAB = r[4] >= 0 && r[4] <= 1, inCD = r[5] >= 0 && r[5] <= 1;
            out.setText(String.format(Locale.US, "N %.4f\nE %.4f\nZ %s\nSudut antar garis %s\n%s", r[0], r[1], f4(r[2]), dms(r[3]),
                    inAB && inCD ? "Titik potong ada di dalam kedua ruas" : "Titik potong di perpanjangan " + (inAB ? "C–D" : inCD ? "A–B" : "kedua garis")));
        });
        saveRow(last, "perpotongan");
    }

    private void angleDistance() {
        note("Dari titik A: arah acuan A→B, putar sudut α searah jarum jam, lalu jarak datar L.");
        Pt pa = new Pt("Titik A (berdiri)", true), pb = new Pt("Titik B (arah acuan)", false);
        LinearLayout r = a.row();
        EditText al = a.inlineEdit(r, "Sudut α", "", MainActivity.TXT, 1);
        EditText l = a.inlineEdit(r, " Jarak L (m)", "", MainActivity.NUM, 1);
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] pA = pa.get(), pB = pb.get();
            double[] p = Cogo.angleDistance(pA, pB, angle(al), val(l, "jarak L"));
            last[0] = p;
            out.setText(String.format(Locale.US, "Azimut A→P %s\nN %.4f\nE %.4f\nZ %s", dms(Cogo.inverse(pA, p)[0]), p[0], p[1], f4(p[2])));
        });
        saveRow(last, "sudut jarak");
    }

    private void forward() {
        note("Titik P dari dua titik tetap A dan B dengan sudut α di A (antara A→B dan A→P) dan β di B (antara B→A dan B→P).");
        Pt pa = new Pt("Titik A", true), pb = new Pt("Titik B", true);
        LinearLayout r = a.row();
        EditText al = a.inlineEdit(r, "Sudut α", "", MainActivity.TXT, 1);
        EditText be = a.inlineEdit(r, " Sudut β", "", MainActivity.TXT, 1);
        RadioGroup side = radios("P di kiri A→B", "P di kanan A→B");
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] p = Cogo.forwardIntersection(pa.get(), pb.get(), angle(al), angle(be), sel(side) == 0);
            last[0] = p;
            out.setText(String.format(Locale.US, "N %.4f\nE %.4f\nZ %s (rata-rata A dan B)\nJarak A–P %.3f  B–P %.3f", p[0], p[1], f4(p[2]),
                    Cogo.inverse(pa.get(), p)[1], Cogo.inverse(pb.get(), p)[1]));
        });
        saveRow(last, "ke muka");
    }

    private void distanceIntersection() {
        note("Titik P yang berjarak L1 dari A dan L2 dari B (dua lingkaran berpotongan); pilih sisi P terhadap A→B.");
        Pt pa = new Pt("Titik A", true), pb = new Pt("Titik B", true);
        LinearLayout r = a.row();
        EditText l1 = a.inlineEdit(r, "L1 dari A", "", MainActivity.NUM, 1);
        EditText l2 = a.inlineEdit(r, " L2 dari B", "", MainActivity.NUM, 1);
        RadioGroup side = radios("P di kiri A→B", "P di kanan A→B");
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double[] p = Cogo.distanceIntersection(pa.get(), pb.get(), val(l1, "L1"), val(l2, "L2"), sel(side) == 0);
            last[0] = p;
            out.setText(String.format(Locale.US, "N %.4f\nE %.4f\nZ %s (rata-rata A dan B)", p[0], p[1], f4(p[2])));
        });
        saveRow(last, "perpotongan jarak");
    }

    private void area() {
        EditText list = pointList("Titik batas (berurutan keliling)", false);
        dList = list;
        TextView out = result();
        calcButton(out, () -> {
            List<double[]> v = readList(list, false);
            if (v.size() < 3) throw new IllegalArgumentException("Butuh minimal 3 titik");
            double ar = Cogo.area(v);
            out.setText(String.format(Locale.US, "Luas      %.3f m²\n          %.4f ha\nKeliling  %.3f m\nTitik     %d", ar, ar / 10000, Cogo.perimeter(v), v.size()));
        });
    }

    private void areaCut() {
        EditText list = pointList("Titik batas bidang (berurutan keliling)", false);
        EditText target = field("Luas bagian yang dipotong (m²)", "", MainActivity.NUM);
        dList = list; dNum = target;
        RadioGroup mode = radios("Sejajar sisi", "Berputar di titik");
        EditText idx = field("Nomor sisi / titik acuan (1 = titik pertama → titik kedua)", "1", MainActivity.INT);
        note("Sejajar sisi: garis potong sejajar sisi acuan dan bagian yang dipotong menempel pada sisi itu. Berputar di titik: garis potong lewat titik acuan; bagiannya memuat sisi dari titik itu ke titik berikutnya.");
        LinearLayout r = a.row();
        EditText pre = a.inlineEdit(r, "Awalan nama titik potong", "BP", MainActivity.TXT, 1);
        TextView out = result();
        List<double[]> last = new ArrayList<>();
        calcButton(out, () -> {
            List<double[]> v = readList(list, false);
            if (v.size() < 3) throw new IllegalArgumentException("Butuh minimal 3 titik");
            int k = MainActivity.inum(idx, 1) - 1;
            if (k < 0 || k >= v.size()) throw new IllegalArgumentException("Nomor sisi 1 sampai " + v.size());
            List<double[]> cut = Cogo.divideArea(v, val(target, "luas"), sel(mode) == 0, k);
            double got = cut.remove(cut.size() - 1)[0];
            last.clear(); last.addAll(cut);
            StringBuilder sb = new StringBuilder(String.format(Locale.US, "Luas total   %.3f m²\nBagian ini   %.3f m²\nSisanya      %.3f m²\nTitik potong:\n", Cogo.area(v), got, Cogo.area(v) - got));
            for (int i = 0; i < cut.size(); i++) sb.append(String.format(Locale.US, "%s%d  N %.3f  E %.3f\n", pre.getText().toString().trim(), i + 1, cut.get(i)[0], cut.get(i)[1]));
            if (cut.size() >= 2) sb.append(String.format(Locale.US, "Panjang garis potong %.3f m", Math.hypot(cut.get(cut.size() - 1)[0] - cut.get(0)[0], cut.get(cut.size() - 1)[1] - cut.get(0)[1])));
            out.setText(sb.toString().trim());
        });
        a.button("Simpan titik potong", MainActivity.GREEN, v -> {
            if (last.isEmpty()) { a.toast("Hitung dulu"); return; }
            int ok = 0; String err = null;
            for (int i = 0; i < last.size(); i++) {
                try { eng.saveCalcPoint(pre.getText().toString().trim() + (i + 1), "bagi luas", last.get(i)[0], last.get(i)[1], Double.NaN); ok++; }
                catch (Exception x) { err = x.getMessage(); }
            }
            a.toast(ok + " titik tersimpan" + (err == null ? "" : " · " + err));
        });
    }

    private void volume() {
        note("Permukaan dibentuk jaring segitiga (TIN) dari titik-titik ber-elevasi, lalu dibandingkan dengan bidang datar tinggi acuan. Galian = di atas acuan, timbunan = di bawah.");
        EditText list = pointList("Titik permukaan (minimal 3, punya elevasi)", true);
        LinearLayout r = a.row();
        EditText ref = a.inlineEdit(r, "Tinggi acuan (m)", "", MainActivity.NUM, 1);
        EditText edge = a.inlineEdit(r, " Sisi maks (m, 0 = semua)", "0", MainActivity.NUM, 1);
        dList = list; dNum = ref;
        TextView out = result();
        calcButton(out, () -> {
            List<double[]> v = readList(list, true);
            if (v.size() < 3) throw new IllegalArgumentException("Butuh minimal 3 titik ber-elevasi");
            double[] res = Cogo.volume(v, val(ref, "tinggi acuan"), Math.max(0, MainActivity.num(edge, 0)));
            if (res[3] == 0) throw new IllegalArgumentException("Tidak ada segitiga (titik segaris, atau sisi maks terlalu kecil)");
            double zmin = Double.MAX_VALUE, zmax = -Double.MAX_VALUE;
            for (double[] p : v) { zmin = Math.min(zmin, p[2]); zmax = Math.max(zmax, p[2]); }
            out.setText(String.format(Locale.US, "Galian (cut)     %.3f m³\nTimbunan (fill)  %.3f m³\nSelisih          %+.3f m³\nLuas datar       %.3f m²\nSegitiga         %.0f\nTitik            %d (Z %.3f – %.3f)",
                    res[0], res[1], res[0] - res[1], res[2], res[3], v.size(), zmin, zmax));
        });
    }

    private void convert() {
        note("Sistem pekerjaan: " + eng.proj().name + (eng.horizontal() == null ? "" : " + kalibrasi lokal") + ". NEZ memakai Z = tinggi elipsoid − N geoid (bila geoid tersedia).");
        RadioGroup src = radios("BLH", "XYZ", "NEZ");
        LinearLayout r1 = a.row();
        EditText i1 = a.inlineEdit(r1, "Lintang / X / N", "", MainActivity.TXT, 1);
        LinearLayout r2 = a.row();
        EditText i2 = a.inlineEdit(r2, "Bujur / Y / E", "", MainActivity.TXT, 1);
        LinearLayout r3 = a.row();
        EditText i3 = a.inlineEdit(r3, "Tinggi / Z / Z", "", MainActivity.NUM, 1);
        a.button("Isi dengan posisi sekarang (BLH)", 0xFF606A78, v -> {
            Nmea.Fix f = eng.nmea.snapshot();
            if (Double.isNaN(f.lat)) { a.toast("Belum ada posisi"); return; }
            ((RadioButton) src.getChildAt(0)).setChecked(true);
            i1.setText(String.format(Locale.US, "%.9f", f.lat)); i2.setText(String.format(Locale.US, "%.9f", f.lon)); i3.setText(f4(f.ellH()));
        });
        TextView out = result();
        double[][] last = new double[1][];
        calcButton(out, () -> {
            double lat, lon, h;
            int m = sel(src);
            if (m == 0) {
                lat = Cogo.parseAngle(i1.getText().toString()); lon = Cogo.parseAngle(i2.getText().toString()); h = MainActivity.num(i3, 0);
            } else if (m == 1) {
                double[] g = Cogo.fromXyz(val(i1, "X"), val(i2, "Y"), val(i3, "Z"));
                lat = g[0]; lon = g[1]; h = g[2];
            } else {
                double[] g = eng.gridToGeo(val(i1, "N"), val(i2, "E"));
                lat = g[0]; lon = g[1];
                double gn = eng.geoidN(lat, lon);
                double zz = MainActivity.num(i3, Double.NaN);
                h = Double.isNaN(zz) ? 0 : zz + (Double.isNaN(gn) ? 0 : gn);
            }
            double[] xyz = Cogo.toXyz(lat, lon, h);
            double[] ne = eng.geoToGrid(lat, lon);
            double gn = eng.geoidN(lat, lon);
            last[0] = new double[]{ne[0], ne[1], Double.isNaN(gn) ? Double.NaN : h - gn};
            out.setText(String.format(Locale.US, "BLH (WGS84)\n  %s\n  %s\n  h %.4f m\n  %.9f, %.9f\nXYZ (geosentrik)\n  X %.4f\n  Y %.4f\n  Z %.4f\nNEZ (%s)\n  N %.4f\n  E %.4f\n  Z %s%s",
                    Geo.dms(lat), Geo.dms(lon), h, lat, lon, xyz[0], xyz[1], xyz[2], eng.proj().name, ne[0], ne[1], f4(last[0][2]),
                    Double.isNaN(gn) ? "  (geoid tidak tersedia)" : String.format(Locale.US, "  (N geoid %.3f)", gn)));
        });
        saveRow(last, "konversi");
    }

    private void geodesic() {
        Geod g1 = new Geod("Titik awal"), g2 = new Geod("Titik akhir");
        TextView out = result();
        calcButton(out, () -> {
            double[] p = g1.get(), q = g2.get();
            double[] v = Cogo.vincenty(p[0], p[1], q[0], q[1]);
            double gc = Cogo.greatCircle(p[0], p[1], q[0], q[1]);
            double dh = q[2] - p[2];
            out.setText(String.format(Locale.US, "Jarak elipsoid (Vincenty) %.3f m\nAzimut awal   %s\nAzimut akhir  %s\nJarak lingkaran besar (bola) %.3f m\nBeda tinggi elipsoid %+.3f m\nJarak miring kira-kira %.3f m",
                    v[0], dms(v[1]), dms(v[2]), gc, dh, Math.hypot(v[0], dh)));
        });
    }

    private void scale() {
        note("Faktor skala di satu lokasi: jarak di lapangan (ground) = jarak grid ÷ faktor gabungan.");
        Geod g = new Geod("Lokasi");
        EditText dg = field("Jarak grid untuk diubah (opsional, m)", "", MainActivity.NUM);
        TextView out = result();
        calcButton(out, () -> {
            double[] p = g.get();
            double R = Cogo.meanRadius(p[0]);
            double ef = R / (R + p[2]);
            double gf = Cogo.gridScale(eng.proj(), p[0], p[1]);
            double cf = ef * gf;
            double d = MainActivity.num(dg, Double.NaN);
            out.setText(String.format(Locale.US, "Proyeksi %s\nFaktor elevasi   %.9f\nFaktor skala grid %.9f\nFaktor gabungan  %.9f\n(%+.1f ppm)%s", eng.proj().name, ef, gf, cf, (cf - 1) * 1e6,
                    Double.isNaN(d) ? "" : String.format(Locale.US, "\nGrid %.3f m → ground %.3f m", d, d / cf)));
        });
    }

    private void curve() {
        note("Tikungan dengan lengkung peralihan (Spiral–Circle–Spiral); isi Ls = 0 untuk tikungan lingkaran penuh (Full Circle). Rumus Bina Marga.");
        LinearLayout r1 = a.row();
        EditText de = a.inlineEdit(r1, "Sudut Δ", "", MainActivity.TXT, 1);
        EditText rr = a.inlineEdit(r1, " R (m)", "", MainActivity.NUM, 1);
        LinearLayout r2 = a.row();
        EditText ls = a.inlineEdit(r2, "Ls (m)", "0", MainActivity.NUM, 1);
        EditText pi = a.inlineEdit(r2, " STA PI (m)", "", MainActivity.NUM, 1);
        dNum = de; dNum2 = rr; dNum3 = ls; dNum4 = pi;
        TextView out = result();
        calcButton(out, () -> {
            double lsv = Math.max(0, MainActivity.num(ls, 0));
            double[] c = Cogo.curve(angle(de), val(rr, "R"), lsv);
            StringBuilder sb = new StringBuilder(String.format(Locale.US, "%s\nθs %s\np  %.4f m\nk  %.4f m\nT  %.3f m (PI → %s)\nE  %.3f m\nLc %.3f m\nL total %.3f m",
                    lsv == 0 ? "Full Circle" : "Spiral–Circle–Spiral", dms(c[0]), c[1], c[2], c[3], lsv == 0 ? "TC" : "TS", c[4], c[5], c[6]));
            if (lsv > 0) sb.append(String.format(Locale.US, "\nXs %.4f  Ys %.4f", c[7], c[8]));
            double piSta = MainActivity.num(pi, Double.NaN);
            if (!Double.isNaN(piSta)) {
                double ts = piSta - c[3];
                if (lsv == 0) sb.append(String.format(Locale.US, "\nSTA TC %s\nSTA CT %s", id.survey.rover.core.Road.sta(ts), id.survey.rover.core.Road.sta(ts + c[5])));
                else sb.append(String.format(Locale.US, "\nSTA TS %s\nSTA SC %s\nSTA CS %s\nSTA ST %s", id.survey.rover.core.Road.sta(ts), id.survey.rover.core.Road.sta(ts + lsv),
                        id.survey.rover.core.Road.sta(ts + lsv + c[5]), id.survey.rover.core.Road.sta(ts + c[6])));
            }
            if (c[5] < 20 && c[5] >= 0) sb.append("\n⚠ Lc < 20 m: pertimbangkan tikungan S–S");
            out.setText(sb.toString());
        });
    }

    private void geoid() {
        TextView hst = a.liveText(13, MainActivity.MUTED, false);
        a.live.add(() -> hst.setText(eng.heightStatus()));
        Geod g = new Geod("Lokasi");
        g.lat.setText("-6.175392"); g.lon.setText("106.827153");
        TextView out = result();
        calcButton(out, () -> {
            double[] p = g.get();
            double gn = eng.geoidN(p[0], p[1]);
            out.setText(Double.isNaN(gn) ? "Di luar grid geoid" : String.format(Locale.US, "N = %.3f m%s\nTinggi ortometrik = tinggi elipsoid − N",
                    gn, MainActivity.num(g.h, Double.NaN) == MainActivity.num(g.h, Double.NaN) ? String.format(Locale.US, "\nH = %.3f − %.3f = %.3f m", p[2], gn, p[2] - gn) : ""));
        });
    }
}
