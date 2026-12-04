package id.survey.rover;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.drawable.Drawable;
import android.view.View;

import java.util.Locale;

import id.survey.rover.core.Nmea;

/**
 * Receiver status in the title bar, as on field controllers: receiver icon (green when linked),
 * satellites used / in view, solution and correction age, HRMS / VRMS.
 */
public class StatusView extends View {
    private final Engine eng;
    private final Paint t = new Paint(Paint.ANTI_ALIAS_FLAG), sol = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float dp;
    private final Drawable devOn, devOff, sat;

    public StatusView(Context c, Engine eng) {
        super(c);
        this.eng = eng;
        dp = c.getResources().getDisplayMetrics().density;
        t.setColor(0xFFE5E9EC); t.setTextSize(12.5f * dp);
        sol.setTextSize(13.5f * dp); sol.setFakeBoldText(true);
        devOn = Icons.glyph(Icons.G.RECEIVER, 0xFF4CD964);
        devOff = Icons.glyph(Icons.G.RECEIVER, 0xFFE5E9EC);
        sat = Icons.glyph(Icons.G.SAT, 0xFFE5E9EC);
    }

    /** Left part (receiver + satellites) or right part was tapped: x in px. */
    public boolean leftHalf(float x) { return x < getWidth() * 0.4f; }

    @Override protected void onDraw(Canvas c) {
        super.onDraw(c);
        Nmea.Fix f = eng.nmea.snapshot();
        boolean fresh = System.currentTimeMillis() - f.ggaAtMs < 3000;
        float h = getHeight(), top = h / 2f - 4 * dp, bot = h / 2f + 13 * dp;
        float x = 0;
        Drawable dev = eng.bt.isConnected() ? devOn : devOff;
        int s = (int) (26 * dp);
        dev.setBounds((int) x, (int) (h / 2 - s / 2f), (int) x + s, (int) (h / 2 + s / 2f));
        dev.draw(c);
        x += s + 6 * dp;
        sat.setBounds((int) x, (int) (h / 2 - s / 2f), (int) x + s, (int) (h / 2 + s / 2f));
        sat.draw(c);
        x += s + 4 * dp;
        c.drawText(fresh ? String.valueOf(f.satsUsed) : "0", x, top, t);
        c.drawText(fresh ? String.valueOf(f.satsInView) : "0", x, bot, t);
        x += 26 * dp;
        String label = fresh ? Nmea.qualityLabel(f.quality) : "No fix";
        sol.setColor(!fresh ? 0xFFE5E9EC : f.quality == Nmea.Q_FIXED ? 0xFF4CD964 : f.quality == Nmea.Q_FLOAT ? 0xFFFFC107 : 0xFFFF7A45);
        c.drawText(label, x, top, sol);
        c.drawText(fresh && !Double.isNaN(f.age) ? String.format(Locale.US, "Age %.0fs", f.age) : "Age --", x, bot, t);
        x += 66 * dp;
        c.drawText(fresh && !Double.isNaN(f.hrms) ? String.format(Locale.US, "H:%.3f", f.hrms) : "H:--", x, top, t);
        c.drawText(fresh && !Double.isNaN(f.vrms) ? String.format(Locale.US, "V:%.3f", f.vrms) : "V:--", x, bot, t);
    }
}
