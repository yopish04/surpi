package id.survey.rover;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.util.Base64;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;

import id.survey.rover.core.Geo;
import id.survey.rover.core.Geoid;
import id.survey.rover.core.Nmea;
import id.survey.rover.core.NtripClient;

/** All screens of the rover app, built in code (no layout files to keep in sync). */
public class MainActivity extends Activity {

    private static final int REQ_PERM = 1, REQ_SAVE_CSV = 2, REQ_SAVE_FILE = 3, REQ_OPEN_GEOID = 4;
    private static final int BLUE = Color.rgb(0x1F, 0x6F, 0xD1), GREEN = Color.rgb(0x1E, 0x8E, 0x3E),
            RED = Color.rgb(0xD0, 0x30, 0x30), ORANGE = Color.rgb(0xE6, 0x7E, 0x00), DARK = Color.rgb(0x33, 0x33, 0x33);

    private Engine eng;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private LinearLayout content;
    private ScrollView scroller;
    private TextView statusBar;
    private final List<Runnable> live = new ArrayList<>();
    private int tab = 0;
    private byte[] pendingFile;

    // stakeout selection
    private String stakeTarget = null;
    private String stakeLine = null;
    private boolean stakeLineMode = false;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        eng = Engine.get(this);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);

        statusBar = new TextView(this);
        statusBar.setBackgroundColor(DARK);
        statusBar.setTextColor(Color.WHITE);
        statusBar.setPadding(dp(10), dp(6), dp(10), dp(6));
        statusBar.setTextSize(13);
        statusBar.setTypeface(Typeface.MONOSPACE);
        root.addView(statusBar);

        ScrollView sv = new ScrollView(this);
        scroller = sv;
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(12), dp(8), dp(12), dp(24));
        sv.addView(content);
        root.addView(sv, new LinearLayout.LayoutParams(-1, 0, 1));

        LinearLayout tabs = new LinearLayout(this);
        tabs.setBackgroundColor(Color.rgb(0xF2, 0xF3, 0xF5));
        String[] names = {"Koneksi", "Ukur", "Stakeout", "Data", "Setelan"};
        for (int i = 0; i < names.length; i++) {
            final int t = i;
            Button bt = new Button(this);
            bt.setText(names[i]);
            bt.setAllCaps(false);
            bt.setTextSize(12);
            bt.setOnClickListener(v -> show(t));
            tabs.addView(bt, new LinearLayout.LayoutParams(0, -2, 1));
        }
        root.addView(tabs);
        setContentView(root);

        askPermissions();
        show(eng.s.token.isEmpty() ? 4 : 0);
        ui.post(tick);
    }

    @Override protected void onDestroy() { ui.removeCallbacks(tick); super.onDestroy(); }

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            updateStatusBar();
            for (Runnable r : live) r.run();
            ui.postDelayed(this, 500);
        }
    };

    private void askPermissions() {
        List<String> need = new ArrayList<>();
        if (Build.VERSION.SDK_INT >= 31) {
            if (checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) need.add(Manifest.permission.BLUETOOTH_CONNECT);
        }
        if (Build.VERSION.SDK_INT >= 33) {
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) need.add(Manifest.permission.POST_NOTIFICATIONS);
        }
        if (!need.isEmpty()) requestPermissions(need.toArray(new String[0]), REQ_PERM);
    }

    private boolean btAllowed() {
        return Build.VERSION.SDK_INT < 31 || checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED;
    }

    // ---------------- helpers ----------------
    private int dp(int v) { return (int) (v * getResources().getDisplayMetrics().density + 0.5f); }

    private TextView text(String s, float size, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s); t.setTextSize(size); t.setTextColor(color);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(3), 0, dp(3));
        content.addView(t);
        return t;
    }

    private TextView section(String s) {
        TextView t = text(s, 15, BLUE, true);
        t.setPadding(0, dp(14), 0, dp(4));
        return t;
    }

    private TextView liveText(float size, int color, boolean mono) {
        TextView t = text("", size, color, false);
        if (mono) t.setTypeface(Typeface.MONOSPACE);
        return t;
    }

    private EditText edit(String label, String value, int type) {
        text(label, 12, Color.GRAY, false);
        EditText e = new EditText(this);
        e.setText(value);
        e.setInputType(type);
        e.setSingleLine(type != (InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE));
        content.addView(e);
        return e;
    }

    private static final int NUM = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED;
    private static final int INT = InputType.TYPE_CLASS_NUMBER;
    private static final int TXT = InputType.TYPE_CLASS_TEXT;

    private Button button(String label, int color, View.OnClickListener l) {
        Button b = new Button(this);
        b.setText(label);
        b.setAllCaps(false);
        b.setTextColor(Color.WHITE);
        b.setBackgroundColor(color);
        b.setOnClickListener(l);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.setMargins(0, dp(6), 0, dp(6));
        content.addView(b, lp);
        return b;
    }

    private CheckBox check(String label, boolean v) {
        CheckBox c = new CheckBox(this);
        c.setText(label); c.setChecked(v);
        content.addView(c);
        return c;
    }

    private static double num(EditText e, double dflt) {
        try { return Double.parseDouble(e.getText().toString().trim().replace(',', '.')); } catch (Exception x) { return dflt; }
    }

    private static int inum(EditText e, int dflt) {
        try { return Integer.parseInt(e.getText().toString().trim()); } catch (Exception x) { return dflt; }
    }

    private void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_LONG).show(); }

    private interface Work { Object run() throws Exception; }
    private interface Done { void ok(Object result); }

    private void background(String busy, Work w, Done d) {
        if (busy != null) Toast.makeText(this, busy, Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            try {
                Object r = w.run();
                runOnUiThread(() -> d.ok(r));
            } catch (Exception e) {
                runOnUiThread(() -> toast("Gagal: " + e.getMessage()));
            }
        }).start();
    }

    private static String f3(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.3f", v); }
    private static String f1(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.1f", v); }

    private void updateStatusBar() {
        Nmea.Fix f = eng.nmea.snapshot();
        boolean fresh = System.currentTimeMillis() - f.ggaAtMs < 3000;
        String sol = fresh ? Nmea.qualityLabel(f.quality) : (eng.bt.isConnected() ? "Tanpa data" : "Receiver off");
        String ntrip = eng.ntrip.isConnected() ? "NTRIP ✓" : (eng.ntrip.isRunning() ? "NTRIP …" : "NTRIP -");
        statusBar.setText(String.format(Locale.US, "%-8s Sat %2d/%2d  H %s V %s  PDOP %s  Age %s\n%s   %s   %s",
                sol, f.satsUsed, f.satsInView, f3(f.hrms), f3(f.vrms), f1(f.pdop), f1(f.age),
                ntrip, eng.syncState(), eng.s.jobName.isEmpty() ? "Belum pilih pekerjaan" : eng.s.jobName));
        int c = !fresh ? Color.rgb(0x55, 0x55, 0x55) : f.quality == Nmea.Q_FIXED ? GREEN : f.quality == Nmea.Q_FLOAT ? ORANGE : RED;
        statusBar.setBackgroundColor(c);
    }

    private void show(int t) {
        tab = t;
        live.clear();
        content.removeAllViews();
        scroller.scrollTo(0, 0);   // every tab opens at its top
        switch (t) {
            case 0: tabConnect(); break;
            case 1: tabSurvey(); break;
            case 2: tabStakeout(); break;
            case 3: tabData(); break;
            default: tabSettings(); break;
        }
    }

    // ---------------- Koneksi ----------------
    @SuppressLint("MissingPermission")
    private void tabConnect() {
        section("Receiver GNSS (Bluetooth, semua merek)");
        text("Pasangkan (pair) receiver di Pengaturan Bluetooth HP dulu, lalu pilih di sini. Atur receiver agar mengirim NMEA GGA (wajib), GST, GSA dan GSV 1 Hz di port Bluetooth.", 12, Color.DKGRAY, false);
        final List<String> macs = new ArrayList<>();
        final List<String> labels = new ArrayList<>();
        if (btAllowed()) {
            BluetoothAdapter ad = BluetoothAdapter.getDefaultAdapter();
            if (ad != null) {
                try {
                    Set<BluetoothDevice> bonded = ad.getBondedDevices();
                    for (BluetoothDevice d : bonded) {
                        String n = d.getName() == null ? d.getAddress() : d.getName();
                        macs.add(d.getAddress());
                        labels.add(n + "  (" + d.getAddress() + ")");
                    }
                } catch (SecurityException ignored) {}
            } else {
                text("HP ini tidak punya Bluetooth.", 13, RED, true);
            }
        } else {
            button("Beri izin Bluetooth", BLUE, v -> askPermissions());
        }
        final Spinner sp = new Spinner(this);
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, labels));
        int sel = macs.indexOf(eng.s.btMac);
        if (sel >= 0) sp.setSelection(sel);
        content.addView(sp);
        button("Hubungkan receiver", GREEN, v -> {
            int i = sp.getSelectedItemPosition();
            if (i < 0 || i >= macs.size()) { toast("Belum ada receiver yang dipasangkan"); return; }
            RoverService.start(this);
            String lbl = labels.get(i);
            eng.connectReceiver(macs.get(i), lbl.substring(0, lbl.lastIndexOf("  (")));
        });
        button("Putuskan", RED, v -> eng.disconnectReceiver());
        TextView st = liveText(13, DARK, true);
        live.add(() -> st.setText(eng.btState() + String.format(Locale.US, "\nMasuk %d B · Keluar %d B · NMEA OK %d / rusak %d",
                eng.bt.bytesIn(), eng.bt.bytesOut(), eng.nmea.goodCount(), eng.nmea.badCount())));

        EditText init = edit("Perintah awal ke receiver saat terhubung (opsional, satu per baris, sesuai merek)",
                eng.s.initCommands, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        init.setMinLines(2);
        button("Simpan & kirim perintah", BLUE, v -> {
            eng.s.initCommands = init.getText().toString(); eng.save();
            new Thread(eng::sendInitCommands).start();
        });

        section("Koreksi RTK lewat internet (NTRIP)");
        text("Isi akun CORS (InaCORS BIG, CORS BPN, atau base sendiri). Kosongkan bila receiver sudah mendapat koreksi sendiri (radio / modem internal).", 12, Color.DKGRAY, false);
        EditText host = edit("Alamat caster", eng.s.ntripHost, TXT | InputType.TYPE_TEXT_VARIATION_URI);
        EditText port = edit("Port", String.valueOf(eng.s.ntripPort), INT);
        EditText mount = edit("Mountpoint", eng.s.ntripMount, TXT);
        EditText user = edit("Username", eng.s.ntripUser, TXT);
        EditText pass = edit("Password", eng.s.ntripPass, TXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        CheckBox auto = check("Sambungkan NTRIP otomatis saat aplikasi dibuka", eng.s.ntripAuto);
        Runnable saveNtrip = () -> {
            eng.s.ntripHost = host.getText().toString().trim();
            eng.s.ntripPort = inum(port, 2101);
            eng.s.ntripMount = mount.getText().toString().trim();
            eng.s.ntripUser = user.getText().toString().trim();
            eng.s.ntripPass = pass.getText().toString();
            eng.s.ntripAuto = auto.isChecked();
            eng.save();
        };
        button("Ambil daftar mountpoint", BLUE, v -> {
            saveNtrip.run();
            background("Mengambil sourcetable…", () -> NtripClient.sourceTable(eng.s.ntripHost, eng.s.ntripPort, eng.s.ntripUser, eng.s.ntripPass), r -> {
                @SuppressWarnings("unchecked") List<NtripClient.Mount> ms = (List<NtripClient.Mount>) r;
                if (ms.isEmpty()) { toast("Caster tidak mengirim daftar mountpoint"); return; }
                String[] items = new String[ms.size()];
                for (int i = 0; i < ms.size(); i++) items[i] = ms.get(i).toString();
                new AlertDialog.Builder(this).setTitle("Pilih mountpoint").setItems(items, (d, w) -> {
                    mount.setText(ms.get(w).name);
                    saveNtrip.run();
                }).show();
            });
        });
        button("Mulai NTRIP", GREEN, v -> { saveNtrip.run(); RoverService.start(this); eng.startNtrip(); });
        button("Hentikan NTRIP", RED, v -> eng.stopNtrip());
        TextView nt = liveText(13, DARK, true);
        live.add(() -> {
            long ago = eng.ntrip.lastDataMs() == 0 ? -1 : (System.currentTimeMillis() - eng.ntrip.lastDataMs()) / 1000;
            nt.setText(eng.ntrip.status() + String.format(Locale.US, "\nDiterima %d B%s", eng.ntrip.bytesReceived(),
                    ago < 0 ? "" : " · data terakhir " + ago + " s lalu"));
        });
        if (eng.s.ntripAuto && !eng.ntrip.isRunning() && !eng.s.ntripHost.isEmpty()) eng.startNtrip();
    }

    // ---------------- Ukur ----------------
    private void tabSurvey() {
        section("Posisi sekarang (" + eng.proj().name + ")");
        TextView pos = liveText(16, DARK, true);
        live.add(() -> {
            double[] g = eng.currentGrid();
            Nmea.Fix f = eng.nmea.snapshot();
            if (g == null) { pos.setText("Belum ada posisi dari receiver"); return; }
            Engine.Height hh = eng.height(f.lat, f.lon, f.ellH(), f.alt, g[0], g[1]);
            pos.setText(String.format(Locale.US, "N  %.4f\nE  %.4f\nZ  %.4f  (%s%s)\n%s  %s",
                    g[0], g[1], g[2], hh.src, Double.isNaN(hh.geoidN) ? "" : String.format(Locale.US, ", N geoid %.3f", hh.geoidN),
                    Geo.dms(f.lat), Geo.dms(f.lon)));
        });
        section("Rekam titik");
        EditText name = edit("Nama titik", eng.nextName(), TXT);
        EditText code = edit("Kode / deskripsi", "", TXT);
        EditText ant = edit("Tinggi antena vertikal ke ARP (m)", String.format(Locale.US, "%.3f", eng.s.antHeight), NUM);
        text(String.format(Locale.US, "Syarat: %s, %d epoch, HRMS ≤ %.3f, VRMS ≤ %.3f, PDOP ≤ %.1f, sat ≥ %d",
                eng.s.lim.fixedOnly ? "Fixed" : "Fixed/Float", eng.s.lim.epochs, eng.s.lim.maxHrms, eng.s.lim.maxVrms,
                eng.s.lim.maxPdop, eng.s.lim.minSats), 12, Color.GRAY, false);
        TextView rec = liveText(15, ORANGE, true);
        live.add(() -> rec.setText(eng.recording() ? "● " + eng.recordState() : eng.recordState()));
        TextView last = liveText(14, DARK, true);
        button("REKAM TITIK", GREEN, v -> {
            String n = name.getText().toString().trim();
            if (n.isEmpty()) { toast("Nama titik kosong"); return; }
            if (eng.nameExists(n)) { toast("Nama " + n + " sudah dipakai"); return; }
            if (eng.s.jobId.isEmpty()) toast("Belum pilih pekerjaan: titik disimpan di HP saja");
            eng.s.antHeight = num(ant, eng.s.antHeight); eng.save();
            eng.startRecord(n, code.getText().toString().trim(), "survey", null, (p, err) -> runOnUiThread(() -> {
                last.setText(String.format(Locale.US, "%s tersimpan\nN %.4f  E %.4f  Z %.4f\nsebaran N %.3f E %.3f H %.3f m · %d epoch",
                        p.optString("name"), p.optDouble("n"), p.optDouble("e"), p.optDouble("z"),
                        p.optDouble("sd_n"), p.optDouble("sd_e"), p.optDouble("sd_h"), p.optInt("epochs")));
                name.setText(eng.nextName());
            }));
        });
        button("Batal", RED, v -> eng.cancelRecord());
    }

    // ---------------- Stakeout ----------------
    private void tabStakeout() {
        section("Stakeout desain dari server");
        List<JSONObject> pts = eng.designPoints();
        List<JSONObject> lines = eng.designLines();
        text(pts.size() + " titik desain · " + lines.size() + " garis desain di pekerjaan ini", 12, Color.GRAY, false);
        button("Unduh ulang desain dari server", BLUE, v -> background("Mengunduh desain…", () -> { eng.refreshDesign(); return null; }, r -> show(2)));
        CheckBox lineMode = check("Mode garis (as jalan / batas)", stakeLineMode);
        lineMode.setOnCheckedChangeListener((b, c) -> { stakeLineMode = c; show(2); });

        final Spinner sp = new Spinner(this);
        List<String> names = new ArrayList<>();
        if (stakeLineMode) for (JSONObject l : lines) names.add(l.optString("name"));
        else for (JSONObject p : pts) names.add(p.optString("name") + (p.optString("code").isEmpty() ? "" : "  · " + p.optString("code")));
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, names));
        content.addView(sp);
        String cur = stakeLineMode ? stakeLine : stakeTarget;
        for (int i = 0; i < names.size() && cur != null; i++) {
            String nm = stakeLineMode ? lines.get(i).optString("name") : pts.get(i).optString("name");
            if (nm.equals(cur)) sp.setSelection(i);
        }
        sp.setOnItemSelectedListener(new android.widget.AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(android.widget.AdapterView<?> a, View v, int i, long id) {
                if (stakeLineMode) stakeLine = lines.get(i).optString("name"); else stakeTarget = pts.get(i).optString("name");
            }
            @Override public void onNothingSelected(android.widget.AdapterView<?> a) {}
        });
        if (!stakeLineMode) {
            button("Pilih titik desain terdekat", BLUE, v -> {
                double[] g = eng.currentGrid();
                if (g == null || pts.isEmpty()) return;
                int best = 0; double bd = Double.MAX_VALUE;
                for (int i = 0; i < pts.size(); i++) {
                    double d = Math.hypot(pts.get(i).optDouble("n") - g[0], pts.get(i).optDouble("e") - g[1]);
                    if (d < bd) { bd = d; best = i; }
                }
                sp.setSelection(best);
                stakeTarget = pts.get(best).optString("name");
            });
        }
        TextView nav = liveText(22, DARK, true);
        live.add(() -> {
            double[] g = eng.currentGrid();
            if (g == null) { nav.setText("Belum ada posisi"); nav.setTextColor(DARK); return; }
            if (stakeLineMode) {
                JSONObject l = null;
                for (JSONObject x : lines) if (x.optString("name").equals(stakeLine)) l = x;
                if (l == null) { nav.setText("Pilih garis"); return; }
                JSONArray vs = l.optJSONArray("vertices");
                if (vs == null || vs.length() < 2) { nav.setText("Garis kosong"); return; }
                double[][] arr = new double[vs.length()][];
                for (int i = 0; i < vs.length(); i++) {
                    JSONArray q = vs.optJSONArray(i);
                    arr[i] = q.length() > 2 && !q.isNull(2) ? new double[]{q.optDouble(0), q.optDouble(1), q.optDouble(2)} : new double[]{q.optDouble(0), q.optDouble(1)};
                }
                double[] so = Geo.stationOffset(arr, g[0], g[1]);
                boolean onLine = Math.abs(so[1]) <= eng.s.stakeTol;
                String dz = Double.isNaN(so[3]) ? "" : String.format(Locale.US, "\n%s %.3f m", g[2] - so[3] >= 0 ? "Gali" : "Timbun", Math.abs(g[2] - so[3]));
                nav.setText(String.format(Locale.US, "STA %.3f\n%s %.3f m%s%s", so[0], so[1] >= 0 ? "Kanan" : "Kiri", Math.abs(so[1]), dz, onLine ? "\n✓ DI GARIS" : ""));
                nav.setTextColor(onLine ? GREEN : DARK);
            } else {
                JSONObject t = stakeTarget == null ? null : eng.findDesign(stakeTarget);
                if (t == null) { nav.setText("Pilih titik desain"); return; }
                double dn = t.optDouble("n") - g[0], de = t.optDouble("e") - g[1];
                double[] inv = Geo.inverse(g[0], g[1], t.optDouble("n"), t.optDouble("e"));
                boolean arrived = inv[1] <= eng.s.stakeTol;
                String dz = t.isNull("z") || !t.has("z") ? "" : String.format(Locale.US, "\n%s %.3f m", g[2] - t.optDouble("z") >= 0 ? "Gali" : "Timbun", Math.abs(g[2] - t.optDouble("z")));
                nav.setText(String.format(Locale.US, "%s\n%s %.3f m\n%s %.3f m\nJarak %.3f m · Az %s%s%s",
                        stakeTarget, dn >= 0 ? "Utara" : "Selatan", Math.abs(dn), de >= 0 ? "Timur" : "Barat", Math.abs(de),
                        inv[1], Geo.dms(inv[0]), dz, arrived ? "\n✓ DI POSISI" : ""));
                nav.setTextColor(arrived ? GREEN : DARK);
            }
        });
        TextView rec = liveText(14, ORANGE, true);
        live.add(() -> rec.setText(eng.recording() ? "● " + eng.recordState() : ""));
        button("Rekam hasil stakeout", GREEN, v -> {
            String target = stakeLineMode ? null : stakeTarget;
            String n = (target == null ? (stakeLine == null ? "STK" : stakeLine) : target) + "_stk";
            int k = 1;
            String nn = n;
            while (eng.nameExists(nn)) nn = n + (++k);
            final String fname = nn;
            eng.startRecord(fname, stakeLineMode && stakeLine != null ? "garis " + stakeLine : "", "stakeout", target,
                    (p, err) -> runOnUiThread(() -> toast(fname + " tersimpan" + (p.has("dn") && !p.isNull("dn") ?
                            String.format(Locale.US, " · dN %.3f dE %.3f", p.optDouble("dn"), p.optDouble("de")) : ""))));
        });
        button("Batal rekam", RED, v -> eng.cancelRecord());
    }

    // ---------------- Data ----------------
    private void tabData() {
        section("Titik di HP (" + (eng.s.jobName.isEmpty() ? "tanpa pekerjaan" : eng.s.jobName) + ")");
        TextView pend = liveText(13, DARK, false);
        live.add(() -> pend.setText(eng.pendingCount() + " titik menunggu upload · " + eng.syncState()));
        button("Sinkron sekarang", BLUE, v -> background("Sinkron…", () -> { eng.flushQueue(); eng.refreshDesign(); return null; }, r -> show(3)));
        button("Simpan CSV ke HP", BLUE, v -> {
            Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("text/csv");
            i.putExtra(Intent.EXTRA_TITLE, (eng.s.jobName.isEmpty() ? "titik" : eng.s.jobName) + ".csv");
            pendingFile = eng.csv().getBytes(StandardCharsets.UTF_8);
            startActivityForResult(i, REQ_SAVE_CSV);
        });
        JSONArray a = eng.localPoints();
        for (int i = a.length() - 1; i >= 0 && i >= a.length() - 200; i--) {
            JSONObject p = a.optJSONObject(i);
            text(String.format(Locale.US, "%s %s  %s\nN %.3f E %.3f Z %.3f · %s · %d ep",
                    p.optBoolean("synced") ? "✓" : "↑", p.optString("name"), p.optString("code"),
                    p.optDouble("n"), p.optDouble("e"), p.optDouble("z"), Nmea.qualityLabel(p.optInt("solution")), p.optInt("epochs")),
                    13, p.optBoolean("synced") ? DARK : ORANGE, false).setTypeface(Typeface.MONOSPACE);
        }
        section("File dari drafter");
        List<JSONObject> fs = eng.files();
        if (fs.isEmpty()) text("Belum ada file (tekan Sinkron sekarang)", 12, Color.GRAY, false);
        for (JSONObject f : fs) {
            Button b = button(f.optString("file_name") + "  (" + (f.optInt("size") / 1024) + " KB)", Color.rgb(0x60, 0x6A, 0x78), null);
            b.setOnClickListener(v -> background("Mengunduh " + f.optString("file_name") + "…",
                    () -> eng.api().callObject("get_file", ServerApi.p("p_id", f.optString("id"))), r -> {
                        JSONObject o = (JSONObject) r;
                        pendingFile = Base64.decode(o.optString("content_b64"), Base64.DEFAULT);
                        Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                        i.addCategory(Intent.CATEGORY_OPENABLE);
                        i.setType(o.optString("mime", "application/octet-stream"));
                        i.putExtra(Intent.EXTRA_TITLE, o.optString("file_name"));
                        startActivityForResult(i, REQ_SAVE_FILE);
                    }));
        }
    }

    @Override protected void onActivityResult(int req, int res, Intent data) {
        super.onActivityResult(req, res, data);
        if (req == REQ_OPEN_GEOID && res == RESULT_OK && data != null && data.getData() != null) {
            final Uri u = data.getData();
            String nm = "geoid_" + System.currentTimeMillis() + ".gtx";
            try (android.database.Cursor c = getContentResolver().query(u, null, null, null, null)) {
                if (c != null && c.moveToFirst()) {
                    int idx = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME);
                    if (idx >= 0) nm = c.getString(idx);
                }
            } catch (Exception ignored) {}
            final String name = nm;
            background("Membaca " + name + "…", () -> {
                try (java.io.InputStream in = getContentResolver().openInputStream(u)) {
                    if (in == null) throw new java.io.IOException("file tidak bisa dibuka");
                    return eng.importGeoid(name, Geoid.readAll(in));
                }
            }, r -> {
                eng.s.geoidFile = name; eng.s.heightMode = Engine.H_GEOID; eng.save();
                toast("Geoid terpasang: " + r);
                show(4);
            });
            return;
        }
        if ((req == REQ_SAVE_CSV || req == REQ_SAVE_FILE) && res == RESULT_OK && data != null && pendingFile != null) {
            Uri u = data.getData();
            try (OutputStream o = getContentResolver().openOutputStream(u)) {
                if (o == null) throw new java.io.IOException("tidak bisa menulis");
                o.write(pendingFile);
                toast("Tersimpan");
            } catch (Exception e) {
                toast("Gagal menyimpan: " + e.getMessage());
            }
            pendingFile = null;
        }
    }

    // ---------------- Setelan ----------------
    private void tabSettings() {
        section("Akun rover");
        EditText token = edit("Token rover (dari drafter, mis. RV-…)", eng.s.token, TXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        TextView who = text(eng.s.roverName.isEmpty() ? "Belum dicek" : "Masuk sebagai: " + eng.s.roverName, 13, DARK, true);
        button("Cek token", BLUE, v -> {
            eng.s.token = token.getText().toString().trim(); eng.save();
            background("Mengecek…", () -> eng.api().callObject("whoami", null), r -> {
                JSONObject o = (JSONObject) r;
                if (!"rover".equals(o.optString("role"))) { toast("Token ini bukan akun rover"); return; }
                eng.s.roverName = o.optString("name"); eng.save();
                who.setText("Masuk sebagai: " + eng.s.roverName);
            });
        });

        section("Pekerjaan");
        TextView job = text(eng.s.jobName.isEmpty() ? "Belum dipilih" : eng.s.jobName + " · " + eng.proj().name, 14, DARK, true);
        button("Pilih pekerjaan dari server", GREEN, v -> background("Memuat pekerjaan…", () -> eng.api().callArray("list_jobs", null), r -> {
            JSONArray js = (JSONArray) r;
            if (js.length() == 0) { toast("Belum ada pekerjaan. Drafter perlu membuatnya dulu."); return; }
            String[] items = new String[js.length()];
            for (int i = 0; i < js.length(); i++) items[i] = js.optJSONObject(i).optString("name");
            new AlertDialog.Builder(this).setTitle("Pekerjaan").setItems(items, (d, w) -> {
                JSONObject j = js.optJSONObject(w);
                JSONObject coord = j.optJSONObject("coord");
                eng.selectJob(j.optString("id"), j.optString("name"), coord == null ? "{}" : coord.toString());
                job.setText(eng.s.jobName + " · " + eng.proj().name);
                background(null, () -> { eng.refreshDesign(); return null; }, x -> toast("Desain pekerjaan terunduh"));
            }).show();
        }));

        section("Syarat rekam titik");
        CheckBox fixed = check("Hanya solusi Fixed", eng.s.lim.fixedOnly);
        EditText ep = edit("Jumlah epoch dirata-rata", String.valueOf(eng.s.lim.epochs), INT);
        EditText hr = edit("HRMS maks (m)", String.valueOf(eng.s.lim.maxHrms), NUM);
        EditText vr = edit("VRMS maks (m)", String.valueOf(eng.s.lim.maxVrms), NUM);
        EditText pd = edit("PDOP maks", String.valueOf(eng.s.lim.maxPdop), NUM);
        EditText ms = edit("Satelit minimum", String.valueOf(eng.s.lim.minSats), INT);
        EditText age = edit("Umur koreksi maks (s)", String.valueOf(eng.s.lim.maxAge), NUM);
        CheckBox gst = check("Tolak bila receiver tidak mengirim GST (ketelitian)", eng.s.lim.requireGst);

        section("Antena & tinggi");
        EditText ant = edit("Tinggi antena vertikal ke ARP (m)", String.valueOf(eng.s.antHeight), NUM);
        EditText pco = edit("Offset ARP ke pusat fase L1 (m, dari tabel antena; 0 bila receiver sudah memperhitungkannya)", String.valueOf(eng.s.antPco), NUM);
        text("Pastikan tinggi antena di receiver sendiri diisi 0 agar tidak dikurangi dua kali.", 12, ORANGE, false);

        section("Tinggi & geoid");
        Engine.HeightCfg hc = eng.heightCfg();
        TextView hst = liveText(13, DARK, false);
        live.add(() -> hst.setText(eng.heightStatus()));
        if (hc.fromJob) text("Pekerjaan ini sudah mengatur tinggi dan geoid dari drafter; setelan di bawah hanya dipakai di luar pekerjaan.", 12, BLUE, false);
        text("Sumber tinggi", 12, Color.GRAY, false);
        final Spinner hmode = new Spinner(this);
        hmode.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, java.util.Arrays.asList(Engine.HEIGHT_LABELS)));
        hmode.setSelection(eng.s.heightMode);
        content.addView(hmode);
        text("File geoid", 12, Color.GRAY, false);
        final List<String> gfiles = new ArrayList<>();
        gfiles.add("EGM96 bawaan (wilayah Indonesia)");
        gfiles.addAll(eng.geoidFiles());
        final Spinner gsel = new Spinner(this);
        gsel.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, gfiles));
        int gi = eng.s.geoidFile.isEmpty() ? 0 : gfiles.indexOf(eng.s.geoidFile);
        gsel.setSelection(Math.max(0, gi));
        content.addView(gsel);
        text("Mode interpolasi", 12, Color.GRAY, false);
        final Spinner interp = new Spinner(this);
        interp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, java.util.Arrays.asList(Engine.INTERP_LABELS)));
        interp.setSelection(eng.s.geoidInterp);
        content.addView(interp);
        Runnable saveHeight = () -> {
            eng.s.heightMode = hmode.getSelectedItemPosition();
            int k = gsel.getSelectedItemPosition();
            eng.s.geoidFile = k <= 0 ? "" : gfiles.get(k);
            eng.s.geoidInterp = interp.getSelectedItemPosition();
            eng.save();
        };
        button("Impor file geoid dari HP (.ggf / .gtx / .txt)", BLUE, v -> {
            saveHeight.run();
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            startActivityForResult(i, REQ_OPEN_GEOID);
        });
        button("Ambil file geoid dari server", BLUE, v -> {
            saveHeight.run();
            final List<JSONObject> cand = new ArrayList<>();
            for (JSONObject f : eng.files()) {
                String n = f.optString("file_name").toLowerCase(Locale.ROOT);
                if (n.endsWith(".ggf") || n.endsWith(".gtx") || n.endsWith(".txt") || n.endsWith(".asc") || n.endsWith(".csv")) cand.add(f);
            }
            if (cand.isEmpty()) { toast("Belum ada file geoid di pekerjaan ini (drafter unggah lewat tab File)"); return; }
            String[] items = new String[cand.size()];
            for (int i = 0; i < cand.size(); i++) items[i] = cand.get(i).optString("file_name") + "  (" + cand.get(i).optInt("size") / 1024 + " KB)";
            new AlertDialog.Builder(this).setTitle("File geoid di server").setItems(items, (d, w) -> {
                JSONObject f = cand.get(w);
                background("Mengunduh " + f.optString("file_name") + "…", () -> { eng.downloadGeoid(f.optString("id"), f.optString("file_name")); return null; }, r -> {
                    eng.s.geoidFile = f.optString("file_name"); eng.s.heightMode = Engine.H_GEOID; eng.save();
                    toast("Geoid terpasang: " + f.optString("file_name"));
                    show(4);
                });
            }).show();
        });
        EditText tol = edit("Toleransi stakeout (m)", String.valueOf(eng.s.stakeTol), NUM);
        EditText url = edit("Alamat server", eng.s.serverUrl, TXT | InputType.TYPE_TEXT_VARIATION_URI);

        button("Simpan setelan", GREEN, v -> {
            eng.s.token = token.getText().toString().trim();
            eng.s.lim.fixedOnly = fixed.isChecked();
            eng.s.lim.epochs = Math.max(1, inum(ep, 5));
            eng.s.lim.maxHrms = num(hr, 0.03);
            eng.s.lim.maxVrms = num(vr, 0.05);
            eng.s.lim.maxPdop = num(pd, 4);
            eng.s.lim.minSats = inum(ms, 7);
            eng.s.lim.maxAge = num(age, 10);
            eng.s.lim.requireGst = gst.isChecked();
            eng.s.antHeight = num(ant, 1.8);
            eng.s.antPco = num(pco, 0);
            saveHeight.run();
            eng.s.stakeTol = num(tol, 0.02);
            String u = url.getText().toString().trim();
            eng.s.serverUrl = u.isEmpty() ? Defaults.SERVER_URL : u;
            eng.save();
            toast("Setelan disimpan");
        });
        button("Matikan layanan latar belakang", Color.GRAY, v -> {
            eng.disconnectReceiver(); eng.stopNtrip(); RoverService.stop(this);
        });
        TextView ver = text("Survey Rover 1.0", 11, Color.GRAY, false);
        ver.setGravity(Gravity.CENTER);
    }
}
