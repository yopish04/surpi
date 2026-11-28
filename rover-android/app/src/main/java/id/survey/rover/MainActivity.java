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
import android.text.TextUtils;
import android.util.Base64;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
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
import id.survey.rover.core.Dxf;
import id.survey.rover.core.Geoid;
import id.survey.rover.core.Helmert2D;
import id.survey.rover.core.Nmea;
import id.survey.rover.core.NtripClient;

/**
 * The rover app, laid out like a field controller: dark title bar with the receiver status,
 * a grid of round icons per tab (Proyek / Perangkat / Survei / Alat), and full-screen map
 * pages for point survey and stakeout. Built in code (no layout files).
 */
public class MainActivity extends Activity {

    enum S {
        MAIN, JOB, POINTS, FILES, ACCOUNT, ABOUT, BASEMAP, CODES,
        CONNECT, NTRIP, GPS, CMD, ANTENNA, RXMODE, RAWLOG, RXCHECK, BRANDS,
        SURVEY, STAKE, STAKE_LINE, STAKE_ROAD, LIMITS, HEIGHT, CALIB,
        COGO
    }

    private static final int REQ_PERM = 1, REQ_SAVE_CSV = 2, REQ_SAVE_FILE = 3, REQ_OPEN_GEOID = 4, REQ_OPEN_DXF = 5, REQ_CAMERA = 6, REQ_PICK_PHOTO = 7;
    static final int TITLE = 0xFF333333, TITLE_TEXT = 0xFFE5E9EC, PAGE = 0xFFF2F3F5, INK = 0xFF323232,
            BLUE = 0xFF436EEE, GREEN = 0xFF1E8E3E, RED = 0xFFD03030, ORANGE = 0xFFE08A00, MUTED = 0xFF70747A, LINE = 0xFFC9CACB;

    Engine eng;
    private final Handler ui = new Handler(Looper.getMainLooper());
    final List<Runnable> live = new ArrayList<>();
    private final ArrayList<S> stack = new ArrayList<>();
    private int tab = 0;

    private TextView titleText, backBtn;
    private StatusView status;
    private FrameLayout body;
    private LinearLayout tabBar;
    LinearLayout content;          // where the form helpers add views
    private SiteMapView map;
    private byte[] pendingFile;
    private String stakeTarget, stakeLine;
    private int cogoTool = 0;
    private JSONObject photoPoint, lastRecorded;

