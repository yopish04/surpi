package id.survey.rover;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;

/**
 * Menu icons drawn in code: a round coloured badge with a white symbol (the field-controller
 * look), or the bare symbol for the tab bar. All shapes are our own.
 */
public final class Icons {
    private Icons() {}

    public enum G {
        RECEIVER, NTRIP, FOLDER, POINTS, EXPORT, FILE, KEY, GEAR, PIN, STAKE, LINE, CHECKLIST,
        GEOID, ANTENNA, INVERSE, CONVERT, CALIB, POLYGON, LAYERS, ROAD, TAG, CAMERA, TRIPOD, DISK, CALC, ANGLE, BISECT, PERP, OFFSETPT, EXTEND, DIVIDE, CROSS, POLAR, FWD, DISTX, AREACUT, VOLUME, GLOBE, SCALE, CURVE, SAT, INFO, CMD, SYNC, PROJECT_TAB, DEVICE_TAB, SURVEY_TAB, TOOLS_TAB
    }

    public static final int[] BLUE = {0xFF4CC8FF, 0xFF1E96EE};
    public static final int[] ORANGE = {0xFFFFBA33, 0xFFFF8A1C};
    public static final int[] GRAY = {0xFFA6A6A6, 0xFF6E6E6E};
    public static final int[] GREEN = {0xFF4FD37A, 0xFF1E9E4A};

    /** Round badge with a white symbol. */
    public static Drawable badge(G g, int[] colors) { return new D(g, colors, 0xFFFFFFFF, true); }

    /** Bare symbol in one colour (tab bar). */
    public static Drawable glyph(G g, int color) { return new D(g, null, color, false); }

    static final class D extends Drawable {
        final G g; final int[] colors; final int ink; final boolean round;
        final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG), line = new Paint(Paint.ANTI_ALIAS_FLAG), solid = new Paint(Paint.ANTI_ALIAS_FLAG), fillLight = new Paint(Paint.ANTI_ALIAS_FLAG);

        D(G g, int[] colors, int ink, boolean round) {
            this.g = g; this.colors = colors; this.ink = ink; this.round = round;
            line.setStyle(Paint.Style.STROKE);
            line.setStrokeCap(Paint.Cap.ROUND);
            line.setStrokeJoin(Paint.Join.ROUND);
            line.setColor(ink);
            solid.setStyle(Paint.Style.FILL);
            solid.setColor(ink);
            fillLight.setStyle(Paint.Style.FILL);
            fillLight.setColor((ink & 0x00FFFFFF) | 0x66000000);
        }

        @Override public void draw(Canvas c) {
            Rect b = getBounds();
            float size = Math.min(b.width(), b.height());
            float ox = b.left + (b.width() - size) / 2f, oy = b.top + (b.height() - size) / 2f;
            if (round) {
                fill.setShader(new LinearGradient(ox, oy, ox + size, oy + size, colors[0], colors[1], Shader.TileMode.CLAMP));
                c.drawCircle(ox + size / 2f, oy + size / 2f, size / 2f, fill);
                // the symbol sits in the inner 56 % of the badge
                float inner = size * 0.56f;
                drawGlyph(c, ox + (size - inner) / 2f, oy + (size - inner) / 2f, inner);
            } else {
                drawGlyph(c, ox, oy, size);
            }
        }

        private float X, Y, S;
        private float x(float u) { return X + u * S / 100f; }
        private float y(float v) { return Y + v * S / 100f; }
        private float d(float v) { return v * S / 100f; }
        private RectF r(float l, float t, float rr, float bb) { return new RectF(x(l), y(t), x(rr), y(bb)); }

