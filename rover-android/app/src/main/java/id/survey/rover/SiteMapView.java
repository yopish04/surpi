package id.survey.rover;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.MotionEvent;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

import id.survey.rover.core.Dxf;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Site map of the survey and stakeout screens: grid, design lines and points from the drafter,
 * points measured on this phone, the rover position and the line to the stakeout target.
 * Drag to pan; + / − zoom; the centre button follows the rover again.
 */
public class SiteMapView extends View {

    public double[] me;                       // {n, e} or null
    public List<JSONObject> design = new ArrayList<>();
    public List<JSONObject> lines = new ArrayList<>();
    public JSONArray points = new JSONArray();
    public List<Engine.Feature> feats = new ArrayList<>();
    public Dxf.Drawing base;                  // DXF base map, or null
    public Engine eng;                        // for the hidden base map layers
    public double[] targetPt;                 // free target {n, e} (road stakeout), or null
    public String target;                     // design point name, or null
    public String targetLine;                 // design line name, or null
    public boolean follow = true;

    private double cn = Double.NaN, ce = Double.NaN;  // view centre (grid)
    private float scale = 4f;                          // px per metre
    private float lastX, lastY;
    private boolean fitted = false;

    private final Paint grid = new Paint(Paint.ANTI_ALIAS_FLAG), text = new Paint(Paint.ANTI_ALIAS_FLAG),
            design1 = new Paint(Paint.ANTI_ALIAS_FLAG), lineP = new Paint(Paint.ANTI_ALIAS_FLAG),
            pointP = new Paint(Paint.ANTI_ALIAS_FLAG), meP = new Paint(Paint.ANTI_ALIAS_FLAG),
            ring = new Paint(Paint.ANTI_ALIAS_FLAG), guide = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float dp;

    public SiteMapView(Context c) {
        super(c);
        dp = c.getResources().getDisplayMetrics().density;
        grid.setColor(0xFFE3E6E1); grid.setStrokeWidth(dp);
        text.setColor(0xFF323232); text.setTextSize(11 * dp);
        design1.setColor(0xFFD6127E); design1.setStyle(Paint.Style.STROKE); design1.setStrokeWidth(2 * dp);
        lineP.setColor(0xFFD6127E); lineP.setStyle(Paint.Style.STROKE); lineP.setStrokeWidth(3 * dp);
        pointP.setColor(0xFF436EEE);
        meP.setColor(0xFF1E8E3E);
        ring.setColor(0xFFFFFFFF); ring.setStyle(Paint.Style.STROKE); ring.setStrokeWidth(3 * dp);
        guide.setColor(0xFFD03030); guide.setStyle(Paint.Style.STROKE); guide.setStrokeWidth(2 * dp);
        guide.setPathEffect(new DashPathEffect(new float[]{10 * dp, 8 * dp}, 0));
    }

    public void zoom(float f) { scale = Math.max(0.01f, Math.min(2000f, scale * f)); invalidate(); }
    public void center() { follow = true; fitted = false; invalidate(); }

    private float sx(double e) { return (float) (getWidth() / 2.0 + (e - ce) * scale); }
    private float sy(double n) { return (float) (getHeight() / 2.0 - (n - cn) * scale); }

    private void fit() {
        double n0 = Double.MAX_VALUE, n1 = -Double.MAX_VALUE, e0 = Double.MAX_VALUE, e1 = -Double.MAX_VALUE;
        int k = 0;
        List<double[]> all = new ArrayList<>();
        if (me != null) all.add(me);
        for (JSONObject d : design) all.add(new double[]{d.optDouble("n"), d.optDouble("e")});
        for (int i = 0; i < points.length(); i++) { JSONObject p = points.optJSONObject(i); all.add(new double[]{p.optDouble("n"), p.optDouble("e")}); }
        for (double[] a : all) {
            if (Double.isNaN(a[0]) || Double.isNaN(a[1])) continue;
            n0 = Math.min(n0, a[0]); n1 = Math.max(n1, a[0]); e0 = Math.min(e0, a[1]); e1 = Math.max(e1, a[1]); k++;
        }
        if (k == 0 && base != null && !base.isEmpty()) {
            n0 = base.minN; n1 = base.maxN; e0 = base.minE; e1 = base.maxE; k = 1;
        }
        if (k == 0) return;
        cn = (n0 + n1) / 2; ce = (e0 + e1) / 2;
        double span = Math.max(20, Math.max(n1 - n0, e1 - e0) * 1.2);
        scale = (float) (Math.min(getWidth(), getHeight()) / span);
        fitted = true;
    }