    // ---------------- set-up ----------------
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        eng = Engine.get(this);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 21) getWindow().setStatusBarColor(0xFF222222);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.WHITE);

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackgroundColor(TITLE);
        backBtn = new TextView(this);
        backBtn.setText("‹");
        backBtn.setTextColor(Color.WHITE);
        backBtn.setTextSize(34);
        backBtn.setGravity(Gravity.CENTER);
        backBtn.setOnClickListener(v -> back());
        bar.addView(backBtn, new LinearLayout.LayoutParams(dp(44), -1));
        titleText = new TextView(this);
        titleText.setTextColor(TITLE_TEXT);
        titleText.setTextSize(17);
        titleText.setSingleLine(true);
        titleText.setEllipsize(TextUtils.TruncateAt.END);
        titleText.setPadding(dp(6), 0, dp(4), 0);
        bar.addView(titleText, new LinearLayout.LayoutParams(0, -2, 1));
        status = new StatusView(this, eng);
        status.setOnTouchListener((v, ev) -> {
            if (ev.getAction() == MotionEvent.ACTION_UP) open(status.leftHalf(ev.getX()) ? S.CONNECT : S.GPS);
            return true;
        });
        bar.addView(status, new LinearLayout.LayoutParams(dp(212), -1));
        root.addView(bar, new LinearLayout.LayoutParams(-1, dp(56)));
        View shadow = new View(this);
        shadow.setBackgroundColor(LINE);
        root.addView(shadow, new LinearLayout.LayoutParams(-1, dp(2)));

        body = new FrameLayout(this);
        root.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));

        tabBar = new LinearLayout(this);
        tabBar.setBackgroundColor(TITLE);
        root.addView(tabBar, new LinearLayout.LayoutParams(-1, dp(62)));
        setContentView(root);

        askPermissions();
        stack.add(S.MAIN);
        Intent in = getIntent();
        String start = in == null ? null : in.getStringExtra("screen");
        if (in != null && in.getBooleanExtra("demo", false)) Demo.start(this, eng);   // debug builds only
        if (in != null && Demo.allowed(this)) {
            tab = Math.max(0, Math.min(3, in.getIntExtra("tab", 0)));
            stakeTarget = in.getStringExtra("target");
            stakeLine = in.getStringExtra("line");
            cogoTool = Math.max(0, Math.min(CogoPages.NAMES.length - 1, in.getIntExtra("tool", 0)));
            String tcp = in.getStringExtra("tcp");
            if (tcp != null) {      // emulator test against a virtual u-blox receiver on the build machine
                eng.s.rxProfile = 1; eng.s.rxPort = 0;
                eng.connectReceiver("tcp:" + tcp, tcp);
            }
        }
        render();
        if (start != null && Demo.allowed(this)) {
            try { open(S.valueOf(start)); } catch (IllegalArgumentException ignored) {}
            if (in.getBooleanExtra("rxdemo", false)) {
                ui.postDelayed(() -> background(null, () -> {
                    String e = eng.applyBaseSurveyIn();
                    eng.s.nsHost = in.getStringExtra("tcp").split(":")[0]; eng.s.nsPort = 2102; eng.s.nsMount = "UJI"; eng.s.nsPass = "rahasia"; eng.s.nsRev2 = false;
                    eng.startNtripServer();
                    return e;
                }, r -> { if (r != null) toast((String) r); }), 6000);
                ui.postDelayed(() -> {
                    if (rxStatusView != null && rxStatusView.getParent() != null && content.getParent() instanceof ScrollView)
                        ((ScrollView) content.getParent()).scrollTo(0, Math.max(0, rxStatusView.getTop() - dp(260)));
                }, in.getIntExtra("scrollms", 25000));
            }
        } else if (eng.s.token.isEmpty()) open(S.ACCOUNT);
        ui.post(tick);
    }

    @Override protected void onDestroy() { ui.removeCallbacks(tick); super.onDestroy(); }

    @Override public void onBackPressed() {
        if (stack.size() > 1) back(); else super.onBackPressed();
    }

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            status.invalidate();
            for (Runnable r : live) r.run();
            ui.postDelayed(this, 500);
        }
    };

    private void askPermissions() {
        List<String> need = new ArrayList<>();
        if (Build.VERSION.SDK_INT >= 31 && checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) need.add(Manifest.permission.BLUETOOTH_CONNECT);
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) need.add(Manifest.permission.POST_NOTIFICATIONS);
        if (!need.isEmpty()) requestPermissions(need.toArray(new String[0]), REQ_PERM);
    }

    private boolean btAllowed() {
        return Build.VERSION.SDK_INT < 31 || checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED;
    }

    // ---------------- navigation ----------------
    void open(S s) { stack.add(s); render(); }
    private void back() { if (stack.size() > 1) { stack.remove(stack.size() - 1); render(); } }
    private S screen() { return stack.get(stack.size() - 1); }

    private static String titleOf(S s) {
        switch (s) {
            case JOB: return "Pekerjaan";
            case POINTS: return "Titik Ukur";
            case FILES: return "File dari Drafter";
            case ACCOUNT: return "Akun Rover";
            case ABOUT: return "Tentang";
            case CONNECT: return "Koneksi Receiver";
            case NTRIP: return "CORS / NTRIP";
            case GPS: return "Status GPS";
            case CMD: return "Perintah Receiver";
            case ANTENNA: return "Antena";
            case RXMODE: return "Mode Receiver & Base";
            case RAWLOG: return "Rekam Statik";
            case RXCHECK: return "Cek Data Receiver";
            case BRANDS: return "Panduan Merek Receiver";
            case SURVEY: return "Ukur Titik";
            case STAKE: return "Stakeout Titik";
            case STAKE_LINE: return "Stakeout Garis";
            case LIMITS: return "Syarat Rekam";
            case HEIGHT: return "Tinggi & Geoid";
            case BASEMAP: return "Peta Latar (DXF)";
            case CODES: return "Pustaka Kode";
            case STAKE_ROAD: return "Stakeout Jalan";
            case CALIB: return "Kalibrasi Lokal";
            default: return "";
        }
    }

    void render() {
        live.clear();
        body.removeAllViews();
        map = null;
        S s = screen();
        boolean main = s == S.MAIN;
        backBtn.setVisibility(main ? View.GONE : View.VISIBLE);
        tabBar.setVisibility(main ? View.VISIBLE : View.GONE);
        titleText.setText(main ? (eng.s.jobName.isEmpty() ? "Survey Rover" : eng.s.jobName) : s == S.COGO ? CogoPages.NAMES[cogoTool] : titleOf(s));
        titleText.setTextSize(main ? 16 : 19);
        switch (s) {
            case MAIN: mainMenu(); break;
            case SURVEY: survey(); break;
            case STAKE: stake(false); break;
            case STAKE_LINE: stake(true); break;
            case STAKE_ROAD: stakeRoad(); break;
            default: form(s); break;
        }
    }

    // ---------------- main menu: icon grid + bottom tabs ----------------
    private static final class Item {
        final String label; final Icons.G g; final int[] color; final Runnable go;
        Item(String l, Icons.G g, int[] c, Runnable go) { label = l; this.g = g; color = c; this.go = go; }
    }

    private List<Item> items(int t) {
        List<Item> l = new ArrayList<>();
        switch (t) {
            case 0:
                l.add(new Item("Pekerjaan", Icons.G.FOLDER, Icons.ORANGE, () -> open(S.JOB)));
                l.add(new Item("Kalibrasi Lokal", Icons.G.CALIB, Icons.BLUE, () -> open(S.CALIB)));
                l.add(new Item("Titik Ukur", Icons.G.POINTS, Icons.BLUE, () -> open(S.POINTS)));
                l.add(new Item("Peta Latar (DXF)", Icons.G.LAYERS, Icons.BLUE, () -> open(S.BASEMAP)));
                l.add(new Item("Pustaka Kode", Icons.G.TAG, Icons.BLUE, () -> open(S.CODES)));
                l.add(new Item("Ekspor Data", Icons.G.EXPORT, Icons.BLUE, this::exportMenu));
                l.add(new Item("File dari Drafter", Icons.G.FILE, Icons.BLUE, () -> open(S.FILES)));
                l.add(new Item("Sinkron Sekarang", Icons.G.SYNC, Icons.BLUE, this::syncNow));
                l.add(new Item("Akun Rover", Icons.G.KEY, Icons.BLUE, () -> open(S.ACCOUNT)));
                l.add(new Item("Tentang", Icons.G.INFO, Icons.GRAY, () -> open(S.ABOUT)));
                break;
            case 1:
                l.add(new Item("Koneksi Receiver", Icons.G.RECEIVER, Icons.GRAY, () -> open(S.CONNECT)));
                l.add(new Item("CORS / NTRIP", Icons.G.NTRIP, Icons.BLUE, () -> open(S.NTRIP)));
                l.add(new Item("Status GPS", Icons.G.SAT, Icons.BLUE, () -> open(S.GPS)));
                l.add(new Item("Cek Data Receiver", Icons.G.CHECKLIST, Icons.GREEN, () -> open(S.RXCHECK)));
                l.add(new Item("Panduan Merek", Icons.G.INFO, Icons.BLUE, () -> open(S.BRANDS)));
                l.add(new Item("Perintah Receiver", Icons.G.CMD, Icons.BLUE, () -> open(S.CMD)));
                l.add(new Item("Antena", Icons.G.ANTENNA, Icons.BLUE, () -> open(S.ANTENNA)));
                l.add(new Item("Mode Receiver & Base", Icons.G.TRIPOD, Icons.ORANGE, () -> open(S.RXMODE)));
                l.add(new Item("Rekam Statik", Icons.G.DISK, Icons.BLUE, () -> open(S.RAWLOG)));
                break;
            case 2:
                l.add(new Item("Ukur Titik", Icons.G.PIN, Icons.BLUE, () -> open(S.SURVEY)));
                l.add(new Item("Stakeout Titik", Icons.G.STAKE, Icons.BLUE, () -> open(S.STAKE)));
                l.add(new Item("Stakeout Garis", Icons.G.LINE, Icons.BLUE, () -> open(S.STAKE_LINE)));
                l.add(new Item("Stakeout Jalan", Icons.G.ROAD, Icons.BLUE, () -> open(S.STAKE_ROAD)));
                l.add(new Item("Syarat Rekam", Icons.G.CHECKLIST, Icons.BLUE, () -> open(S.LIMITS)));
                l.add(new Item("Tinggi & Geoid", Icons.G.GEOID, Icons.BLUE, () -> open(S.HEIGHT)));
                l.add(new Item("Kalibrasi Lokal", Icons.G.CALIB, Icons.BLUE, () -> open(S.CALIB)));
                break;
            default:
                for (int k = 0; k < CogoPages.NAMES.length; k++) {
                    final int tool = k;
                    l.add(new Item(CogoPages.NAMES[k], CogoPages.GLYPHS[k], k == 0 ? Icons.GRAY : Icons.BLUE, () -> { cogoTool = tool; open(S.COGO); }));
                }
                break;
        }
        return l;
    }

    private void mainMenu() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.WHITE);
        LinearLayout grid = new LinearLayout(this);
        grid.setOrientation(LinearLayout.VERTICAL);
        grid.setPadding(dp(6), dp(14), dp(6), dp(14));
        sv.addView(grid);
        body.addView(sv, new FrameLayout.LayoutParams(-1, -1));
        int cols = getResources().getDisplayMetrics().widthPixels / getResources().getDisplayMetrics().density > 600 ? 5 : 3;
        List<Item> its = items(tab);
        LinearLayout row = null;
        for (int i = 0; i < its.size(); i++) {
            if (i % cols == 0) {
                row = new LinearLayout(this);
                row.setOrientation(LinearLayout.HORIZONTAL);
                grid.addView(row, new LinearLayout.LayoutParams(-1, -2));
            }
            final Item it = its.get(i);
            LinearLayout cell = new LinearLayout(this);
            cell.setOrientation(LinearLayout.VERTICAL);
            cell.setGravity(Gravity.CENTER_HORIZONTAL);
            cell.setPadding(dp(4), dp(10), dp(4), dp(12));
            cell.setOnClickListener(v -> it.go.run());
            ImageView iv = new ImageView(this);
            iv.setImageDrawable(Icons.badge(it.g, it.color));
            cell.addView(iv, new LinearLayout.LayoutParams(dp(62), dp(62)));
            TextView tv = new TextView(this);
            tv.setText(it.label);
            tv.setTextColor(INK);
            tv.setTextSize(13.5f);
            tv.setGravity(Gravity.CENTER);
            tv.setMaxLines(2);
            tv.setPadding(0, dp(8), 0, 0);
            cell.addView(tv, new LinearLayout.LayoutParams(-1, -2));
            row.addView(cell, new LinearLayout.LayoutParams(0, -2, 1));
        }
        if (row != null) for (int k = its.size() % cols; k != 0 && k < cols; k++) row.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        buildTabs();
    }

    private void buildTabs() {
        tabBar.removeAllViews();
        String[] names = {"Proyek", "Perangkat", "Survei", "Alat"};
        Icons.G[] gl = {Icons.G.PROJECT_TAB, Icons.G.DEVICE_TAB, Icons.G.SURVEY_TAB, Icons.G.TOOLS_TAB};
        for (int i = 0; i < names.length; i++) {
            final int t = i;
            int col = t == tab ? 0xFF4F8AFF : Color.WHITE;
            LinearLayout cell = new LinearLayout(this);
            cell.setOrientation(LinearLayout.VERTICAL);
            cell.setGravity(Gravity.CENTER);
            cell.setOnClickListener(v -> { tab = t; render(); });
            ImageView iv = new ImageView(this);
            iv.setImageDrawable(Icons.glyph(gl[i], col));
            cell.addView(iv, new LinearLayout.LayoutParams(dp(24), dp(24)));
            TextView tv = new TextView(this);
            tv.setText(names[i]);
            tv.setTextColor(col);
            tv.setTextSize(12.5f);
            tv.setGravity(Gravity.CENTER);
            tv.setPadding(0, dp(3), 0, 0);
            cell.addView(tv);
            tabBar.addView(cell, new LinearLayout.LayoutParams(0, -1, 1));
        }
    }

    // ---------------- small helpers ----------------
    int dp(float v) { return (int) (v * getResources().getDisplayMetrics().density + 0.5f); }

    TextView text(String s, float size, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s); t.setTextSize(size); t.setTextColor(color);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(3), 0, dp(3));
        content.addView(t);
        return t;
    }

    TextView section(String s) {
        TextView t = text(s, 13, MUTED, false);
        t.setPadding(0, dp(16), 0, dp(4));
        return t;
    }

    TextView liveText(float size, int color, boolean mono) {
        TextView t = text("", size, color, false);
        if (mono) t.setTypeface(Typeface.MONOSPACE);
        return t;
    }

    EditText edit(String label, String value, int type) {
        text(label, 12, MUTED, false);
        EditText e = new EditText(this);
        e.setText(value);
        e.setInputType(type);
        e.setTextColor(INK);
        e.setSingleLine(type != (InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE));
        content.addView(e);
        return e;
    }

    static final int NUM = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED;
    static final int INT = InputType.TYPE_CLASS_NUMBER;
    static final int TXT = InputType.TYPE_CLASS_TEXT;

    Button styled(String label, int color) {
        Button b = new Button(this);
        b.setText(label);
        b.setAllCaps(false);
        b.setTextSize(15);
        b.setTextColor(Color.WHITE);
        b.setBackgroundColor(color);
        return b;
    }

    Button button(String label, int color, View.OnClickListener l) {
        Button b = styled(label, color);
        b.setOnClickListener(l);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, dp(46));
        lp.setMargins(0, dp(6), 0, dp(6));
        content.addView(b, lp);
        return b;
    }

    CheckBox check(String label, boolean v) {
        CheckBox c = new CheckBox(this);
        c.setText(label); c.setChecked(v); c.setTextColor(INK);
        content.addView(c);
        return c;
    }

    void valueRow(String label, String value) {
        LinearLayout r = new LinearLayout(this);
        r.setPadding(0, dp(7), 0, dp(7));
        TextView a = new TextView(this); a.setText(label); a.setTextColor(MUTED); a.setTextSize(14);
        TextView b = new TextView(this); b.setText(value); b.setTextColor(INK); b.setTextSize(15); b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setGravity(Gravity.END);
        r.addView(a, new LinearLayout.LayoutParams(0, -2, 1));
        r.addView(b, new LinearLayout.LayoutParams(0, -2, 1.3f));
        content.addView(r);
        View l = new View(this); l.setBackgroundColor(0xFFE6E8EB);
        content.addView(l, new LinearLayout.LayoutParams(-1, 1));
    }

    static double num(EditText e, double dflt) {
        try { return Double.parseDouble(e.getText().toString().trim().replace(',', '.')); } catch (Exception x) { return dflt; }
    }

    static int inum(EditText e, int dflt) {
        try { return Integer.parseInt(e.getText().toString().trim()); } catch (Exception x) { return dflt; }
    }

    void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_LONG).show(); }

    interface Work { Object run() throws Exception; }
    interface Done { void ok(Object result); }

    void background(String busy, Work w, Done d) {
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

    static String f3(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.3f", v); }
    static String f1(double v) { return Double.isNaN(v) ? "-" : String.format(Locale.US, "%.1f", v); }

    // ---------------- form pages ----------------
    private void form(S s) {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.WHITE);
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(16), dp(6), dp(16), dp(28));
        sv.addView(content);
        body.addView(sv, new FrameLayout.LayoutParams(-1, -1));
        switch (s) {
            case JOB: pageJob(); break;
            case POINTS: pagePoints(); break;
            case FILES: pageFiles(); break;
            case ACCOUNT: pageAccount(); break;
            case ABOUT: pageAbout(); break;
            case CONNECT: pageConnect(); break;
            case NTRIP: pageNtrip(); break;
            case GPS: pageGps(); break;
            case CMD: pageCmd(); break;
            case ANTENNA: pageAntenna(); break;
            case RXMODE: pageRxMode(); break;
            case RAWLOG: pageRawLog(); break;
            case RXCHECK: pageRxCheck(); break;
            case BRANDS: pageBrands(); break;
            case LIMITS: pageLimits(); break;
            case HEIGHT: pageHeight(); break;
            case CALIB: pageCalib(); break;
            case BASEMAP: pageBasemap(); break;
            case CODES: pageCodes(); break;
            case COGO: {
                CogoPages cp = new CogoPages(this);
                cp.show(cogoTool);
                if (Demo.allowed(this) && getIntent() != null && getIntent().getBooleanExtra("cogodemo", false)) {
                    final int t = cogoTool;
                    ui.postDelayed(() -> cp.demo(t), 1500);
                }
                break;
            }
            default: break;
        }
    }

    // ---- Proyek ----
    private void pageJob() {
        section("Pekerjaan aktif");
        TextView job = text(eng.s.jobName.isEmpty() ? "Belum dipilih" : eng.s.jobName, 17, INK, true);
        TextView cs = text(eng.proj().name + "  ·  " + eng.designPoints().size() + " titik desain, " + eng.designLines().size() + " garis", 13, MUTED, false);
        button("Pilih pekerjaan dari server", GREEN, v -> background("Memuat pekerjaan…", () -> eng.api().callArray("list_jobs", null), r -> {
            JSONArray js = (JSONArray) r;
            if (js.length() == 0) { toast("Belum ada pekerjaan. Drafter perlu membuatnya dulu."); return; }
            String[] names = new String[js.length()];
            for (int i = 0; i < js.length(); i++) names[i] = js.optJSONObject(i).optString("name");
            new AlertDialog.Builder(this).setTitle("Pekerjaan").setItems(names, (d, w) -> {
                JSONObject j = js.optJSONObject(w);
                JSONObject coord = j.optJSONObject("coord");
                eng.selectJob(j.optString("id"), j.optString("name"), coord == null ? "{}" : coord.toString());
                job.setText(eng.s.jobName);
                background(null, () -> { eng.refreshDesign(); return null; }, x -> {
                    cs.setText(eng.proj().name + "  ·  " + eng.designPoints().size() + " titik desain, " + eng.designLines().size() + " garis");
                    toast("Desain pekerjaan terunduh");
                });
            }).show();
        }));
        button("Unduh ulang desain", BLUE, v -> background("Mengunduh desain…", () -> { eng.refreshDesign(); return null; }, x -> render()));
        section("Sistem koordinat & tinggi (diatur drafter)");
        TextView hs = liveText(14, INK, false);
        live.add(() -> hs.setText(eng.proj().name + "\n" + eng.heightStatus()));
    }

    private void pagePoints() {
        TextView pend = liveText(14, INK, false);
        live.add(() -> pend.setText(eng.pendingCount() + " titik menunggu upload · " + eng.syncState()));
        button("Sinkron sekarang", BLUE, v -> syncNow());
        button("Ekspor CSV / DXF / KML", BLUE, v -> exportMenu());
        JSONArray a = eng.localPoints();
        List<Engine.Feature> fs = Engine.features(a);
        if (!fs.isEmpty()) {
            section("Garis & poligon");
            for (Engine.Feature f : fs) text(featureText(f), 14, INK, false);
        }
        section("Titik di HP (" + (eng.s.jobName.isEmpty() ? "tanpa pekerjaan" : eng.s.jobName) + ") · ketuk titik untuk foto");
        if (a.length() == 0) text("Belum ada titik.", 14, MUTED, false);
        for (int i = a.length() - 1; i >= 0 && i >= a.length() - 200; i--) {
            JSONObject p = a.optJSONObject(i);
            int nph = eng.photos(p.optString("uid")).size();
            TextView t = text(String.format(Locale.US, "%s %s  %s%s\nN %.3f  E %.3f  Z %.3f · %s · %d ep",
                    p.optBoolean("synced") ? "✓" : "↑", p.optString("name"), p.optString("code"), nph > 0 ? "  [foto " + nph + "]" : "",
                    p.optDouble("n"), p.optDouble("e"), p.optDouble("z"), p.optString("kind").equals("hitung") ? "hitung" : Nmea.qualityLabel(p.optInt("solution")), p.optInt("epochs")),
                    13, p.optBoolean("synced") ? INK : ORANGE, false);
            t.setTypeface(Typeface.MONOSPACE);
            t.setOnClickListener(v -> photoMenu(p));
        }
    }

    private void pageFiles() {
        button("Muat daftar file", BLUE, v -> background("Memuat…", () -> { eng.refreshDesign(); return null; }, x -> render()));
        List<JSONObject> fs = eng.files();
        if (fs.isEmpty()) text("Belum ada file dari drafter.", 14, MUTED, false);
        for (JSONObject f : fs) {
            Button b = button(f.optString("file_name") + "  (" + (f.optInt("size") / 1024) + " KB)", 0xFF606A78, null);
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

    private void pageAccount() {
        EditText token = edit("Token rover (dari drafter, mis. RV-…)", eng.s.token, TXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        TextView who = text(eng.s.roverName.isEmpty() ? "Belum dicek" : "Masuk sebagai: " + eng.s.roverName, 15, INK, true);
        button("Cek token", BLUE, v -> {
            eng.s.token = token.getText().toString().trim(); eng.save();
            background("Mengecek…", () -> eng.api().callObject("whoami", null), r -> {
                JSONObject o = (JSONObject) r;
                if (!"rover".equals(o.optString("role"))) { toast("Token ini bukan akun rover"); return; }
                eng.s.roverName = o.optString("name"); eng.save();
                who.setText("Masuk sebagai: " + eng.s.roverName);
            });
        });
        EditText url = edit("Alamat server", eng.s.serverUrl, TXT | InputType.TYPE_TEXT_VARIATION_URI);
        button("Simpan", GREEN, v -> {
            eng.s.token = token.getText().toString().trim();
            String u = url.getText().toString().trim();
            eng.s.serverUrl = u.isEmpty() ? Defaults.SERVER_URL : u;
            eng.save();
            toast("Tersimpan");
        });
        TextView sync = liveText(13, MUTED, false);
        live.add(() -> sync.setText(eng.syncState()));
    }

    private void pageAbout() {
        text("Survey Rover 1.1", 18, INK, true);
        text("Rover untuk sistem survei multi-rover: receiver Bluetooth semua merek, koreksi NTRIP, rekam titik dengan rata-rata epoch, stakeout dari desain drafter, geoid, dan sinkron ke server (aman saat offline).", 14, INK, false);
        button("Matikan layanan latar belakang", 0xFF888888, v -> { eng.disconnectReceiver(); eng.stopNtrip(); RoverService.stop(this); });
    }

    // ---- Perangkat ----
    @SuppressLint("MissingPermission")
    private void pageConnect() {
        text("Pasangkan (pair) receiver di Pengaturan Bluetooth HP dulu, lalu pilih di sini. Atur receiver agar mengirim NMEA GGA (wajib), GST, GSA dan GSV 1 Hz di port Bluetooth.", 13, MUTED, false);
        final List<String> macs = new ArrayList<>(), labels = new ArrayList<>();
        if (btAllowed()) {
            BluetoothAdapter ad = BluetoothAdapter.getDefaultAdapter();
            if (ad != null) {
                try {
                    Set<BluetoothDevice> bonded = ad.getBondedDevices();
                    for (BluetoothDevice d : bonded) {
                        macs.add(d.getAddress());
                        labels.add((d.getName() == null ? d.getAddress() : d.getName()) + "  (" + d.getAddress() + ")");
                    }
                } catch (SecurityException ignored) {}
            } else {
                text("HP ini tidak punya Bluetooth.", 14, RED, true);
            }
        } else {
            button("Beri izin Bluetooth", BLUE, v -> askPermissions());
        }
        section("Receiver yang sudah dipasangkan");
        final Spinner sp = new Spinner(this);
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, labels));
        int sel = macs.indexOf(eng.s.btMac);
        if (sel >= 0) sp.setSelection(sel);
        content.addView(sp);
        button("Hubungkan", GREEN, v -> {
            int i = sp.getSelectedItemPosition();
            if (i < 0 || i >= macs.size()) { toast("Belum ada receiver yang dipasangkan"); return; }
            RoverService.start(this);
            String lbl = labels.get(i);
            eng.connectReceiver(macs.get(i), lbl.substring(0, lbl.lastIndexOf("  (")));
        });
        button("Putuskan", RED, v -> eng.disconnectReceiver());
        section("Receiver lewat WiFi / TCP");
        text("Untuk receiver yang memberi NMEA lewat WiFi (TCP), atau server RTKLIB str2str. Isi alamat:port.", 13, MUTED, false);
        EditText tcp = edit("Alamat:port (mis. 192.168.4.1:9000)", eng.s.tcpAddr, TXT | InputType.TYPE_TEXT_VARIATION_URI);
        button("Hubungkan TCP", GREEN, v -> {
            String a = tcp.getText().toString().trim();
            if (!a.matches(".+:\\d+")) { toast("Format alamat:port, mis. 192.168.4.1:9000"); return; }
            eng.s.tcpAddr = a; eng.save();
            RoverService.start(this);
            eng.connectReceiver("tcp:" + a, a);
        });
        section("Status");
        TextView st = liveText(13, INK, true);
        live.add(() -> st.setText(eng.btState() + String.format(Locale.US, "\nMasuk %d B · Keluar %d B\nNMEA OK %d / rusak %d",
                eng.bt.bytesIn(), eng.bt.bytesOut(), eng.nmea.goodCount(), eng.nmea.badCount())));
    }

    private void pageNtrip() {
        text("Akun CORS (InaCORS BIG, CORS BPN, atau base sendiri). Kosongkan bila receiver sudah mendapat koreksi sendiri (radio / modem internal).", 13, MUTED, false);
        EditText host = edit("Alamat caster", eng.s.ntripHost, TXT | InputType.TYPE_TEXT_VARIATION_URI);
        EditText port = edit("Port", String.valueOf(eng.s.ntripPort), INT);
        EditText mount = edit("Mountpoint", eng.s.ntripMount, TXT);
        EditText user = edit("Username", eng.s.ntripUser, TXT);
        EditText pass = edit("Password", eng.s.ntripPass, TXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        CheckBox auto = check("Sambungkan otomatis saat aplikasi dibuka", eng.s.ntripAuto);
        Runnable save = () -> {
            eng.s.ntripHost = host.getText().toString().trim();
            eng.s.ntripPort = inum(port, 2101);
            eng.s.ntripMount = mount.getText().toString().trim();
            eng.s.ntripUser = user.getText().toString().trim();
            eng.s.ntripPass = pass.getText().toString();
            eng.s.ntripAuto = auto.isChecked();
            eng.save();
        };
        button("Ambil daftar mountpoint", BLUE, v -> {
            save.run();
            background("Mengambil sourcetable…", () -> NtripClient.sourceTable(eng.s.ntripHost, eng.s.ntripPort, eng.s.ntripUser, eng.s.ntripPass), r -> {
                @SuppressWarnings("unchecked") List<NtripClient.Mount> ms = (List<NtripClient.Mount>) r;
                if (ms.isEmpty()) { toast("Caster tidak mengirim daftar mountpoint"); return; }
                String[] its = new String[ms.size()];
                for (int i = 0; i < ms.size(); i++) its[i] = ms.get(i).toString();
                new AlertDialog.Builder(this).setTitle("Pilih mountpoint").setItems(its, (d, w) -> { mount.setText(ms.get(w).name); save.run(); }).show();
            });
        });
        button("Mulai NTRIP", GREEN, v -> { save.run(); RoverService.start(this); eng.startNtrip(); });
        button("Hentikan NTRIP", RED, v -> eng.stopNtrip());
        TextView nt = liveText(13, INK, true);
        live.add(() -> {
            long ago = eng.ntrip.lastDataMs() == 0 ? -1 : (System.currentTimeMillis() - eng.ntrip.lastDataMs()) / 1000;
            nt.setText(eng.ntrip.status() + String.format(Locale.US, "\nDiterima %d B%s", eng.ntrip.bytesReceived(), ago < 0 ? "" : " · data terakhir " + ago + " s lalu"));
        });
        if (eng.s.ntripAuto && !eng.ntrip.isRunning() && !eng.s.ntripHost.isEmpty()) eng.startNtrip();
    }

    private void pageGps() {
        TextView t = liveText(15, INK, true);
        live.add(() -> {
            Nmea.Fix f = eng.nmea.snapshot();
            boolean fresh = System.currentTimeMillis() - f.ggaAtMs < 3000;
            t.setText(String.format(Locale.US,
                    "Solusi      %s\nSatelit     %d dipakai / %d terlihat\nPDOP        %s\nHDOP        %s\nVDOP        %s\nHRMS        %s m\nVRMS        %s m\nUmur koreksi %s s\nID base     %s\nLintang     %s\nBujur       %s\nTinggi elip %s m\nUTC         %s",
                    fresh ? Nmea.qualityLabel(f.quality) : "Tidak ada data", f.satsUsed, f.satsInView, f1(f.pdop), f1(f.hdop), f1(f.vdop),
                    f3(f.hrms), f3(f.vrms), f1(f.age), f.baseId.isEmpty() ? "-" : f.baseId,
                    Double.isNaN(f.lat) ? "-" : Geo.dms(f.lat), Double.isNaN(f.lon) ? "-" : Geo.dms(f.lon), f3(f.ellH()), f.utcTime.isEmpty() ? "-" : f.utcTime));
        });
    }

    private void pageCmd() {
        text("Perintah teks yang dikirim ke receiver setiap kali tersambung, satu per baris, sesuai merek (mis. untuk menyalakan output GGA/GST).", 13, MUTED, false);
        EditText init = edit("Perintah awal", eng.s.initCommands, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        init.setMinLines(4);
        button("Simpan & kirim sekarang", BLUE, v -> {
            eng.s.initCommands = init.getText().toString(); eng.save();
            new Thread(eng::sendInitCommands).start();
            toast("Terkirim ke receiver");
        });
    }

    /** Antenna input: how it was measured, the value, the model; shows the ARP and phase-centre heights live. */
    private final class AntForm {
        final Spinner method, model;
        final EditText measured;
        final List<String> names = new ArrayList<>();

        AntForm(String title, int m, double v, String mdl) {
            section(title);
            method = spinner(java.util.Arrays.asList(id.survey.rover.core.Antenna.METHODS), m);
            measured = edit("Tinggi yang diukur (m)", fmt(v), NUM);
            names.add("");
            List<String> labels = new ArrayList<>();
            labels.add("Tanpa model (R, H, L1 = 0)");
            for (JSONObject x : eng.antennaModels()) {
                names.add(x.optString("name"));
                labels.add(x.optString("name") + (x.optBoolean("external") ? "  (antena eksternal)" : "  (antena internal)"));
            }
            text("Model antena", 12, MUTED, false);
            model = spinner(labels, Math.max(0, names.indexOf(mdl)));
            TextView out = liveText(14, BLUE, true);
            live.add(() -> {
                try {
                    double[] h = eng.antennaHeights(m(), num(measured, Double.NaN), model());
                    out.setText(String.format(Locale.US, "Tinggi ARP %.4f m · pusat fase L1 %.4f m", h[0], h[1]));
                    out.setTextColor(BLUE);
                } catch (IllegalArgumentException x) { out.setText(x.getMessage()); out.setTextColor(RED); }
            });
        }

        int m() { return method.getSelectedItemPosition(); }
        double v() { return num(measured, Double.NaN); }
        String model() { int i = model.getSelectedItemPosition(); return i <= 0 || i >= names.size() ? "" : names.get(i); }
        /** ARP height, or throws with a message. */
        double arp() { return eng.antennaHeights(m(), v(), model())[0]; }
    }

    private void pageAntenna() {
        text("Tinggi antena rover (tongkat). Tinggi ARP = dasar receiver; pusat fase = ARP + L1 dari model antena. Tinggi titik = posisi receiver − pusat fase.", 13, MUTED, false);
        AntForm f = new AntForm("Cara ukur dan model", eng.s.antMethod, eng.s.antMeasured, eng.s.antModel);
        text("Bila receiver sudah diisi tinggi antena lewat Web UI/aplikasi bawaannya, isi 0 di receiver agar tidak dikurangi dua kali.", 13, ORANGE, false);
        section("Stakeout");
        EditText tol = edit("Toleransi stakeout (m)", String.valueOf(eng.s.stakeTol), NUM);
        button("Simpan", GREEN, v -> {
            try { eng.setAntenna(f.m(), f.v(), f.model()); } catch (IllegalArgumentException x) { toast(x.getMessage()); return; }
            eng.s.stakeTol = num(tol, 0.02); eng.save();
            toast("Tersimpan · " + eng.antennaText());
        });
        section("Model antena di HP ini (ketuk untuk ubah/hapus)");
        text("Angka R, H, L1, L2 ada di manual receiver/antena. R = jari-jari ke garis ukur; H = tinggi garis ukur di atas dasar (ARP); L1/L2 = pusat fase di atas ARP.", 12.5f, MUTED, false);
        List<JSONObject> ms = eng.antennaModels();
        if (ms.isEmpty()) text("Belum ada model.", 14, MUTED, false);
        for (JSONObject m : ms) {
            TextView t = text(String.format(Locale.US, "%s  (%s)\nR %.1f · H %.1f · L1 %.1f · L2 %.1f mm", m.optString("name"), m.optBoolean("external") ? "eksternal" : "internal",
                    m.optDouble("r") * 1000, m.optDouble("h") * 1000, m.optDouble("l1") * 1000, m.optDouble("l2") * 1000), 14, INK, false);
            t.setTypeface(Typeface.MONOSPACE);
            t.setPadding(0, dp(6), 0, dp(6));
            t.setOnClickListener(v -> new AlertDialog.Builder(this).setTitle(m.optString("name")).setItems(new String[]{"Ubah", "Hapus"}, (d, w) -> {
                if (w == 0) antennaDialog(m); else { eng.removeAntennaModel(m.optString("name")); render(); }
            }).show());
        }
        button("Tambah model antena", BLUE, v -> antennaDialog(null));
    }

    private void antennaDialog(JSONObject old) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(8), dp(20), 0);
        LinearLayout saved = content;
        content = box;
        EditText nm = edit("Nama model (mis. E800 internal, HX-CSX601A)", old == null ? "" : old.optString("name"), TXT);
        CheckBox ext = check("Antena eksternal", old != null && old.optBoolean("external"));
        LinearLayout r1 = row();
        EditText r = inlineEdit(r1, "R (mm)", old == null ? "" : fmt(round1(old.optDouble("r") * 1000)), NUM, 1);
        EditText h = inlineEdit(r1, " H (mm)", old == null ? "" : fmt(round1(old.optDouble("h") * 1000)), NUM, 1);
        LinearLayout r2 = row();
        EditText l1 = inlineEdit(r2, "L1 (mm)", old == null ? "" : fmt(round1(old.optDouble("l1") * 1000)), NUM, 1);
        EditText l2 = inlineEdit(r2, " L2 (mm)", old == null ? "" : fmt(round1(old.optDouble("l2") * 1000)), NUM, 1);
        content = saved;
        new AlertDialog.Builder(this).setTitle(old == null ? "Model antena baru" : "Ubah model antena").setView(box)
                .setPositiveButton("Simpan", (d, w) -> {
                    String n = nm.getText().toString().trim();
                    if (n.isEmpty()) { toast("Isi nama model"); return; }
                    try {
                        eng.saveAntennaModel(old == null ? null : old.optString("name"), new JSONObject().put("name", n).put("external", ext.isChecked())
                                .put("r", num(r, 0) / 1000).put("h", num(h, 0) / 1000).put("l1", num(l1, 0) / 1000).put("l2", num(l2, 0) / 1000));
                    } catch (Exception x) { toast(x.getMessage()); }
                    render();
                }).setNegativeButton("Batal", null).show();
    }

    private static double round1(double v) { return Math.round(v * 10) / 10.0; }

    // ---- Survei settings ----
    private void pageLimits() {
        CheckBox fixed = check("Hanya solusi Fixed", eng.s.lim.fixedOnly);
        EditText ep = edit("Jumlah epoch dirata-rata", String.valueOf(eng.s.lim.epochs), INT);
        EditText hr = edit("HRMS maks (m)", String.valueOf(eng.s.lim.maxHrms), NUM);
        EditText vr = edit("VRMS maks (m)", String.valueOf(eng.s.lim.maxVrms), NUM);
        EditText pd = edit("PDOP maks", String.valueOf(eng.s.lim.maxPdop), NUM);
        EditText ms = edit("Satelit minimum", String.valueOf(eng.s.lim.minSats), INT);
        EditText age = edit("Umur koreksi maks (s)", String.valueOf(eng.s.lim.maxAge), NUM);
        CheckBox gst = check("Tolak bila receiver tidak mengirim GST (ketelitian)", eng.s.lim.requireGst);
        button("Simpan", GREEN, v -> {
            eng.s.lim.fixedOnly = fixed.isChecked();
            eng.s.lim.epochs = Math.max(1, inum(ep, 5));
            eng.s.lim.maxHrms = num(hr, 0.03); eng.s.lim.maxVrms = num(vr, 0.05); eng.s.lim.maxPdop = num(pd, 4);
            eng.s.lim.minSats = inum(ms, 7); eng.s.lim.maxAge = num(age, 10); eng.s.lim.requireGst = gst.isChecked();
            eng.save(); toast("Tersimpan");
        });
    }

    private void pageHeight() {
        TextView hst = liveText(14, INK, false);
        live.add(() -> hst.setText(eng.heightStatus()));
        if (eng.heightCfg().fromJob) text("Pekerjaan ini sudah mengatur tinggi dan geoid dari drafter; setelan di bawah hanya dipakai di luar pekerjaan.", 13, BLUE, false);
        section("Sumber tinggi");
        final Spinner hmode = new Spinner(this);
        hmode.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, java.util.Arrays.asList(Engine.HEIGHT_LABELS)));
        hmode.setSelection(eng.s.heightMode);
        content.addView(hmode);
        section("File geoid");
        final List<String> gfiles = new ArrayList<>();
        gfiles.add("EGM96 bawaan (wilayah Indonesia)");
        gfiles.addAll(eng.geoidFiles());
        final Spinner gsel = new Spinner(this);
        gsel.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, gfiles));
        gsel.setSelection(Math.max(0, eng.s.geoidFile.isEmpty() ? 0 : gfiles.indexOf(eng.s.geoidFile)));
        content.addView(gsel);
        section("Mode interpolasi");
        final Spinner interp = new Spinner(this);
        interp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, java.util.Arrays.asList(Engine.INTERP_LABELS)));
        interp.setSelection(eng.s.geoidInterp);
        content.addView(interp);
        Runnable save = () -> {
            eng.s.heightMode = hmode.getSelectedItemPosition();
            int k = gsel.getSelectedItemPosition();
            eng.s.geoidFile = k <= 0 ? "" : gfiles.get(k);
            eng.s.geoidInterp = interp.getSelectedItemPosition();
            eng.save();
        };
        button("Simpan", GREEN, v -> { save.run(); toast("Tersimpan"); });
        button("Impor file geoid dari HP (.ggf / .gtx / .txt)", BLUE, v -> {
            save.run();
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            startActivityForResult(i, REQ_OPEN_GEOID);
        });
        button("Ambil file geoid dari server", BLUE, v -> {
            save.run();
            final List<JSONObject> cand = new ArrayList<>();
            for (JSONObject f : eng.files()) {
                String n = f.optString("file_name").toLowerCase(Locale.ROOT);
                if (n.endsWith(".ggf") || n.endsWith(".gtx") || n.endsWith(".txt") || n.endsWith(".asc") || n.endsWith(".csv")) cand.add(f);
            }
            if (cand.isEmpty()) { toast("Belum ada file geoid di pekerjaan ini (drafter unggah lewat tab File)"); return; }
            String[] its = new String[cand.size()];
            for (int i = 0; i < cand.size(); i++) its[i] = cand.get(i).optString("file_name") + "  (" + cand.get(i).optInt("size") / 1024 + " KB)";
            new AlertDialog.Builder(this).setTitle("File geoid di server").setItems(its, (d, w) -> {
                JSONObject f = cand.get(w);
                background("Mengunduh " + f.optString("file_name") + "…", () -> { eng.downloadGeoid(f.optString("id"), f.optString("file_name")); return null; }, r -> {
                    eng.s.geoidFile = f.optString("file_name"); eng.s.heightMode = Engine.H_GEOID; eng.save();
                    toast("Geoid terpasang: " + f.optString("file_name"));
                    render();
                });
            }).show();
        });
    }

    // ---------------- map pages: survey and stakeout ----------------
    private LinearLayout mapPage() {
        FrameLayout frame = new FrameLayout(this);
        body.addView(frame, new FrameLayout.LayoutParams(-1, -1));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        frame.addView(col, new FrameLayout.LayoutParams(-1, -1));

        FrameLayout mapFrame = new FrameLayout(this);
        col.addView(mapFrame, new LinearLayout.LayoutParams(-1, 0, 1));
        map = new SiteMapView(this);
        map.eng = eng;
        if (eng.s.showBasemap) new Thread(eng::basemap).start();
        mapFrame.addView(map, new FrameLayout.LayoutParams(-1, -1));

        // live coordinates box (top-left)
        TextView coords = new TextView(this);
        coords.setTypeface(Typeface.MONOSPACE);
        coords.setTextSize(13);
        coords.setTextColor(INK);
        coords.setBackgroundColor(0xE6FFFFFF);
        coords.setPadding(dp(8), dp(6), dp(8), dp(6));
        FrameLayout.LayoutParams clp = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.START);
        clp.setMargins(dp(8), dp(8), 0, 0);
        mapFrame.addView(coords, clp);

        // zoom / follow buttons (right)
        LinearLayout tools = new LinearLayout(this);
        tools.setOrientation(LinearLayout.VERTICAL);
        String[] t = {"+", "−", "◎"};
        for (int i = 0; i < t.length; i++) {
            final int k = i;
            TextView bt = new TextView(this);
            bt.setText(t[i]);
            bt.setTextSize(22);
            bt.setTextColor(INK);
            bt.setGravity(Gravity.CENTER);
            bt.setBackgroundColor(0xEEFFFFFF);
            bt.setOnClickListener(v -> { if (k == 0) map.zoom(1.6f); else if (k == 1) map.zoom(0.625f); else map.center(); });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(44), dp(44));
            lp.setMargins(0, 0, 0, dp(8));
            tools.addView(bt, lp);
        }
        FrameLayout.LayoutParams tlp = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.END);
        tlp.setMargins(0, dp(8), dp(8), 0);
        mapFrame.addView(tools, tlp);

        live.add(() -> {
            Nmea.Fix f = eng.nmea.snapshot();
            double[] g = eng.currentGrid();
            map.me = g == null ? null : new double[]{g[0], g[1]};
            map.design = eng.designPoints();
            map.lines = eng.designLines();
            map.points = eng.localPoints();
            map.feats = Engine.features(map.points);
            map.base = eng.s.showBasemap ? eng.basemapIfLoaded() : null;
            map.invalidate();
            if (g == null) { coords.setText("Belum ada posisi dari receiver"); return; }
            Engine.Height hh = eng.height(f.lat, f.lon, f.ellH(), f.alt, g[3], g[4]);
            coords.setText(String.format(Locale.US, "N %.3f\nE %.3f\nZ %.3f  (%s)", g[0], g[1], g[2], hh.src));
        });

        // bottom card
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackgroundColor(Color.WHITE);
        card.setPadding(dp(12), dp(6), dp(12), dp(10));
        View grip = new View(this);
        grip.setBackgroundColor(0xFFD5D8DC);
        LinearLayout.LayoutParams glp = new LinearLayout.LayoutParams(dp(48), dp(5));
        glp.gravity = Gravity.CENTER_HORIZONTAL;
        glp.setMargins(0, 0, 0, dp(6));
        card.addView(grip, glp);
        View top = new View(this);
        top.setBackgroundColor(LINE);
        col.addView(top, new LinearLayout.LayoutParams(-1, 1));
        col.addView(card, new LinearLayout.LayoutParams(-1, -2));
        content = card;
        return card;
    }

    EditText inlineEdit(LinearLayout row, String label, String value, int type, float weight) {
        TextView l = new TextView(this);
        l.setText(label); l.setTextSize(12.5f); l.setTextColor(MUTED);
        l.setPadding(0, 0, dp(4), 0);
        row.addView(l);
        EditText e = new EditText(this);
        e.setText(value); e.setInputType(type); e.setSingleLine(true); e.setTextSize(14); e.setTextColor(INK);
        row.addView(e, new LinearLayout.LayoutParams(0, -2, weight));
        return e;
    }

    LinearLayout row() {
        LinearLayout r = new LinearLayout(this);
        r.setOrientation(LinearLayout.HORIZONTAL);
        r.setGravity(Gravity.CENTER_VERTICAL);
        content.addView(r, new LinearLayout.LayoutParams(-1, -2));
        return r;
    }

    void buttonPair(String a, int ca, View.OnClickListener la, String b, int cb, View.OnClickListener lb) {
        LinearLayout r = row();
        Button x = styled(a, ca); x.setOnClickListener(la);
        Button y = styled(b, cb); y.setOnClickListener(lb);
        LinearLayout.LayoutParams p1 = new LinearLayout.LayoutParams(0, dp(48), 2); p1.setMargins(0, dp(6), dp(6), 0);
        LinearLayout.LayoutParams p2 = new LinearLayout.LayoutParams(0, dp(48), 1); p2.setMargins(dp(6), dp(6), 0, 0);
        r.addView(x, p1); r.addView(y, p2);
    }

    private static String featureText(Engine.Feature f) {
        double[][] v = f.arr();
        boolean poly = f.geom.equals("polygon");
        return String.format(Locale.US, "%s %s · %d titik · keliling/panjang %.3f m%s", poly ? "Poligon" : "Garis", f.name, v.length,
                Helmert2D.length(v, poly), poly ? String.format(Locale.US, " · luas %.2f m²", Helmert2D.area(v)) : "");
    }

    private String newFeatureName(int geom) {
        String base = geom == 2 ? "PL" : "G";
        JSONArray a = eng.localPoints();
        while (true) {
            String n = base + eng.s.featureSeq;
            boolean used = false;
            for (int i = 0; i < a.length() && !used; i++) used = n.equals(a.optJSONObject(i).optString("feature"));
            if (!used) return n;
            eng.s.featureSeq++;
        }
    }

    private void survey() {
        mapPage();
        LinearLayout r1 = row();
        EditText name = inlineEdit(r1, "Nama", eng.nextName(), TXT, 1);
        EditText code = inlineEdit(r1, "  Kode", "", TXT, 1);
        Button codeBtn = styled("▾", 0xFF606A78);
        r1.addView(codeBtn, new LinearLayout.LayoutParams(dp(40), dp(40)));
        RadioGroup type = new RadioGroup(this);
        type.setOrientation(LinearLayout.HORIZONTAL);
        String[] types = {"Titik", "Garis", "Poligon"};
        for (int i = 0; i < types.length; i++) {
            RadioButton rb = new RadioButton(this);
            rb.setText(types[i]); rb.setTextColor(INK); rb.setId(100 + i);
            type.addView(rb, new RadioGroup.LayoutParams(0, -2, 1));
        }
        type.check(100 + Math.max(0, Math.min(2, eng.s.geomType)));
        content.addView(type, new LinearLayout.LayoutParams(-1, -2));

        // line / polygon name and running length / area
        LinearLayout fr = row();
        EditText feat = inlineEdit(fr, "Nama garis", eng.s.feature, TXT, 1);
        Button fnew = styled("Baru", 0xFF606A78);
        fnew.setTextSize(13);
        fr.addView(fnew, new LinearLayout.LayoutParams(dp(80), dp(40)));
        TextView finfo = liveText(12.5f, BLUE, false);
        Runnable geomUi = () -> {
            int g = type.getCheckedRadioButtonId() - 100;
            fr.setVisibility(g == 0 ? View.GONE : View.VISIBLE);
            finfo.setVisibility(g == 0 ? View.GONE : View.VISIBLE);
            ((TextView) fr.getChildAt(0)).setText(g == 2 ? "Nama poligon" : "Nama garis");
            if (g != 0 && feat.getText().toString().trim().isEmpty()) feat.setText(newFeatureName(g));
        };
        type.setOnCheckedChangeListener((gr, id) -> {
            eng.s.geomType = id - 100;
            String f = feat.getText().toString().trim();
            if (eng.s.geomType != 0 && (f.isEmpty() || (eng.s.geomType == 2) != f.startsWith("PL"))) feat.setText(newFeatureName(eng.s.geomType));
            eng.s.feature = feat.getText().toString().trim(); eng.save();
            geomUi.run();
        });
        fnew.setOnClickListener(v -> {
            eng.s.featureSeq++;
            feat.setText(newFeatureName(Math.max(1, eng.s.geomType)));
            eng.s.feature = feat.getText().toString().trim(); eng.save();
            if (eng.autoOn()) toast("Rekam otomatis lanjut ke " + eng.s.feature);
        });
        live.add(() -> {
            String fn = feat.getText().toString().trim();
            String geom = type.getCheckedRadioButtonId() == 102 ? "polygon" : "line";
            Engine.Feature hit = null;
            for (Engine.Feature f : Engine.features(eng.localPoints())) if (f.name.equals(fn) && f.geom.equals(geom)) hit = f;
            finfo.setText(hit == null ? fn + ": belum ada titik" : featureText(hit));
        });
        geomUi.run();
        codeBtn.setOnClickListener(v -> {
            List<JSONObject> cs = eng.codes();
            String[] its = new String[cs.size()];
            for (int i = 0; i < cs.size(); i++) {
                String g = cs.get(i).optString("geom", "point");
                its[i] = cs.get(i).optString("code") + "  —  " + cs.get(i).optString("desc") + (g.equals("line") ? "  (garis)" : g.equals("polygon") ? "  (poligon)" : "");
            }
            new AlertDialog.Builder(this).setTitle("Pilih kode").setItems(its, (d, w) -> {
                JSONObject c = cs.get(w);
                code.setText(c.optString("code"));
                String g = c.optString("geom", "point");
                int want = g.equals("line") ? 1 : g.equals("polygon") ? 2 : 0;
                if (want != type.getCheckedRadioButtonId() - 100) type.check(100 + want);
            }).show();
        });
        final boolean demoAuto = Demo.allowed(this) && getIntent() != null && getIntent().getBooleanExtra("autodemo", false);

        LinearLayout r2 = row();
        EditText ant = inlineEdit(r2, "Tinggi (" + id.survey.rover.core.Antenna.SHORT[Math.max(0, Math.min(2, eng.s.antMethod))] + ")", fmt(eng.s.antMeasured), NUM, 1);
        TextView rec = new TextView(this);
        rec.setTextSize(13); rec.setTextColor(ORANGE);
        rec.setPadding(dp(8), 0, 0, 0);
        r2.addView(rec, new LinearLayout.LayoutParams(0, -2, 1.4f));
        live.add(() -> rec.setText(eng.recording() || eng.autoOn() ? "● " + eng.recordState() : eng.recordState()));
        Button photoBtn = styled("Foto", 0xFF606A78);
        photoBtn.setTextSize(13);
        r2.addView(photoBtn, new LinearLayout.LayoutParams(dp(72), dp(40)));
        photoBtn.setOnClickListener(v -> {
            if (lastRecorded == null) { toast("Rekam titik dulu; foto menempel pada titik terakhir"); return; }
            photoMenu(lastRecorded);
        });

        // automatic recording
        LinearLayout r3 = row();
        CheckBox autoCb = new CheckBox(this);
        autoCb.setText("Otomatis tiap"); autoCb.setTextColor(INK);
        autoCb.setChecked(eng.autoOn());
        r3.addView(autoCb);
        EditText autoVal = new EditText(this);
        autoVal.setText(String.format(Locale.US, "%s", eng.s.autoValue == Math.rint(eng.s.autoValue) ? String.valueOf((long) eng.s.autoValue) : String.valueOf(eng.s.autoValue)));
        autoVal.setInputType(NUM); autoVal.setSingleLine(true); autoVal.setTextSize(14); autoVal.setTextColor(INK);
        r3.addView(autoVal, new LinearLayout.LayoutParams(dp(64), -2));
        Spinner autoMode = new Spinner(this);
        autoMode.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, new String[]{"meter", "detik"}));
        autoMode.setSelection(eng.s.autoMode == 2 ? 1 : 0);
        r3.addView(autoMode, new LinearLayout.LayoutParams(0, -2, 1));

        TextView last = liveText(12.5f, MUTED, false);
        last.setText(String.format(Locale.US, "Syarat: %s, %d epoch (otomatis 1 epoch), HRMS ≤ %.3f, VRMS ≤ %.3f", eng.s.lim.fixedOnly ? "Fixed" : "Fixed/Float",
                eng.s.lim.epochs, eng.s.lim.maxHrms, eng.s.lim.maxVrms));

        Engine.RecordDone done = (p, err) -> runOnUiThread(() -> {
            lastRecorded = p;
            last.setText(String.format(Locale.US, "%s tersimpan%s · N %.3f E %.3f Z %.3f · %d epoch",
                    p.optString("name"), p.optString("feature").isEmpty() ? "" : " (" + p.optString("feature") + ")",
                    p.optDouble("n"), p.optDouble("e"), p.optDouble("z"), p.optInt("epochs")));
            name.setText(eng.nextName());
        });
        LinearLayout br = row();
        Button recBtn = styled(eng.autoOn() ? "BERHENTI" : autoCb.isChecked() ? "MULAI OTOMATIS" : "REKAM", eng.autoOn() ? RED : GREEN);
        Button cancel = styled("Batal", RED);
        LinearLayout.LayoutParams p1 = new LinearLayout.LayoutParams(0, dp(48), 2); p1.setMargins(0, dp(6), dp(6), 0);
        LinearLayout.LayoutParams p2 = new LinearLayout.LayoutParams(0, dp(48), 1); p2.setMargins(dp(6), dp(6), 0, 0);
        br.addView(recBtn, p1); br.addView(cancel, p2);
        Runnable btnUi = () -> {
            boolean on = eng.autoOn();
            recBtn.setText(on ? "BERHENTI" : autoCb.isChecked() ? "MULAI OTOMATIS" : "REKAM");
            recBtn.setBackgroundColor(on ? RED : GREEN);
        };
        autoCb.setOnCheckedChangeListener((b, c) -> { if (!c && eng.autoOn()) eng.stopAuto(); btnUi.run(); });
        recBtn.setOnClickListener(v -> {
            if (eng.autoOn()) { eng.stopAuto(); btnUi.run(); return; }
            if (eng.s.jobId.isEmpty()) toast("Belum pilih pekerjaan: titik disimpan di HP saja");
            try { eng.setAntenna(eng.s.antMethod, num(ant, eng.s.antMeasured), eng.s.antModel); }
            catch (IllegalArgumentException x) { toast(x.getMessage() + " (atur di Perangkat → Antena)"); return; }
            int g = type.getCheckedRadioButtonId() - 100;
            String geom = g == 1 ? "line" : g == 2 ? "polygon" : "point";
            String fn = g == 0 ? "" : feat.getText().toString().trim();
            if (g != 0 && fn.isEmpty()) { toast("Nama garis / poligon kosong"); return; }
            eng.s.feature = g == 0 ? eng.s.feature : fn;
            String c = code.getText().toString().trim();
            if (autoCb.isChecked()) {
                eng.s.autoMode = autoMode.getSelectedItemPosition() == 1 ? 2 : 1;
                eng.s.autoValue = Math.max(0.1, num(autoVal, 2));
                String n = name.getText().toString().trim();
                if (!n.isEmpty() && !eng.nameExists(n)) {
                    // the typed name sets the numbering of the automatic points
                    int i = n.length();
                    while (i > 0 && Character.isDigit(n.charAt(i - 1))) i--;
                    if (i < n.length()) { eng.s.pointPrefix = n.substring(0, i); eng.s.nextIndex = Integer.parseInt(n.substring(i)); }
                }
                eng.save();
                eng.startAuto(c, geom, fn, done);
                btnUi.run();
                return;
            }
            eng.save();
            String n = name.getText().toString().trim();
            if (n.isEmpty()) { toast("Nama titik kosong"); return; }
            if (eng.nameExists(n)) { toast("Nama " + n + " sudah dipakai"); return; }
            eng.startRecord(n, c, "survey", null, geom, fn, 0, done);
        });
        cancel.setOnClickListener(v -> { if (eng.autoOn()) eng.stopAuto(); else eng.cancelRecord(); btnUi.run(); });
        if (demoAuto && !eng.autoOn()) {
            type.check(101);
            autoCb.setChecked(true);
            autoVal.setText("1");
            recBtn.performClick();
        }
    }

    // ---------------- receiver modes ----------------
    private Spinner spinner(List<String> items, int sel) {
        Spinner sp = new Spinner(this);
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, items));
        sp.setSelection(Math.max(0, Math.min(items.size() - 1, sel)));
        content.addView(sp);
        return sp;
    }

    private void pageRxCheck() {
        text("Memeriksa apa yang benar-benar dikirim receiver: kalimat NMEA dan lajunya, ketelitian (GST), dan apakah koreksi dari HP dipakai. Berlaku untuk semua merek (CHC, Hi-Target, eSurvey, FOIF, Toknav, dll.).", 13, MUTED, false);
        TextView res = liveText(15, INK, false);
        TextView raw = liveText(12.5f, MUTED, false);
        raw.setTypeface(Typeface.MONOSPACE);
        live.add(() -> {
            java.util.Map<String, long[]> st = eng.nmea.stats();
            List<String[]> r = id.survey.rover.core.RxCheck.check(st, System.currentTimeMillis(), eng.nmea.snapshot(), eng.bin.otherBinary(),
                    eng.ntrip.isRunning() ? eng.ntrip.bytesReceived() : 0, eng.bin.counts());
            android.text.SpannableStringBuilder sb = new android.text.SpannableStringBuilder(eng.btState() + "\n\n");
            for (String[] x : r) {
                int start = sb.length();
                String mark = x[0].equals("OK") ? "✓ " : x[0].equals("MASALAH") ? "✗ " : "! ";
                sb.append(mark).append(x[1]).append("\n");
                int col = x[0].equals("OK") ? GREEN : x[0].equals("MASALAH") ? RED : ORANGE;
                sb.setSpan(new android.text.style.ForegroundColorSpan(col), start, start + 2, 0);
            }
            res.setText(sb);
            StringBuilder t = new StringBuilder("Kalimat diterima:\n");
            for (java.util.Map.Entry<String, long[]> e : st.entrySet())
                t.append(String.format(Locale.US, "  %-8s %-3s %6d×  %s\n", e.getKey(), eng.nmea.talker(e.getKey()), e.getValue()[0],
                        Double.isNaN(id.survey.rover.core.RxCheck.rate(e.getValue())) ? "" : String.format(Locale.US, "%.1f Hz", id.survey.rover.core.RxCheck.rate(e.getValue()))));
            t.append(String.format(Locale.US, "NMEA rusak %d · RTCM keluar %d · biner pabrik %d B", eng.nmea.badCount(), eng.bin.frames(), eng.bin.otherBinary()));
            raw.setText(t.toString());
        });
        button("Mulai hitung ulang", 0xFF606A78, v -> { eng.nmea.resetStats(); eng.bin.reset(); });
        button("Panduan mengatur receiver per merek", BLUE, v -> open(S.BRANDS));
    }

    private void pageBrands() {
        String[][] brands = {
                {"Langkah umum (semua merek)",
                        "1. Sambungkan HP ke WiFi receiver, lalu buka Web UI-nya di browser (alamat ada di manual/label receiver), atau pakai aplikasi bawaannya.\n"
                                + "2. Mode kerja: Rover. Sumber koreksi (datalink): pilih Bluetooth / controller / \"PDA network\" bila koreksi NTRIP dari aplikasi ini; pilih modem internal atau radio bila receiver mengambil koreksi sendiri.\n"
                                + "3. Output NMEA ke port Bluetooth: GGA, GSA, GSV, GST, RMC, 1 Hz. Simpan.\n"
                                + "4. Tutup aplikasi bawaan (Bluetooth receiver hanya melayani satu aplikasi), hubungkan di sini, lalu buka Cek Data Receiver.\n"
                                + "5. Base dan statik diatur lewat Web UI / aplikasi bawaan. Tilt (IMU) memakai protokol pabrik sehingga tidak tersedia di sini: pakai tongkat tegak dengan nivo."},
                {"eSurvey (E100/E300/E500/E600/E800)",
                        "Web UI receiver punya menu NMEA Message untuk mengirim NMEA lewat Bluetooth atau port 5-pin; mode kerja (base/rover/static) juga diatur di sana. Aplikasi bawaannya SurPad."},
                {"CHC / CHCNAV (i50, i73, i83, i90…)",
                        "Bisa diatur lewat web browser (termasuk menu Bluetooth) dan mendukung output NMEA-0183. Aplikasi bawaannya LandStar. Atur sumber koreksi ke controller/Bluetooth bila NTRIP dari aplikasi ini."},
                {"Hi-Target (V90, V200, vRTK, iRTK…)",
                        "Punya Web UI dan disebut kompatibel dengan software pihak ketiga; output NMEA-0183. Di Hi-Survey, output GGA kadang mati bawaan: pastikan GGA aktif. Pilih jaringan HP (Phone Network) bila koreksi dari aplikasi ini."},
                {"FOIF (A60, A70, A90…)",
                        "Diatur lewat WiFi Web UI atau FOIF Pad/FieldGenius. Papan GNSS-nya beragam (mis. Hemisphere P40 atau Trimble BD990 pada A90); aktifkan output NMEA ke Bluetooth."},
                {"Toknav (T5, T10Pro, T20Pro…)",
                        "Ikuti langkah umum: aktifkan output NMEA ke Bluetooth lewat aplikasi/Web UI bawaannya, lalu periksa di Cek Data Receiver."},
                {"Receiver dengan chip u-blox F9P atau Unicore UM980",
                        "Bisa diatur langsung dari aplikasi ini: Perangkat → Mode Receiver & Base."}};
        for (String[] b : brands) {
            section(b[0]);
            text(b[1], 14, INK, false);
        }
        section("Buka Web UI receiver");
        text("Sambungkan WiFi HP ke hotspot receiver dulu.", 13, MUTED, false);
        EditText ip = edit("Alamat Web UI", eng.s.tcpAddr.isEmpty() ? "192.168.1.1" : eng.s.tcpAddr.split(":")[0], TXT | InputType.TYPE_TEXT_VARIATION_URI);
        button("Buka di browser", BLUE, v -> {
            String a = ip.getText().toString().trim();
            if (a.isEmpty()) return;
            try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(a.startsWith("http") ? a : "http://" + a))); }
            catch (Exception x) { toast("Tidak ada browser"); }
        });
    }

    private TextView rxStatusView;

    private void pageRxMode() {
        text("Mengatur receiver langsung dari HP. Didukung chip dengan protokol terbuka: u-blox F9P/F9R (dipakai ArduSimple, SparkFun, dan banyak receiver murah) dan Unicore UM980/UM982 (banyak receiver merek lokal memakai papan ini). Merek tertutup (CHC, South, Hi-Target, dll.) diatur lewat aplikasi bawaannya; aplikasi ini tetap membaca NMEA-nya.", 13, MUTED, false);
        section("Merek / chip receiver");
        Spinner prof = spinner(java.util.Arrays.asList(Engine.RX_PROFILES), eng.s.rxProfile);
        section("Port receiver yang tersambung ke Bluetooth/WiFi (u-blox)");
        Spinner port = spinner(java.util.Arrays.asList("Semua (UART1, UART2, USB)", "UART1", "UART2", "USB"), eng.s.rxPort);
        section("Laju data");
        Spinner rate = spinner(java.util.Arrays.asList("1 Hz", "5 Hz", "10 Hz"), eng.s.rxRate >= 10 ? 2 : eng.s.rxRate >= 5 ? 1 : 0);
        CheckBox save = check("Simpan permanen di receiver (tetap setelah dimatikan)", eng.s.rxSave);
        Runnable read = () -> {
            eng.s.rxProfile = prof.getSelectedItemPosition(); eng.s.rxPort = port.getSelectedItemPosition();
            eng.s.rxRate = new int[]{1, 5, 10}[rate.getSelectedItemPosition()]; eng.s.rxSave = save.isChecked();
            eng.save();
        };
        java.util.function.Consumer<String> report = err -> toast(err == null ? "Perintah terkirim; lihat status di bawah" : err);

        section("Rover");
        button("Jadikan Rover (NMEA GGA/GSA/GSV/RMC/GST)", BLUE, v -> { read.run(); background(null, eng::applyRover, r -> report.accept((String) r)); });

        section("Base — survey-in (receiver merata-ratakan posisinya sendiri)");
        LinearLayout r1 = row();
        EditText dur = inlineEdit(r1, "Lama minimal (s)", String.valueOf(eng.s.svinDur), INT, 1);
        EditText acc = inlineEdit(r1, " Akurasi target (m)", fmt(eng.s.svinAcc), NUM, 1);
        button("Jadikan Base: survey-in", ORANGE, v -> {
            read.run();
            eng.s.svinDur = Math.max(10, inum(dur, 120)); eng.s.svinAcc = Math.max(0.01, num(acc, 2)); eng.save();
            background(null, eng::applyBaseSurveyIn, r -> report.accept((String) r));
        });

        section("Base — di titik yang koordinatnya diketahui");
        LinearLayout r2 = row();
        EditText pn = inlineEdit(r2, "Titik", "", TXT, 1);
        Button pick = styled("Pilih", 0xFF606A78); pick.setTextSize(12.5f);
        r2.addView(pick, new LinearLayout.LayoutParams(dp(70), dp(40)));
        LinearLayout r3 = row();
        EditText la = inlineEdit(r3, "Lintang", "", TXT, 1);
        EditText lo = inlineEdit(r3, " Bujur", "", TXT, 1);
        LinearLayout r4 = row();
        EditText hg = inlineEdit(r4, "Tinggi elipsoid titik (m)", "", NUM, 1);
        pick.setOnClickListener(v -> {
            List<String> names = eng.pointNames();
            if (names.isEmpty()) { toast("Belum ada titik"); return; }
            new AlertDialog.Builder(this).setTitle("Titik base").setItems(names.toArray(new String[0]), (d, w) -> {
                double[] p = eng.lookup(names.get(w));
                if (p == null) return;
                double lat = p[3], lon = p[4];
                if (Double.isNaN(lat)) { double[] g = eng.gridToGeo(p[0], p[1]); lat = g[0]; lon = g[1]; }
                double gn = eng.geoidN(lat, lon);
                pn.setText(names.get(w));
                la.setText(String.format(Locale.US, "%.9f", lat)); lo.setText(String.format(Locale.US, "%.9f", lon));
                hg.setText(Double.isNaN(p[2]) || Double.isNaN(gn) ? "" : String.format(Locale.US, "%.4f", p[2] + gn));
                if (Double.isNaN(gn)) toast("N geoid tidak tersedia: isi tinggi elipsoid sendiri");
            }).show();
        });
        text("Tinggi elipsoid titik = elevasi + N geoid (diisi otomatis bila titik punya elevasi). Receiver diberi posisi ARP = titik + tinggi ARP antena (sesuai standar RTCM 1005).", 12.5f, MUTED, false);
        AntForm baf = new AntForm("Antena base di tripod", eng.s.baseAntMethod, eng.s.baseAntMeasured, eng.s.baseAntModel);
        button("Jadikan Base: koordinat tetap", ORANGE, v -> {
            read.run();
            double lat, lon;
            try { lat = id.survey.rover.core.Cogo.parseAngle(la.getText().toString()); lon = id.survey.rover.core.Cogo.parseAngle(lo.getText().toString()); }
            catch (Exception x) { toast("Isi lintang dan bujur"); return; }
            double h = num(hg, Double.NaN);
            if (Double.isNaN(h)) { toast("Isi tinggi elipsoid titik"); return; }
            double arpH;
            try { arpH = baf.arp(); } catch (IllegalArgumentException x) { toast(x.getMessage()); return; }
            eng.s.baseAntMethod = baf.m(); eng.s.baseAntMeasured = baf.v(); eng.s.baseAntModel = baf.model(); eng.save();
            double arp = h + arpH;
            final double fLat = lat, fLon = lon;
            background(null, () -> eng.applyBaseFixed(fLat, fLon, arp), r -> report.accept((String) r));
        });

        section("Status receiver");
        TextView st = liveText(13.5f, INK, true);
        rxStatusView = st;
        st.setTypeface(Typeface.MONOSPACE);
        live.add(() -> {
            StringBuilder sb = new StringBuilder(eng.btState());
            double[] sv = eng.svin();
            if (sv != null) sb.append(String.format(Locale.US, "\nSurvey-in: %.0f s · akurasi %.3f m · %.0f epoch · %s",
                    sv[0], sv[1], sv[2], sv[3] > 0 ? "SELESAI (posisi base terkunci)" : sv[4] > 0 ? "berjalan" : "belum mulai"));
            java.util.Map<Integer, Long> c = eng.bin.counts();
            if (!c.isEmpty()) {
                sb.append("\nRTCM dari receiver:");
                for (java.util.Map.Entry<Integer, Long> en : c.entrySet()) sb.append(String.format(Locale.US, " %d×%d", en.getKey(), en.getValue()));
            }
            String lg = eng.rxLogText();
            if (!lg.isEmpty()) sb.append("\n").append(lg);
            st.setText(sb.toString());
        });

        section("Kirim koreksi base ke caster (NTRIP Server)");
        text("Agar rover lain (aplikasi ini atau controller merek apa pun) bisa memakai base ini lewat internet. Caster bisa milik sendiri (SNIP, RTKLIB) atau publik seperti rtk2go.com.", 12.5f, MUTED, false);
        EditText nh = edit("Alamat caster", eng.s.nsHost, TXT | InputType.TYPE_TEXT_VARIATION_URI);
        LinearLayout r5 = row();
        EditText np = inlineEdit(r5, "Port", String.valueOf(eng.s.nsPort), INT, 1);
        EditText nm = inlineEdit(r5, " Mountpoint", eng.s.nsMount, TXT, 1.6f);
        LinearLayout r6 = row();
        EditText nu = inlineEdit(r6, "User (Rev2)", eng.s.nsUser, TXT, 1);
        EditText ps = inlineEdit(r6, " Password", eng.s.nsPass, TXT | InputType.TYPE_TEXT_VARIATION_PASSWORD, 1);
        CheckBox r2b = check("NTRIP versi 2 (Rev2)", eng.s.nsRev2);
        button("Mulai kirim ke caster", GREEN, v -> {
            eng.s.nsHost = nh.getText().toString().trim(); eng.s.nsPort = inum(np, 2101); eng.s.nsMount = nm.getText().toString().trim();
            eng.s.nsUser = nu.getText().toString().trim(); eng.s.nsPass = ps.getText().toString(); eng.s.nsRev2 = r2b.isChecked(); eng.save();
            if (eng.s.nsHost.isEmpty() || eng.s.nsMount.isEmpty()) { toast("Isi alamat caster dan mountpoint"); return; }
            RoverService.start(this);
            eng.startNtripServer();
        });
        button("Hentikan", RED, v -> eng.ntripSrv.stop());
        TextView ns = liveText(13, INK, true);
        live.add(() -> {
            long ago = eng.ntripSrv.lastSentMs() == 0 ? -1 : (System.currentTimeMillis() - eng.ntripSrv.lastSentMs()) / 1000;
            ns.setText(eng.ntripSrv.status() + String.format(Locale.US, "\nTerkirim %.1f KB%s", eng.ntripSrv.bytesSent() / 1024.0, ago < 0 ? "" : " · terakhir " + ago + " s lalu"));
        });
    }

    private void pageRawLog() {
        text("Merekam data mentah receiver ke file di HP untuk pengolahan statik (post-processing). u-blox: RAWX/SFRBX (.ubx); Unicore: RTCM MSM7 (.rtcm3); merek lain: semua data yang dikirim receiver (atur output mentahnya lewat aplikasi bawaan). Ubah ke RINEX dengan RTKLIB (gratis, open source): convbin lalu olah di RTKPOST.", 13, MUTED, false);
        TextView prof = text("Receiver: " + Engine.RX_PROFILES[eng.s.rxProfile] + " (ubah di Mode Receiver)", 13.5f, BLUE, false);
        EditText pt = edit("Nama titik", "", TXT);
        AntForm saf = new AntForm("Antena di tripod", eng.s.baseAntMethod, eng.s.baseAntMeasured, eng.s.baseAntModel);
        TextView st = liveText(15, INK, true);
        live.add(() -> { st.setText(eng.rawState()); st.setTextColor(eng.rawOn() ? GREEN : INK); });
        button("Mulai rekam", GREEN, v -> {
            if (eng.rawOn()) { toast("Sedang merekam"); return; }
            double arpH;
            try { arpH = saf.arp(); } catch (IllegalArgumentException x) { toast(x.getMessage()); return; }
            eng.s.baseAntMethod = saf.m(); eng.s.baseAntMeasured = saf.v(); eng.s.baseAntModel = saf.model(); eng.save();
            String antTxt = String.format(Locale.US, "%s %.3f → ARP %.4f (%s)", id.survey.rover.core.Antenna.SHORT[saf.m()], saf.v(), arpH, saf.model().isEmpty() ? "tanpa model" : saf.model());
            background(null, () -> eng.startRaw(pt.getText().toString(), arpH, antTxt), res -> toast(res == null ? "Mulai merekam" : (String) res));
        });
        button("Berhenti", RED, v -> background(null, () -> { eng.stopRaw(); return null; }, res -> render()));
        section("File rekaman (ketuk untuk simpan/hapus)");
        List<java.io.File> fs = eng.rawFiles();
        if (fs.isEmpty()) text("Belum ada.", 14, MUTED, false);
        for (java.io.File f : fs) {
            TextView t = text(String.format(Locale.US, "%s\n%.1f KB · %s", f.getName(), f.length() / 1024.0,
                    new java.text.SimpleDateFormat("dd MMM yyyy HH:mm", Locale.US).format(new java.util.Date(f.lastModified()))), 14, INK, false);
            t.setTypeface(Typeface.MONOSPACE);
            t.setPadding(0, dp(6), 0, dp(6));
            t.setOnClickListener(v -> new AlertDialog.Builder(this).setTitle(f.getName()).setItems(new String[]{"Simpan ke HP", "Hapus"}, (d, w) -> {
                if (w == 0) {
                    try { pendingFile = java.nio.file.Files.readAllBytes(f.toPath()); } catch (Exception x) { toast(x.getMessage()); return; }
                    Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    i.addCategory(Intent.CATEGORY_OPENABLE);
                    i.setType("application/octet-stream");
                    i.putExtra(Intent.EXTRA_TITLE, f.getName());
                    startActivityForResult(i, REQ_SAVE_FILE);
                } else {
                    f.delete();
                    new java.io.File(f.getPath() + ".json").delete();
                    render();
                }
            }).show());
        }
    }

    // ---------------- code library ----------------
    private void pageCodes() {
        text("Kode dipilih di Ukur Titik dengan tombol ▾. Kode berjenis Garis/Poligon langsung mengubah mode ukur sehingga titik-titiknya tersambung. Kode dari drafter berlaku untuk semua rover; kode buatan sendiri hanya di HP ini.", 13, MUTED, false);
        section("Tambah kode di HP ini");
        LinearLayout r = row();
        EditText c = inlineEdit(r, "Kode", "", TXT, 1);
        EditText d = inlineEdit(r, " Keterangan", "", TXT, 1.6f);
        RadioGroup g = new RadioGroup(this);
        g.setOrientation(LinearLayout.HORIZONTAL);
        String[] gs = {"Titik", "Garis", "Poligon"};
        for (int i = 0; i < gs.length; i++) {
            RadioButton rb = new RadioButton(this);
            rb.setText(gs[i]); rb.setTextColor(INK); rb.setId(400 + i);
            g.addView(rb, new RadioGroup.LayoutParams(0, -2, 1));
        }
        g.check(400);
        content.addView(g, new LinearLayout.LayoutParams(-1, -2));
        button("Tambah kode", BLUE, v -> {
            String cc = c.getText().toString().trim().toUpperCase(Locale.ROOT).replaceAll("\\s+", "_");
            if (cc.isEmpty()) { toast("Isi kode"); return; }
            eng.addPhoneCode(cc, d.getText().toString().trim(), new String[]{"point", "line", "polygon"}[g.getCheckedRadioButtonId() - 400]);
            render();
        });
        section("Daftar kode");
        for (JSONObject k : eng.codes()) {
            String geom = k.optString("geom", "point");
            String src = k.optString("src");
            TextView t = text(String.format(Locale.US, "%-10s %s%s\n%s", k.optString("code"), geom.equals("line") ? "garis" : geom.equals("polygon") ? "poligon" : "titik",
                    src.equals("job") ? " · dari drafter" : src.equals("phone") ? " · HP ini (ketuk untuk hapus)" : " · bawaan", k.optString("desc")), 14,
                    src.equals("job") ? BLUE : INK, false);
            t.setTypeface(Typeface.MONOSPACE);
            t.setPadding(0, dp(6), 0, dp(6));
            if (src.equals("phone")) t.setOnClickListener(v -> new AlertDialog.Builder(this).setMessage("Hapus kode " + k.optString("code") + "?")
                    .setPositiveButton("Hapus", (dd, w) -> { eng.removePhoneCode(k.optString("code")); render(); })
                    .setNegativeButton("Batal", null).show());
        }
    }

    // ---------------- point photos ----------------
    private void photoMenu(JSONObject p) {
        List<java.io.File> ph = eng.photos(p.optString("uid"));
        List<String> its = new ArrayList<>();
        its.add("Ambil foto (kamera)");
        its.add("Pilih foto dari galeri");
        for (int i = 0; i < ph.size(); i++) its.add("Lihat foto " + (i + 1));
        new AlertDialog.Builder(this).setTitle("Foto titik " + p.optString("name")).setItems(its.toArray(new String[0]), (d, w) -> {
            photoPoint = p;
            if (w == 0) {
                Intent i = new Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE);
                eng.cameraFile().delete();
                Uri u = PhotoProvider.uri(eng.cameraFile());
                i.putExtra(android.provider.MediaStore.EXTRA_OUTPUT, u);
                i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
                i.setClipData(android.content.ClipData.newRawUri("foto", u));
                try { startActivityForResult(i, REQ_CAMERA); } catch (Exception x) { toast("Tidak ada aplikasi kamera"); }
            } else if (w == 1) {
                Intent i = new Intent(Intent.ACTION_GET_CONTENT);
                i.setType("image/*");
                i.addCategory(Intent.CATEGORY_OPENABLE);
                startActivityForResult(i, REQ_PICK_PHOTO);
            } else {
                Intent i = new Intent(Intent.ACTION_VIEW);
                i.setDataAndType(PhotoProvider.uri(ph.get(w - 2)), "image/jpeg");
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                try { startActivity(i); } catch (Exception x) { toast("Tidak ada aplikasi untuk membuka foto"); }
            }
        }).show();
    }

    private void attachPhoto(Work read) {
        final JSONObject p = photoPoint;
        if (p == null) return;
        background("Menyimpan foto…", () -> eng.addPhoto(p, (byte[]) read.run()), r -> {
            toast("Foto " + r + " tersimpan untuk " + p.optString("name") + (eng.s.token.isEmpty() ? "" : "; dikirim ke server saat sinkron"));
            if (screen() == S.POINTS) render();
        });
    }

    // ---------------- base map ----------------
    private void pageBasemap() {
        text("Gambar DXF (situasi, rencana jalan, batas bidang) ditampilkan abu-abu di bawah peta Ukur dan Stakeout. Koordinat DXF harus dalam sistem koordinat pekerjaan (X = Timur, Y = Utara).", 13, MUTED, false);
        String nm = eng.basemapName();
        TextView st = text(nm.isEmpty() ? "Belum ada peta latar untuk pekerjaan ini." : nm + "\nMemuat…", 15, INK, true);
        CheckBox show = check("Tampilkan di peta", eng.s.showBasemap);
        show.setOnCheckedChangeListener((b, c) -> { eng.s.showBasemap = c; eng.save(); });
        button("Impor DXF dari HP", BLUE, v -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            startActivityForResult(i, REQ_OPEN_DXF);
        });
        button("Ambil DXF dari file pekerjaan (server)", BLUE, v -> {
            final List<JSONObject> cand = new ArrayList<>();
            for (JSONObject f : eng.files()) if (f.optString("file_name").toLowerCase(Locale.ROOT).endsWith(".dxf")) cand.add(f);
            if (cand.isEmpty()) { toast("Belum ada file DXF di pekerjaan ini (drafter unggah lewat tab File)"); return; }
            String[] its = new String[cand.size()];
            for (int i = 0; i < cand.size(); i++) its[i] = cand.get(i).optString("file_name") + "  (" + cand.get(i).optInt("size") / 1024 + " KB)";
            new AlertDialog.Builder(this).setTitle("DXF di server").setItems(its, (d, w) -> {
                JSONObject f = cand.get(w);
                background("Mengunduh " + f.optString("file_name") + "…", () -> eng.downloadBasemap(f.optString("id"), f.optString("file_name")),
                        r -> { toast("Peta latar terpasang: " + r); render(); });
            }).show();
        });
        if (!nm.isEmpty()) button("Hapus peta latar", RED, v -> { eng.removeBasemap(); render(); });
        final LinearLayout layers = new LinearLayout(this);
        layers.setOrientation(LinearLayout.VERTICAL);
        if (!nm.isEmpty()) {
            section("Layer (hilangkan centang untuk menyembunyikan)");
            content.addView(layers);
            background(null, eng::basemap, r -> {
                Dxf.Drawing d = (Dxf.Drawing) r;
                if (d == null) { st.setText(nm + "\nFile tidak bisa dibaca"); return; }
                st.setText(String.format(Locale.US, "%s\n%s\nN %.1f – %.1f · E %.1f – %.1f", nm, d.describe(), d.minN, d.maxN, d.minE, d.maxE));
                for (java.util.Map.Entry<String, Integer> en : d.layers.entrySet()) {
                    CheckBox cb = new CheckBox(this);
                    cb.setText(en.getKey() + "  (" + en.getValue() + ")");
                    cb.setTextColor(INK);
                    cb.setChecked(!eng.layerHidden(en.getKey()));
                    cb.setOnCheckedChangeListener((b, c) -> eng.setLayerHidden(en.getKey(), !c));
                    layers.addView(cb);
                }
            });
        }
    }

    // ---------------- road stakeout ----------------
    private double roadChain = 0;      // chainage from the start of the centre line, m

    private static double[][] lineArray(JSONObject l) {
        JSONArray vs = l.optJSONArray("vertices");
        if (vs == null) return new double[0][];
        double[][] arr = new double[vs.length()][];
        for (int i = 0; i < vs.length(); i++) {
            JSONArray q = vs.optJSONArray(i);
            arr[i] = q.length() > 2 && !q.isNull(2) ? new double[]{q.optDouble(0), q.optDouble(1), q.optDouble(2)} : new double[]{q.optDouble(0), q.optDouble(1)};
        }
        return arr;
    }

    private void stakeRoad() {
        mapPage();
        List<JSONObject> lines = eng.designLines();
        final List<String> names = new ArrayList<>();
        for (JSONObject l : lines) names.add(l.optString("name"));
        if (stakeLine == null && !names.isEmpty()) stakeLine = names.get(0);
        LinearLayout r1 = row();
        TextView asl = new TextView(this); asl.setText("As jalan "); asl.setTextColor(MUTED); asl.setTextSize(12.5f);
        r1.addView(asl);
        Spinner sp = new Spinner(this);
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, names));
        r1.addView(sp, new LinearLayout.LayoutParams(0, -2, 1));
        int sel = names.indexOf(stakeLine);
        if (sel >= 0) sp.setSelection(sel);
        if (names.isEmpty()) text("Belum ada garis desain. Drafter membuat as jalan di Desain Stakeout → garis.", 13, MUTED, false);

        LinearLayout r2 = row();
        EditText st0 = inlineEdit(r2, "STA awal", fmt(eng.s.roadStart), NUM, 1);
        EditText itv = inlineEdit(r2, " Interval", fmt(eng.s.roadInterval), NUM, 1);
        LinearLayout r3 = row();
        EditText off = inlineEdit(r3, "Offset (kanan +)", fmt(eng.s.roadOffset), NUM, 1);
        EditText fall = inlineEdit(r3, " Miring %", fmt(eng.s.roadFall), NUM, 0.8f);

        Runnable read = () -> {
            eng.s.roadStart = num(st0, 0); eng.s.roadInterval = Math.max(0.1, num(itv, 25));
            eng.s.roadOffset = num(off, 0); eng.s.roadFall = num(fall, 0);
        };
        LinearLayout r4 = row();
        String[] nav = {"◀ STA", "Terdekat", "STA ▶"};
        for (int i = 0; i < nav.length; i++) {
            final int k = i;
            Button b = styled(nav[i], 0xFF606A78);
            b.setTextSize(13);
            b.setOnClickListener(v -> {
                read.run(); eng.save();
                double step = eng.s.roadInterval;
                if (k == 0) roadChain = Math.max(0, (Math.ceil(roadChain / step - 1e-6) - 1) * step);
                else if (k == 2) roadChain = (Math.floor(roadChain / step + 1e-6) + 1) * step;
                else {
                    double[] g = eng.currentGrid();
                    JSONObject l = stakeLine == null ? null : findLine(lines, stakeLine);
                    if (g != null && l != null) {
                        double[] so = Geo.stationOffset(lineArray(l), g[0], g[1]);
                        roadChain = Math.max(0, Math.round(so[0] / step) * step);
                    }
                }
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, dp(42), 1);
            lp.setMargins(k == 0 ? 0 : dp(4), dp(4), k == 2 ? 0 : dp(4), 0);
            r4.addView(b, lp);
        }
        sp.setOnItemSelectedListener(new android.widget.AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(android.widget.AdapterView<?> a, View v, int i, long id) {
                String n = lines.get(i).optString("name");
                if (!n.equals(stakeLine)) roadChain = 0;
                stakeLine = n;
            }
            @Override public void onNothingSelected(android.widget.AdapterView<?> a) {}
        });

        TextView navT = liveText(17, INK, true);
        navT.setTypeface(Typeface.MONOSPACE);
        final double[][] targetBox = new double[1][];
        live.add(() -> {
            read.run();
            JSONObject l = stakeLine == null ? null : findLine(lines, stakeLine);
            if (l == null) { navT.setText("Pilih as jalan"); if (map != null) map.targetPt = null; targetBox[0] = null; return; }
            double[][] cl = lineArray(l);
            double len = id.survey.rover.core.Road.length(cl);
            if (roadChain > len) roadChain = len;
            double[] t = id.survey.rover.core.Road.at(cl, roadChain, eng.s.roadOffset);
            if (t == null) { navT.setText("STA di luar as"); return; }
            double tz = id.survey.rover.core.Road.designZ(t[2], eng.s.roadOffset, eng.s.roadFall);
            targetBox[0] = new double[]{t[0], t[1], tz};
            if (map != null) { map.targetPt = t; map.targetLine = stakeLine; }
            String head = String.format(Locale.US, "STA %s  %s %.2f   (panjang %.1f m)", id.survey.rover.core.Road.sta(eng.s.roadStart + roadChain),
                    eng.s.roadOffset >= 0 ? "Ka" : "Ki", Math.abs(eng.s.roadOffset), len);
            double[] g = eng.currentGrid();
            if (g == null) { navT.setText(head + "\nBelum ada posisi"); navT.setTextColor(INK); return; }
            double[] so = Geo.stationOffset(cl, g[0], g[1]);
            double dSta = roadChain - so[0], dOff = eng.s.roadOffset - so[1];
            double dist = Math.hypot(t[0] - g[0], t[1] - g[1]);
            boolean arrived = dist <= eng.s.stakeTol;
            String dz = Double.isNaN(tz) ? "" : String.format(Locale.US, "   %s %.3f", g[2] - tz >= 0 ? "Gali" : "Timbun", Math.abs(g[2] - tz));
            navT.setText(String.format(Locale.US, "%s\n%s %.3f   %s %.3f%s\nJarak %.3f m%s", head,
                    dSta >= 0 ? "Maju" : "Mundur", Math.abs(dSta), dOff >= 0 ? "Ke kanan" : "Ke kiri", Math.abs(dOff), dz, dist, arrived ? "   ✓ DI POSISI" : ""));
            navT.setTextColor(arrived ? GREEN : INK);
        });
        TextView rec = liveText(13, ORANGE, false);
        live.add(() -> rec.setText(eng.recording() ? "● " + eng.recordState() : ""));
        buttonPair("REKAM STAKEOUT", GREEN, v -> {
            if (targetBox[0] == null) { toast("Belum ada target"); return; }
            String tname = String.format(Locale.US, "%s %s %s%.2f", stakeLine, id.survey.rover.core.Road.sta(eng.s.roadStart + roadChain),
                    eng.s.roadOffset >= 0 ? "Ka" : "Ki", Math.abs(eng.s.roadOffset));
            String base = (stakeLine + "_" + id.survey.rover.core.Road.sta(eng.s.roadStart + roadChain)).replaceAll("[^A-Za-z0-9+._-]", "_");
            int k = 1;
            String nn = base;
            while (eng.nameExists(nn)) nn = base + "_" + (++k);
            final String fname = nn;
            eng.setRecordTarget(targetBox[0]);
            eng.startRecord(fname, "jalan " + stakeLine, "stakeout", tname,
                    (p, err) -> runOnUiThread(() -> toast(fname + " tersimpan" + (p.has("dn") && !p.isNull("dn") ?
                            String.format(Locale.US, " · dN %.3f dE %.3f", p.optDouble("dn"), p.optDouble("de")) : ""))));
        }, "Batal", RED, v -> eng.cancelRecord());
    }

    private static JSONObject findLine(List<JSONObject> lines, String name) {
        for (JSONObject x : lines) if (x.optString("name").equals(name)) return x;
        return null;
    }

    private static String fmt(double v) {
        return v == Math.rint(v) ? String.valueOf((long) v) : String.format(Locale.US, "%s", v);
    }

    // ---------------- local calibration ----------------
    private void pageCalib() {
        TextView st = liveText(14, INK, true);
        live.add(() -> st.setText(eng.horizontalStatus()));
        if (eng.horizontalFromJob())
            text("Pekerjaan ini sudah memakai kalibrasi lokal dari drafter (berlaku untuk semua rover). Kalibrasi di HP ini tidak dipakai, tapi bisa dihitung untuk memeriksa.", 13, BLUE, false);
        text("Pasangkan titik ikat yang koordinat lokalnya diketahui dengan titik yang sudah Anda ukur di titik itu (menu Ukur Titik). 1 titik = geser saja; 2 titik atau lebih = geser + rotasi + skala. Tinggi ikut dikalibrasi bila Z diisi.", 13, MUTED, false);

        final JSONObject cal = eng.phoneCal();
        final JSONArray pairs = cal.optJSONArray("pairs") == null ? new JSONArray() : cal.optJSONArray("pairs");

        section("Tambah pasangan");
        final List<JSONObject> dps = eng.designPoints();
        List<String> known = new ArrayList<>();
        known.add("(ketik koordinat)");
        for (JSONObject d : dps) known.add(d.optString("name"));
        text("Titik ikat (koordinat lokal)", 12, MUTED, false);
        Spinner ks = new Spinner(this);
        ks.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, known));
        content.addView(ks);
        LinearLayout kr = row();
        EditText kn = inlineEdit(kr, "N", "", NUM, 1);
        EditText ke = inlineEdit(kr, " E", "", NUM, 1);
        EditText kz = inlineEdit(kr, " Z", "", NUM, 0.8f);
        EditText kname = edit("Nama titik ikat", "", TXT);
        ks.setOnItemSelectedListener(new android.widget.AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(android.widget.AdapterView<?> av, View v, int i, long id) {
                if (i == 0) return;
                JSONObject d = dps.get(i - 1);
                kname.setText(d.optString("name"));
                kn.setText(String.format(Locale.US, "%.4f", d.optDouble("n")));
                ke.setText(String.format(Locale.US, "%.4f", d.optDouble("e")));
                kz.setText(d.isNull("z") || !d.has("z") ? "" : String.format(Locale.US, "%.4f", d.optDouble("z")));
            }
            @Override public void onNothingSelected(android.widget.AdapterView<?> av) {}
        });
        JSONArray lp = eng.localPoints();
        List<String> meas = new ArrayList<>();
        for (int i = lp.length() - 1; i >= 0; i--) meas.add(lp.optJSONObject(i).optString("name"));
        text("Titik ukur GNSS di titik ikat itu", 12, MUTED, false);
        Spinner ms = new Spinner(this);
        ms.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, meas));
        content.addView(ms);
        LinearLayout ur = row();
        CheckBox useH = new CheckBox(this); useH.setText("Pakai horizontal"); useH.setChecked(true); useH.setTextColor(INK);
        CheckBox useV = new CheckBox(this); useV.setText("Pakai tinggi"); useV.setChecked(true); useV.setTextColor(INK);
        ur.addView(useH, new LinearLayout.LayoutParams(0, -2, 1)); ur.addView(useV, new LinearLayout.LayoutParams(0, -2, 1));
        button("Tambah pasangan", BLUE, v -> {
            if (ms.getSelectedItemPosition() < 0 || meas.isEmpty()) { toast("Belum ada titik ukur di HP"); return; }
            double n = num(kn, Double.NaN), e = num(ke, Double.NaN), z = num(kz, Double.NaN);
            if (Double.isNaN(n) || Double.isNaN(e)) { toast("Isi N dan E titik ikat"); return; }
            try {
                JSONObject q = new JSONObject();
                q.put("known", kname.getText().toString().trim().isEmpty() ? "TI" + (pairs.length() + 1) : kname.getText().toString().trim());
                q.put("N", n).put("E", e).put("Z", Double.isNaN(z) ? JSONObject.NULL : (Object) z);
                q.put("measured", meas.get(ms.getSelectedItemPosition()));
                q.put("use_h", useH.isChecked()).put("use_v", useV.isChecked());
                pairs.put(q);
                cal.put("pairs", pairs);
                eng.computePhoneCal(cal);
                eng.savePhoneCal(cal);
            } catch (Exception x) { toast(x.getMessage()); }
            render();
        });

        section("Pasangan titik (ketuk untuk ubah)");
        if (pairs.length() == 0) text("Belum ada.", 14, MUTED, false);
        for (int i = 0; i < pairs.length(); i++) {
            final int k = i;
            JSONObject q = pairs.optJSONObject(i);
            String rh = q.has("rn") ? String.format(Locale.US, "dN %+.3f  dE %+.3f", q.optDouble("rn"), q.optDouble("re")) : (q.optBoolean("use_h", true) ? "" : "H tidak dipakai");
            String rv = q.has("rz") ? String.format(Locale.US, "  dZ %+.3f", q.optDouble("rz")) : "";
            double worst = Math.max(Math.hypot(q.optDouble("rn", 0), q.optDouble("re", 0)), Math.abs(q.optDouble("rz", 0)));
            TextView t = text(String.format(Locale.US, "%s ← %s   [%s%s]\n%s%s", q.optString("known"), q.optString("measured"),
                    q.optBoolean("use_h", true) ? "H" : "-", q.optBoolean("use_v", true) ? "V" : "-", rh, rv), 14,
                    worst <= 0.03 ? INK : worst <= 0.06 ? ORANGE : RED, false);
            t.setTypeface(Typeface.MONOSPACE);
            t.setPadding(0, dp(8), 0, dp(8));
            t.setOnClickListener(v -> new AlertDialog.Builder(this).setTitle(q.optString("known") + " ← " + q.optString("measured"))
                    .setItems(new String[]{q.optBoolean("use_h", true) ? "Jangan pakai horizontal" : "Pakai horizontal",
                            q.optBoolean("use_v", true) ? "Jangan pakai tinggi" : "Pakai tinggi", "Hapus pasangan"}, (d, w) -> {
                        try {
                            if (w == 0) q.put("use_h", !q.optBoolean("use_h", true));
                            else if (w == 1) q.put("use_v", !q.optBoolean("use_v", true));
                            else pairs.remove(k);
                            cal.put("pairs", pairs);
                            if (pairs.length() > 0) eng.computePhoneCal(cal); else cal.remove("params");
                            eng.savePhoneCal(cal);
                        } catch (Exception x) { toast(x.getMessage()); }
                        render();
                    }).show());
        }
        CheckBox fix = check("Skala tetap 1 (hanya geser + rotasi)", cal.optBoolean("fix_scale", false));
        fix.setOnCheckedChangeListener((b, c) -> {
            try { cal.put("fix_scale", c); if (pairs.length() > 0) eng.computePhoneCal(cal); eng.savePhoneCal(cal); } catch (Exception ignored) {}
            render();
        });
        JSONObject prm = cal.optJSONObject("params");
        if (prm != null) {
            section("Hasil");
            JSONObject h = prm.optJSONObject("horizontal");
            if (h != null) text(String.format(Locale.US, "Horizontal: %d titik · skala %+.1f ppm · rotasi %+.5f° · rms %.3f m\nGeser N %+.3f  E %+.3f (di pusat titik ikat)",
                    h.optInt("count"), h.optDouble("scale_ppm"), h.optDouble("rot_deg"), h.optDouble("rms"),
                    h.optDouble("N0") - h.optDouble("n0"), h.optDouble("E0") - h.optDouble("e0")), 14, INK, false);
            JSONObject vv = prm.optJSONObject("vertical");
            if (vv != null) text(String.format(Locale.US, "Tinggi: geser %+.3f m · kemiringan U %.1f ppm, T %.1f ppm · %d titik · rms %.3f m",
                    vv.optDouble("dh"), vv.optDouble("north_ppm"), vv.optDouble("east_ppm"), vv.optInt("count"), vv.optDouble("rms")), 14, INK, false);
        }
        boolean on = cal.optBoolean("on");
        text(on ? "Status: DIPAKAI di HP ini" : "Status: belum dipakai", 15, on ? GREEN : MUTED, true);
        button(on ? "Hitung ulang & pakai" : "Pakai kalibrasi di HP ini", GREEN, v -> {
            String err = eng.computePhoneCal(cal);
            if (err != null) { toast(err); return; }
            try { cal.put("on", true); } catch (Exception ignored) {}
            eng.savePhoneCal(cal);
            toast("Kalibrasi dipakai untuk titik berikutnya dan stakeout");
            render();
        });
        if (on) button("Matikan kalibrasi", RED, v -> {
            try { cal.put("on", false); } catch (Exception ignored) {}
            eng.savePhoneCal(cal);
            render();
        });
        text("Titik yang sudah diukur tidak berubah; koordinat GNSS mentahnya tetap tersimpan sehingga drafter bisa menghitung ulang.", 12.5f, MUTED, false);
    }

    private void stake(boolean lineMode) {
        mapPage();
        List<JSONObject> pts = eng.designPoints(), lines = eng.designLines();
        final List<String> names = new ArrayList<>();
        if (lineMode) for (JSONObject l : lines) names.add(l.optString("name"));
        else for (JSONObject p : pts) names.add(p.optString("name") + (p.optString("code").isEmpty() ? "" : "  · " + p.optString("code")));
        LinearLayout r1 = row();
        Spinner sp = new Spinner(this);
        sp.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, names));
        r1.addView(sp, new LinearLayout.LayoutParams(0, -2, 1));
        String cur = lineMode ? stakeLine : stakeTarget;
        for (int i = 0; i < names.size() && cur != null; i++) {
            String nm = lineMode ? lines.get(i).optString("name") : pts.get(i).optString("name");
            if (nm.equals(cur)) sp.setSelection(i);
        }
        sp.setOnItemSelectedListener(new android.widget.AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(android.widget.AdapterView<?> a, View v, int i, long id) {
                if (lineMode) stakeLine = lines.get(i).optString("name"); else stakeTarget = pts.get(i).optString("name");
            }
            @Override public void onNothingSelected(android.widget.AdapterView<?> a) {}
        });
        if (!lineMode) {
            Button near = styled("Terdekat", 0xFF606A78);
            near.setTextSize(13);
            near.setOnClickListener(v -> {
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
            r1.addView(near, new LinearLayout.LayoutParams(dp(96), dp(40)));
        }
        if (names.isEmpty()) text(lineMode ? "Belum ada garis desain. Pilih pekerjaan lalu unduh desain." : "Belum ada titik desain. Pilih pekerjaan lalu unduh desain.", 13, MUTED, false);

        TextView nav = liveText(19, INK, true);
        live.add(() -> {
            if (map != null) { map.target = lineMode ? null : stakeTarget; map.targetLine = lineMode ? stakeLine : null; }
            double[] g = eng.currentGrid();
            if (g == null) { nav.setText("Belum ada posisi"); nav.setTextColor(INK); return; }
            if (lineMode) {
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
                boolean on = Math.abs(so[1]) <= eng.s.stakeTol;
                String dz = Double.isNaN(so[3]) ? "" : String.format(Locale.US, "   %s %.3f", g[2] - so[3] >= 0 ? "Gali" : "Timbun", Math.abs(g[2] - so[3]));
                nav.setText(String.format(Locale.US, "STA %.3f\n%s %.3f m%s%s", so[0], so[1] >= 0 ? "Kanan" : "Kiri", Math.abs(so[1]), dz, on ? "   ✓ DI GARIS" : ""));
                nav.setTextColor(on ? GREEN : INK);
            } else {
                JSONObject t = stakeTarget == null ? null : eng.findDesign(stakeTarget);
                if (t == null) { nav.setText("Pilih titik desain"); return; }
                double dn = t.optDouble("n") - g[0], de = t.optDouble("e") - g[1];
                double[] inv = Geo.inverse(g[0], g[1], t.optDouble("n"), t.optDouble("e"));
                boolean arrived = inv[1] <= eng.s.stakeTol;
                String dz = t.isNull("z") || !t.has("z") ? "" : String.format(Locale.US, "   %s %.3f", g[2] - t.optDouble("z") >= 0 ? "Gali" : "Timbun", Math.abs(g[2] - t.optDouble("z")));
                nav.setText(String.format(Locale.US, "%s %.3f   %s %.3f%s\nJarak %.3f m%s", dn >= 0 ? "Utara" : "Selatan", Math.abs(dn),
                        de >= 0 ? "Timur" : "Barat", Math.abs(de), dz, inv[1], arrived ? "   ✓ DI POSISI" : ""));
                nav.setTextColor(arrived ? GREEN : INK);
            }
        });
        TextView rec = liveText(13, ORANGE, false);
        live.add(() -> rec.setText(eng.recording() ? "● " + eng.recordState() : ""));
        buttonPair("REKAM STAKEOUT", GREEN, v -> {
            String target = lineMode ? null : stakeTarget;
            String base = (target == null ? (stakeLine == null ? "STK" : stakeLine) : target) + "_stk";
            int k = 1;
            String nn = base;
            while (eng.nameExists(nn)) nn = base + (++k);
            final String fname = nn;
            eng.startRecord(fname, lineMode && stakeLine != null ? "garis " + stakeLine : "", "stakeout", target,
                    (p, err) -> runOnUiThread(() -> toast(fname + " tersimpan" + (p.has("dn") && !p.isNull("dn") ?
                            String.format(Locale.US, " · dN %.3f dE %.3f", p.optDouble("dn"), p.optDouble("de")) : ""))));
        }, "Batal", RED, v -> eng.cancelRecord());
    }

    // ---------------- actions ----------------
    private void syncNow() {
        background("Sinkron…", () -> { eng.flushQueue(); eng.flushPhotos(); eng.refreshDesign(); return null; }, r -> { toast("Sinkron selesai · " + eng.syncState()); render(); });
    }

    private void exportMenu() {
        new AlertDialog.Builder(this).setTitle("Ekspor titik, garis & poligon")
                .setItems(new String[]{"CSV (Excel, semua kolom)", "DXF (AutoCAD / Civil 3D / QGIS)", "KML (Google Earth)"}, (d, w) -> {
                    if (w == 0) { exportCsv(); return; }
                    String base = eng.s.jobName.isEmpty() ? "titik" : eng.s.jobName;
                    Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    i.addCategory(Intent.CATEGORY_OPENABLE);
                    if (w == 1) {
                        i.setType("application/dxf");
                        i.putExtra(Intent.EXTRA_TITLE, base + ".dxf");
                        pendingFile = eng.exportDxf().getBytes(StandardCharsets.UTF_8);
                    } else {
                        i.setType("application/vnd.google-earth.kml+xml");
                        i.putExtra(Intent.EXTRA_TITLE, base + ".kml");
                        pendingFile = eng.exportKml().getBytes(StandardCharsets.UTF_8);
                    }
                    startActivityForResult(i, REQ_SAVE_FILE);
                }).show();
    }

    private void exportCsv() {
        Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);
        i.setType("text/csv");
        i.putExtra(Intent.EXTRA_TITLE, (eng.s.jobName.isEmpty() ? "titik" : eng.s.jobName) + ".csv");
        pendingFile = eng.csv().getBytes(StandardCharsets.UTF_8);
        startActivityForResult(i, REQ_SAVE_CSV);
    }

    @Override protected void onActivityResult(int req, int res, Intent data) {
        super.onActivityResult(req, res, data);
        if (req == REQ_CAMERA && res == RESULT_OK) {
            attachPhoto(() -> java.nio.file.Files.readAllBytes(eng.cameraFile().toPath()));
            return;
        }
        if (req == REQ_PICK_PHOTO && res == RESULT_OK && data != null && data.getData() != null) {
            final Uri u = data.getData();
            attachPhoto(() -> {
                try (java.io.InputStream in = getContentResolver().openInputStream(u)) {
                    if (in == null) throw new java.io.IOException("foto tidak bisa dibuka");
                    return Geoid.readAll(in);
                }
            });
            return;
        }
        if (req == REQ_OPEN_DXF && res == RESULT_OK && data != null && data.getData() != null) {
            final Uri u = data.getData();
            String nm = "peta.dxf";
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
                    return eng.importBasemap(name, Geoid.readAll(in));
                }
            }, r -> { toast("Peta latar terpasang: " + r); render(); });
            return;
        }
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
                render();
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
}