        private void drawGlyph(Canvas c, float ox, float oy, float size) {
            X = ox; Y = oy; S = size;
            line.setStrokeWidth(d(7));
            Path p = new Path();
            switch (g) {
                case RECEIVER: case DEVICE_TAB:
                    c.drawRoundRect(r(18, 8, 82, 30), d(10), d(10), solid);       // dome
                    c.drawRect(r(26, 30, 74, 50), solid);                          // body
                    c.drawLine(x(50), y(50), x(50), y(94), line);                  // pole
                    break;
                case NTRIP:
                    c.drawLine(x(50), y(40), x(50), y(94), line);
                    c.drawLine(x(30), y(94), x(70), y(94), line);
                    c.drawCircle(x(50), y(32), d(7), solid);
                    c.drawArc(r(28, 10, 72, 54), 200, 140, false, line);
                    c.drawArc(r(12, -6, 88, 70), 205, 130, false, line);
                    break;
                case FOLDER: case PROJECT_TAB:
                    p.moveTo(x(8), y(22)); p.lineTo(x(38), y(22)); p.lineTo(x(46), y(32)); p.lineTo(x(92), y(32));
                    p.lineTo(x(92), y(84)); p.lineTo(x(8), y(84)); p.close();
                    c.drawPath(p, solid);
                    if (g == G.FOLDER) {
                        Paint cut = new Paint(Paint.ANTI_ALIAS_FLAG); cut.setColor(colors[1]); cut.setStyle(Paint.Style.STROKE);
                        cut.setStrokeWidth(d(7)); cut.setStrokeCap(Paint.Cap.ROUND);
                        c.drawLine(x(50), y(46), x(50), y(72), cut); c.drawLine(x(37), y(59), x(63), y(59), cut);
                    }
                    break;
                case POINTS:
                    c.drawRoundRect(r(8, 8, 92, 92), d(10), d(10), line);
                    c.drawLine(x(8), y(36), x(92), y(36), line); c.drawLine(x(8), y(64), x(92), y(64), line);
                    c.drawLine(x(36), y(8), x(36), y(92), line); c.drawLine(x(64), y(8), x(64), y(92), line);
                    c.drawCircle(x(64), y(36), d(11), solid);
                    break;
                case EXPORT:
                    c.drawRoundRect(r(10, 40, 90, 92), d(6), d(6), line);
                    c.drawLine(x(50), y(66), x(50), y(8), line);
                    c.drawLine(x(32), y(26), x(50), y(8), line); c.drawLine(x(68), y(26), x(50), y(8), line);
                    break;
                case FILE:
                    p.moveTo(x(18), y(6)); p.lineTo(x(62), y(6)); p.lineTo(x(84), y(28)); p.lineTo(x(84), y(94)); p.lineTo(x(18), y(94)); p.close();
                    c.drawPath(p, line);
                    c.drawLine(x(32), y(50), x(70), y(50), line); c.drawLine(x(32), y(70), x(70), y(70), line);
                    break;
                case KEY:
                    c.drawCircle(x(30), y(50), d(18), line);
                    c.drawLine(x(48), y(50), x(92), y(50), line);
                    c.drawLine(x(78), y(50), x(78), y(66), line); c.drawLine(x(90), y(50), x(90), y(62), line);
                    break;
                case GEAR: {
                    c.drawCircle(x(50), y(50), d(26), line);
                    c.drawCircle(x(50), y(50), d(9), solid);
                    for (int i = 0; i < 8; i++) {
                        double a = Math.PI / 4 * i;
                        c.drawLine(x(50 + 30 * (float) Math.cos(a)), y(50 + 30 * (float) Math.sin(a)),
                                x(50 + 44 * (float) Math.cos(a)), y(50 + 44 * (float) Math.sin(a)), line);
                    }
                    break;
                }
                case PIN: case SURVEY_TAB:
                    pin(c, 50, 8, 34);
                    c.drawLine(x(20), y(94), x(80), y(94), line);
                    break;
                case STAKE:
                    pin(c, 50, 4, 30);
                    c.drawLine(x(12), y(86), x(88), y(86), line);
                    c.drawLine(x(50), y(74), x(50), y(98), line);
                    break;
                case LINE:
                    p.moveTo(x(6), y(88)); p.lineTo(x(36), y(60)); p.lineTo(x(60), y(74)); p.lineTo(x(94), y(40));
                    c.drawPath(p, line);
                    pin(c, 60, 6, 22);
                    break;
                case CHECKLIST:
                    for (int i = 0; i < 3; i++) {
                        float yy = 20 + i * 30;
                        c.drawLine(x(10), y(yy), x(18), y(yy + 8), line); c.drawLine(x(18), y(yy + 8), x(30), y(yy - 6), line);
                        c.drawLine(x(42), y(yy), x(92), y(yy), line);
                    }
                    break;
                case GEOID:
                    c.drawOval(r(6, 44, 94, 92), line);
                    p.moveTo(x(6), y(40)); p.cubicTo(x(30), y(14), x(50), y(54), x(70), y(26)); p.quadTo(x(82), y(12), x(94), y(30));
                    c.drawPath(p, line);
                    break;
                case ANTENNA:
                    c.drawRoundRect(r(30, 6, 70, 22), d(6), d(6), solid);
                    c.drawLine(x(50), y(22), x(50), y(94), line);
                    c.drawLine(x(80), y(14), x(80), y(94), line);
                    c.drawLine(x(72), y(24), x(80), y(14), line); c.drawLine(x(88), y(24), x(80), y(14), line);
                    c.drawLine(x(72), y(84), x(80), y(94), line); c.drawLine(x(88), y(84), x(80), y(94), line);
                    break;
                case INVERSE:
                    c.drawCircle(x(16), y(80), d(10), solid); c.drawCircle(x(84), y(20), d(10), solid);
                    c.drawLine(x(26), y(72), x(72), y(30), line);
                    c.drawLine(x(16), y(20), x(16), y(50), line); c.drawLine(x(16), y(20), x(30), y(34), line);
                    break;
                case TRIPOD:
                    c.drawRoundRect(r(30, 8, 70, 30), d(6), d(6), solid);
                    c.drawLine(x(50), y(30), x(50), y(52), line);
                    c.drawLine(x(50), y(52), x(18), y(92), line); c.drawLine(x(50), y(52), x(82), y(92), line); c.drawLine(x(50), y(52), x(50), y(92), line);
                    break;
                case DISK:
                    c.drawRoundRect(r(14, 12, 86, 88), d(8), d(8), line);
                    c.drawRect(r(30, 12, 66, 38), solid);
                    c.drawRect(r(26, 56, 74, 88), line);
                    break;
                case TAG: {
                    Path t = new Path();
                    t.moveTo(x(12), y(16)); t.lineTo(x(52), y(16)); t.lineTo(x(88), y(52)); t.lineTo(x(52), y(88)); t.lineTo(x(12), y(48)); t.close();
                    c.drawPath(t, line);
                    c.drawCircle(x(32), y(36), d(7), solid);
                    break;
                }
                case CAMERA:
                    c.drawRoundRect(r(8, 28, 92, 84), d(10), d(10), line);
                    c.drawRect(r(34, 16, 62, 28), solid);
                    c.drawCircle(x(50), y(56), d(17), line);
                    break;
                case CALC:
                    c.drawRoundRect(r(20, 8, 80, 92), d(8), d(8), line);
                    c.drawRect(r(30, 18, 70, 36), solid);
                    for (int gy = 0; gy < 3; gy++) for (int gx = 0; gx < 3; gx++) c.drawCircle(x(34 + gx * 16), y(52 + gy * 14), d(4.5f), solid);
                    break;
                case ANGLE:
                    c.drawLine(x(16), y(84), x(88), y(84), line); c.drawLine(x(16), y(84), x(70), y(18), line);
                    c.drawArc(r(-14, 54, 46, 114), -50, 50, false, line);
                    break;
                case BISECT:
                    c.drawLine(x(14), y(86), x(88), y(86), line); c.drawLine(x(14), y(86), x(56), y(14), line);
                    c.drawLine(x(14), y(86), x(86), y(44), line); c.drawCircle(x(86), y(44), d(7), solid);
                    break;
                case PERP:
                    c.drawLine(x(10), y(78), x(90), y(78), line); c.drawLine(x(52), y(78), x(52), y(24), line);
                    c.drawCircle(x(52), y(20), d(8), solid); c.drawLine(x(52), y(66), x(64), y(66), line); c.drawLine(x(64), y(66), x(64), y(78), line);
                    break;
                case OFFSETPT:
                    c.drawLine(x(10), y(70), x(90), y(70), line); c.drawCircle(x(10), y(70), d(6), solid); c.drawCircle(x(90), y(70), d(6), solid);
                    c.drawLine(x(58), y(70), x(58), y(30), line); c.drawLine(x(50), y(38), x(58), y(30), line); c.drawLine(x(66), y(38), x(58), y(30), line);
                    c.drawCircle(x(58), y(20), d(8), solid);
                    break;
                case EXTEND:
                    c.drawCircle(x(14), y(70), d(7), solid); c.drawCircle(x(48), y(52), d(7), solid);
                    c.drawLine(x(14), y(70), x(48), y(52), line);
                    for (int k = 0; k < 3; k++) c.drawLine(x(56 + k * 12), y(48 - k * 6.4f), x(62 + k * 12), y(44.8f - k * 6.4f), line);
                    c.drawCircle(x(88), y(30), d(7), solid);
                    break;
                case DIVIDE:
                    c.drawLine(x(10), y(50), x(90), y(50), line);
                    for (int k = 0; k < 5; k++) c.drawCircle(x(10 + k * 20), y(50), d(k == 0 || k == 4 ? 8 : 5), solid);
                    break;
                case CROSS:
                    c.drawLine(x(12), y(16), x(88), y(84), line); c.drawLine(x(12), y(84), x(88), y(16), line);
                    c.drawCircle(x(50), y(50), d(9), solid);
                    break;
                case POLAR:
                    c.drawCircle(x(22), y(78), d(8), solid); c.drawLine(x(22), y(78), x(22), y(14), line);
                    c.drawLine(x(22), y(78), x(82), y(32), line); c.drawCircle(x(82), y(32), d(8), solid);
                    c.drawArc(r(2, 42, 42, 114), -90, 52, false, line);
                    break;
                case FWD:
                    c.drawCircle(x(14), y(84), d(7), solid); c.drawCircle(x(86), y(84), d(7), solid);
                    c.drawLine(x(14), y(84), x(86), y(84), line);
                    c.drawLine(x(14), y(84), x(50), y(20), line); c.drawLine(x(86), y(84), x(50), y(20), line);
                    c.drawCircle(x(50), y(18), d(8), solid);
                    break;
                case DISTX:
                    c.drawCircle(x(30), y(60), d(26), line); c.drawCircle(x(70), y(60), d(26), line);
                    c.drawCircle(x(50), y(42), d(7), solid);
                    break;
                case AREACUT:
                    c.drawRect(r(12, 16, 88, 84), line);
                    c.drawLine(x(46), y(16), x(62), y(84), line);
                    c.drawRect(r(12, 16, 46, 84), fillLight);
                    break;
                case VOLUME: {
                    Path v = new Path();
                    v.moveTo(x(10), y(70)); v.lineTo(x(30), y(40)); v.lineTo(x(50), y(56)); v.lineTo(x(70), y(28)); v.lineTo(x(90), y(60));
                    c.drawPath(v, line);
                    c.drawLine(x(10), y(70), x(10), y(88), line); c.drawLine(x(90), y(60), x(90), y(88), line); c.drawLine(x(10), y(88), x(90), y(88), line);
                    break;
                }
                case GLOBE:
                    c.drawCircle(x(50), y(50), d(38), line); c.drawOval(r(32, 12, 68, 88), line);
                    c.drawLine(x(12), y(50), x(88), y(50), line);
                    break;
                case SCALE:
                    c.drawRect(r(8, 38, 92, 62), line);
                    for (int k = 0; k < 6; k++) c.drawLine(x(18 + k * 14), y(38), x(18 + k * 14), y(k % 2 == 0 ? 54 : 48), line);
                    break;
                case CURVE:
                    c.drawArc(r(10, 30, 130, 150), 180, 90, false, line);
                    c.drawLine(x(10), y(90), x(10), y(78), line); c.drawLine(x(70), y(30), x(90), y(30), line);
                    c.drawCircle(x(10), y(90), d(6), solid); c.drawCircle(x(90), y(30), d(6), solid);
                    break;
                case CALIB:   // control network: triangle with marks, arrow to the local grid
                    c.drawLine(x(18), y(78), x(50), y(18), line); c.drawLine(x(50), y(18), x(82), y(78), line); c.drawLine(x(82), y(78), x(18), y(78), line);
                    c.drawCircle(x(18), y(78), d(10), solid); c.drawCircle(x(50), y(18), d(10), solid); c.drawCircle(x(82), y(78), d(10), solid);
                    c.drawLine(x(50), y(46), x(50), y(64), line); c.drawLine(x(41), y(55), x(59), y(55), line);
                    break;
                case LAYERS: {  // stacked sheets
                    for (int k = 0; k < 3; k++) {
                        float o = k * 16;
                        Path sheet = new Path();
                        sheet.moveTo(x(50), y(14 + o)); sheet.lineTo(x(88), y(32 + o)); sheet.lineTo(x(50), y(50 + o)); sheet.lineTo(x(12), y(32 + o)); sheet.close();
                        c.drawPath(sheet, k == 0 ? solid : line);
                    }
                    break;
                }
                case ROAD: {  // road in perspective with centre dashes
                    c.drawLine(x(36), y(12), x(14), y(88), line);
                    c.drawLine(x(64), y(12), x(86), y(88), line);
                    c.drawLine(x(50), y(14), x(50), y(28), line);
                    c.drawLine(x(50), y(42), x(50), y(58), line);
                    c.drawLine(x(50), y(72), x(50), y(88), line);
                    break;
                }
                case POLYGON:
                    c.drawLine(x(14), y(70), x(34), y(18), line); c.drawLine(x(34), y(18), x(86), y(30), line);
                    c.drawLine(x(86), y(30), x(70), y(84), line); c.drawLine(x(70), y(84), x(14), y(70), line);
                    c.drawCircle(x(14), y(70), d(8), solid); c.drawCircle(x(34), y(18), d(8), solid);
                    c.drawCircle(x(86), y(30), d(8), solid); c.drawCircle(x(70), y(84), d(8), solid);
                    break;
                case CONVERT:
                    c.drawLine(x(10), y(32), x(86), y(32), line); c.drawLine(x(70), y(16), x(86), y(32), line); c.drawLine(x(70), y(48), x(86), y(32), line);
                    c.drawLine(x(90), y(70), x(14), y(70), line); c.drawLine(x(30), y(54), x(14), y(70), line); c.drawLine(x(30), y(86), x(14), y(70), line);
                    break;
                case SAT: case TOOLS_TAB:
                    if (g == G.SAT) {
                        c.drawRect(r(38, 38, 62, 62), solid);
                        c.drawRect(r(6, 42, 30, 58), line); c.drawRect(r(70, 42, 94, 58), line);
                        c.drawLine(x(30), y(50), x(38), y(50), line); c.drawLine(x(62), y(50), x(70), y(50), line);
                        c.drawArc(r(30, 64, 70, 96), 20, 140, false, line);
                    } else {
                        c.drawRoundRect(r(12, 6, 88, 94), d(8), d(8), line);
                        c.drawLine(x(30), y(30), x(70), y(30), line); c.drawLine(x(50), y(14), x(50), y(46), line);
                        c.drawLine(x(30), y(70), x(70), y(70), line);
                    }
                    break;
                case INFO:
                    c.drawCircle(x(50), y(50), d(42), line);
                    c.drawCircle(x(50), y(28), d(6), solid);
                    c.drawLine(x(50), y(44), x(50), y(76), line);
                    break;
                case CMD:
                    c.drawRoundRect(r(6, 14, 94, 86), d(8), d(8), line);
                    c.drawLine(x(22), y(36), x(40), y(50), line); c.drawLine(x(40), y(50), x(22), y(64), line);
                    c.drawLine(x(50), y(66), x(76), y(66), line);
                    break;
                case SYNC:
                    arcArrow(c, 190, 135);
                    arcArrow(c, 10, 135);
                    break;
            }
        }