    @Override protected void onDraw(Canvas c) {
        super.onDraw(c);
        int w = getWidth(), h = getHeight();
        c.drawColor(0xFFF8F9F6);
        if (!fitted || Double.isNaN(cn)) fit();
        if (follow && me != null) { cn = me[0]; ce = me[1]; }
        if (Double.isNaN(cn)) {
            text.setTextAlign(Paint.Align.CENTER);
            c.drawText("Belum ada posisi atau data desain", w / 2f, h / 2f, text);
            text.setTextAlign(Paint.Align.LEFT);
            return;
        }
        // grid at a round spacing of about 80 dp
        double raw = 80 * dp / scale;
        double mag = Math.pow(10, Math.floor(Math.log10(raw)));
        double step = mag * (raw / mag < 2 ? 2 : raw / mag < 5 ? 5 : 10);
        double halfW = w / 2.0 / scale, halfH = h / 2.0 / scale;
        for (double e = Math.floor((ce - halfW) / step) * step; e <= ce + halfW; e += step) c.drawLine(sx(e), 0, sx(e), h, grid);
        for (double n = Math.floor((cn - halfH) / step) * step; n <= cn + halfH; n += step) c.drawLine(0, sy(n), w, sy(n), grid);

        // DXF base map (grey), only what is on screen
        if (base != null) {
            double vn0 = cn - halfH, vn1 = cn + halfH, ve0 = ce - halfW, ve1 = ce + halfW;
            Paint bp = new Paint(Paint.ANTI_ALIAS_FLAG); bp.setStyle(Paint.Style.STROKE); bp.setStrokeWidth(1.2f * dp); bp.setColor(0xFF8E959E);
            Paint bt = new Paint(Paint.ANTI_ALIAS_FLAG); bt.setColor(0xFF6E757E);
            int drawn = 0;
            for (Dxf.Shape sh : base.shapes) {
                if (sh.maxN < vn0 || sh.minN > vn1 || sh.maxE < ve0 || sh.minE > ve1) continue;
                if (eng != null && eng.layerHidden(sh.layer)) continue;
                if (++drawn > 60000) break;
                if (sh.text != null) {
                    float px = (float) (sh.textHeight * scale);
                    if (px < 7 * dp) continue;
                    bt.setTextSize(Math.min(px, 40 * dp));
                    c.drawText(sh.text, sx(sh.ne[1]), sy(sh.ne[0]), bt);
                } else if (sh.vertices() == 1) {
                    c.drawCircle(sx(sh.ne[1]), sy(sh.ne[0]), 1.8f * dp, bt);
                } else {
                    Path bpth = new Path();
                    bpth.moveTo(sx(sh.ne[1]), sy(sh.ne[0]));
                    for (int i = 2; i + 1 < sh.ne.length; i += 2) bpth.lineTo(sx(sh.ne[i + 1]), sy(sh.ne[i]));
                    if (sh.closed) bpth.close();
                    c.drawPath(bpth, bp);
                }
            }
        }
        // design lines
        for (JSONObject l : lines) {
            JSONArray vs = l.optJSONArray("vertices");
            if (vs == null || vs.length() < 2) continue;
            Path p = new Path();
            for (int i = 0; i < vs.length(); i++) {
                JSONArray v = vs.optJSONArray(i);
                if (i == 0) p.moveTo(sx(v.optDouble(1)), sy(v.optDouble(0))); else p.lineTo(sx(v.optDouble(1)), sy(v.optDouble(0)));
            }
            Paint use = lineP;
            if (l.optString("name").equals(targetLine)) { use = new Paint(lineP); use.setStrokeWidth(5 * dp); }
            c.drawPath(p, use);
        }
        // design points: magenta diamonds
        text.setColor(0xFFD6127E);
        for (JSONObject d : design) {
            float x = sx(d.optDouble("e")), y = sy(d.optDouble("n")), s = 6 * dp;
            Path p = new Path();
            p.moveTo(x, y - s); p.lineTo(x + s, y); p.lineTo(x, y + s); p.lineTo(x - s, y); p.close();
            c.drawPath(p, design1);
            if (d.optString("name").equals(target)) c.drawCircle(x, y, 12 * dp, design1);
            if (scale > 1.2f || design.size() < 30) c.drawText(d.optString("name"), x + 9 * dp, y - 6 * dp, text);
        }
        // measured lines and polygons
        Paint fl = new Paint(Paint.ANTI_ALIAS_FLAG); fl.setStyle(Paint.Style.STROKE); fl.setStrokeWidth(2.5f * dp); fl.setColor(0xFF436EEE);
        Paint ff = new Paint(Paint.ANTI_ALIAS_FLAG); ff.setStyle(Paint.Style.FILL); ff.setColor(0x33436EEE);
        text.setColor(0xFF436EEE);
        for (Engine.Feature f : feats) {
            if (f.v.size() < 2) continue;
            Path p = new Path();
            for (int i = 0; i < f.v.size(); i++) {
                double[] q = f.v.get(i);
                if (i == 0) p.moveTo(sx(q[1]), sy(q[0])); else p.lineTo(sx(q[1]), sy(q[0]));
            }
            if (f.geom.equals("polygon") && f.v.size() > 2) { p.close(); c.drawPath(p, ff); }
            c.drawPath(p, fl);
            double[] q0 = f.v.get(0);
            c.drawText(f.name, sx(q0[1]) + 6 * dp, sy(q0[0]) - 8 * dp, text);
        }
        // measured points
        text.setColor(0xFF436EEE);
        for (int i = 0; i < points.length(); i++) {
            JSONObject p = points.optJSONObject(i);
            float x = sx(p.optDouble("e")), y = sy(p.optDouble("n"));
            c.drawCircle(x, y, 3.5f * dp, pointP);
            if (scale > 3f) c.drawText(p.optString("name"), x + 6 * dp, y + 4 * dp, text);
        }
        text.setColor(0xFF323232);
        // rover and the line to the target
        if (me != null) {
            float x = sx(me[1]), y = sy(me[0]);
            JSONObject t = null;
            if (target != null) for (JSONObject d : design) if (d.optString("name").equals(target)) t = d;
            if (t != null) c.drawLine(x, y, sx(t.optDouble("e")), sy(t.optDouble("n")), guide);
            if (targetPt != null) {
                float tx = sx(targetPt[1]), ty = sy(targetPt[0]);
                c.drawLine(x, y, tx, ty, guide);
                c.drawCircle(tx, ty, 12 * dp, design1);
                c.drawLine(tx - 8 * dp, ty, tx + 8 * dp, ty, design1);
                c.drawLine(tx, ty - 8 * dp, tx, ty + 8 * dp, design1);
            }
            c.drawCircle(x, y, 9 * dp, meP);
            c.drawCircle(x, y, 9 * dp, ring);
            c.drawLine(x - 16 * dp, y, x - 10 * dp, y, guide);
            c.drawLine(x + 10 * dp, y, x + 16 * dp, y, guide);
        }
        // scale bar
        float bar = (float) (step * scale);
        float bx = 12 * dp, by = h - 14 * dp;
        Paint sb = new Paint(Paint.ANTI_ALIAS_FLAG); sb.setColor(0xFF323232); sb.setStrokeWidth(2 * dp);
        c.drawLine(bx, by, bx + bar, by, sb);
        c.drawLine(bx, by, bx, by - 6 * dp, sb); c.drawLine(bx + bar, by, bx + bar, by - 6 * dp, sb);
        c.drawText(step >= 1 ? String.format(Locale.US, "%.0f m", step) : String.format(Locale.US, "%.2f m", step), bx + 4 * dp, by - 8 * dp, text);
    }

    @Override public boolean onTouchEvent(MotionEvent ev) {
        switch (ev.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                lastX = ev.getX(); lastY = ev.getY();
                return true;
            case MotionEvent.ACTION_MOVE:
                if (ev.getPointerCount() == 1 && !Double.isNaN(cn)) {
                    float dx = ev.getX() - lastX, dy = ev.getY() - lastY;
                    if (Math.abs(dx) + Math.abs(dy) > 2) {
                        follow = false;
                        ce -= dx / scale; cn += dy / scale;
                        lastX = ev.getX(); lastY = ev.getY();
                        invalidate();
                    }
                }
                return true;
            default:
                return true;
        }
    }
}