        /** Arc of radius 32 round the centre with a filled arrow head at its end (angles clockwise, degrees). */
        private void arcArrow(Canvas c, float start, float sweep) {
            c.drawArc(r(18, 18, 82, 82), start, sweep - 12, false, line);
            double a = Math.toRadians(start + sweep);
            float ex = 50 + 32 * (float) Math.cos(a), ey = 50 + 32 * (float) Math.sin(a);
            float tx = -(float) Math.sin(a), ty = (float) Math.cos(a);       // direction of travel
            float bx = ex - tx * 14, by = ey - ty * 14;                       // base centre of the head
            Path h = new Path();
            h.moveTo(x(ex + tx * 2), y(ey + ty * 2));
            h.lineTo(x(bx - ty * 10), y(by + tx * 10));
            h.lineTo(x(bx + ty * 10), y(by - tx * 10));
            h.close();
            c.drawPath(h, solid);
        }

        private void pin(Canvas c, float cx, float top, float w) {
            Path p = new Path();
            float rr = w / 2f;
            p.addCircle(x(cx), y(top + rr), d(rr), Path.Direction.CW);
            c.drawPath(p, solid);
            Path tip = new Path();
            tip.moveTo(x(cx - rr * 0.82f), y(top + rr * 1.5f));
            tip.lineTo(x(cx), y(top + w * 1.9f));
            tip.lineTo(x(cx + rr * 0.82f), y(top + rr * 1.5f));
            tip.close();
            c.drawPath(tip, solid);
            Paint hole = new Paint(Paint.ANTI_ALIAS_FLAG);
            hole.setColor(colors == null ? 0xFF333333 : colors[1]);
            c.drawCircle(x(cx), y(top + rr), d(rr * 0.42f), hole);
        }

        @Override public void setAlpha(int a) {}
        @Override public void setColorFilter(ColorFilter cf) {}
        @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
    }
}
