package id.survey.rover.core;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * DXF (ASCII) reading for a base map and writing for export.
 * Read: LINE, LWPOLYLINE (with bulges), POLYLINE/VERTEX, POINT, TEXT, MTEXT, CIRCLE, ARC, and INSERT of
 * blocks (position, scale, rotation). DXF X = Easting, Y = Northing; coordinates are used as they are, in the
 * job grid. Write: AutoCAD R12 (readable by every CAD / GIS program).
 */
public final class Dxf {

    /** One drawing element. ne = {n0, e0, n1, e1, ...}; a POINT has one vertex; a TEXT has text != null. */
    public static final class Shape {
        public String layer = "0";
        public double[] ne;
        public boolean closed;
        public String text;
        public double textHeight;
        public double minN, minE, maxN, maxE;

        void bounds() {
            minN = minE = Double.MAX_VALUE; maxN = maxE = -Double.MAX_VALUE;
            for (int i = 0; i + 1 < ne.length; i += 2) {
                minN = Math.min(minN, ne[i]); maxN = Math.max(maxN, ne[i]);
                minE = Math.min(minE, ne[i + 1]); maxE = Math.max(maxE, ne[i + 1]);
            }
        }
        public int vertices() { return ne.length / 2; }
    }

    public static final class Drawing {
        public final List<Shape> shapes = new ArrayList<>();
        public final Map<String, Integer> layers = new LinkedHashMap<>();   // layer -> element count
        public double minN = Double.MAX_VALUE, minE = Double.MAX_VALUE, maxN = -Double.MAX_VALUE, maxE = -Double.MAX_VALUE;
        public int skipped;          // unsupported entities (hatch, dimension, 3D faces, ...)

        void add(Shape s) {
            if (s.ne == null || s.ne.length < 2) return;
            for (double v : s.ne) if (Double.isNaN(v) || Double.isInfinite(v)) return;
            s.bounds();
            shapes.add(s);
            Integer c = layers.get(s.layer);
            layers.put(s.layer, c == null ? 1 : c + 1);
            minN = Math.min(minN, s.minN); maxN = Math.max(maxN, s.maxN);
            minE = Math.min(minE, s.minE); maxE = Math.max(maxE, s.maxE);
        }

        public boolean isEmpty() { return shapes.isEmpty(); }

        public String describe() {
            int pts = 0, lines = 0, texts = 0;
            for (Shape s : shapes) { if (s.text != null) texts++; else if (s.vertices() == 1) pts++; else lines++; }
            return String.format(Locale.US, "%d garis, %d titik, %d teks, %d layer%s", lines, pts, texts, layers.size(),
                    skipped > 0 ? ", " + skipped + " objek tidak didukung dilewati" : "");
        }
    }

    // ------------------------------------------------------------------ reading
    private static final int MAX_VERTICES = 1_500_000;

    private static final class Pair { int code; String value; }

    private static final class Reader {
        final String[] lines; int i = 0;
        Reader(String text) { lines = text.split("\r\n|\n|\r", -1); }
        Pair next() {
            while (i + 1 < lines.length) {
                String c = lines[i].trim(), v = lines[i + 1];
                i += 2;
                try { Pair p = new Pair(); p.code = Integer.parseInt(c); p.value = v.trim(); return p; }
                catch (NumberFormatException e) { i--; }   // resynchronise on a broken line
            }
            return null;
        }
    }

    /** Raw entity: its group codes in order. */
    private static final class Ent {
        String type;
        final List<Pair> g = new ArrayList<>();
        String str(int code, String d) { for (Pair p : g) if (p.code == code) return p.value; return d; }
        double num(int code, double d) {
            for (Pair p : g) if (p.code == code) try { return Double.parseDouble(p.value); } catch (NumberFormatException e) { return d; }
            return d;
        }
        int inum(int code, int d) { return (int) num(code, d); }
    }

    private static final class Block { double bx, by; final List<Ent> ents = new ArrayList<>(); }

    public static Drawing read(byte[] data) {
        if (data.length > 22 && new String(data, 0, 22, StandardCharsets.ISO_8859_1).startsWith("AutoCAD Binary DXF"))
            throw new IllegalArgumentException("DXF biner belum didukung; simpan ulang sebagai DXF ASCII");
        String text = new String(data, StandardCharsets.UTF_8);
        if (text.indexOf('�') >= 0) text = new String(data, StandardCharsets.ISO_8859_1);
        Reader r = new Reader(text);
        Map<String, Block> blocks = new LinkedHashMap<>();
        List<Ent> entities = new ArrayList<>();
        String section = "";
        Block curBlock = null;
        Ent cur = null;
        List<Ent> target = null;
        Pair p;
        while ((p = r.next()) != null) {
            if (p.code == 0) {
                if (cur != null && target != null) target.add(cur);
                cur = null;
                String v = p.value;
                if (v.equals("SECTION")) {
                    Pair n = r.next();
                    section = n != null && n.code == 2 ? n.value : "";
                    target = null;
                    continue;
                }
                if (v.equals("ENDSEC")) { section = ""; target = null; continue; }
                if (v.equals("EOF")) break;
                if (section.equals("BLOCKS")) {
                    if (v.equals("BLOCK")) {
                        curBlock = new Block();
                        Ent head = new Ent(); head.type = "BLOCK";
                        // read the block header up to its first entity
                        Pair q;
                        int mark;
                        while (true) {
                            mark = r.i;
                            q = r.next();
                            if (q == null || q.code == 0) { r.i = mark; break; }
                            head.g.add(q);
                        }
                        curBlock.bx = head.num(10, 0); curBlock.by = head.num(20, 0);
                        blocks.put(head.str(2, ""), curBlock);
                        target = curBlock.ents;
                        continue;
                    }
                    if (v.equals("ENDBLK")) { curBlock = null; target = null; continue; }
                    if (curBlock == null) continue;
                    target = curBlock.ents;
                } else if (section.equals("ENTITIES")) {
                    target = entities;
                } else {
                    continue;
                }
                cur = new Ent();
                cur.type = v;
            } else if (cur != null) {
                cur.g.add(p);
            }
        }
        if (cur != null && target != null) target.add(cur);

        Drawing d = new Drawing();
        int[] budget = {MAX_VERTICES};
        emit(d, entities, blocks, new double[]{1, 0, 0, 1, 0, 0}, null, 0, budget);
        return d;
    }

    /** Transform (a, b, c, dd, tx, ty): x' = a x + c y + tx, y' = b x + dd y + ty. */
    private static void emit(Drawing d, List<Ent> ents, Map<String, Block> blocks, double[] t, String parentLayer, int depth, int[] budget) {
        for (int k = 0; k < ents.size(); k++) {
            if (budget[0] <= 0) return;
            Ent e = ents.get(k);
            String layer = e.str(8, "0");
            if (layer.equals("0") && parentLayer != null) layer = parentLayer;
            switch (e.type) {
                case "LINE":
                    d.add(shape(layer, t, budget, new double[]{e.num(10, Double.NaN), e.num(20, Double.NaN), e.num(11, Double.NaN), e.num(21, Double.NaN)}, false));
                    break;
                case "POINT":
                    d.add(shape(layer, t, budget, new double[]{e.num(10, Double.NaN), e.num(20, Double.NaN)}, false));
                    break;
                case "LWPOLYLINE": {
                    List<double[]> v = new ArrayList<>();   // x, y, bulge
                    double[] curV = null;
                    for (Pair g : e.g) {
                        if (g.code == 10) { curV = new double[]{parse(g.value), Double.NaN, 0}; v.add(curV); }
                        else if (g.code == 20 && curV != null) curV[1] = parse(g.value);
                        else if (g.code == 42 && curV != null) curV[2] = parse(g.value);
                    }
                    boolean closed = (e.inum(70, 0) & 1) != 0;
                    d.add(shape(layer, t, budget, bulged(v, closed), closed));
                    break;
                }
                case "POLYLINE": {
                    int flags = e.inum(70, 0);
                    if ((flags & (16 | 64)) != 0) { d.skipped++; k = endOfPolyline(ents, k); break; }
                    List<double[]> v = new ArrayList<>();
                    int j = k + 1;
                    for (; j < ents.size() && ents.get(j).type.equals("VERTEX"); j++) {
                        Ent vx = ents.get(j);
                        v.add(new double[]{vx.num(10, Double.NaN), vx.num(20, Double.NaN), vx.num(42, 0)});
                    }
                    if (j < ents.size() && ents.get(j).type.equals("SEQEND")) j++;
                    boolean closed = (flags & 1) != 0;
                    d.add(shape(layer, t, budget, bulged(v, closed), closed));
                    k = j - 1;
                    break;
                }
                case "CIRCLE": {
                    double cx = e.num(10, Double.NaN), cy = e.num(20, Double.NaN), rr = e.num(40, Double.NaN);
                    d.add(shape(layer, t, budget, arc(cx, cy, rr, 0, 2 * Math.PI, 48), true));
                    break;
                }
                case "ARC": {
                    double cx = e.num(10, Double.NaN), cy = e.num(20, Double.NaN), rr = e.num(40, Double.NaN);
                    double a0 = Math.toRadians(e.num(50, 0)), a1 = Math.toRadians(e.num(51, 360));
                    double sweep = a1 - a0;
                    while (sweep <= 0) sweep += 2 * Math.PI;
                    d.add(shape(layer, t, budget, arc(cx, cy, rr, a0, sweep, Math.max(4, (int) (sweep / (2 * Math.PI) * 48))), false));
                    break;
                }
                case "TEXT":
                case "MTEXT": {
                    String s = e.str(1, "");
                    StringBuilder more = new StringBuilder();
                    for (Pair g : e.g) if (g.code == 3) more.append(g.value);
                    s = cleanText(more + s);
                    if (s.isEmpty()) break;
                    double x = e.num(10, Double.NaN), y = e.num(20, Double.NaN);
                    if (e.type.equals("TEXT") && (e.inum(72, 0) != 0 || e.inum(73, 0) != 0) && !Double.isNaN(e.num(11, Double.NaN))) {
                        x = e.num(11, x); y = e.num(21, y);
                    }
                    Shape sh = shape(layer, t, budget, new double[]{x, y}, false);
                    sh.text = s;
                    sh.textHeight = e.num(40, 1) * Math.hypot(t[0], t[1]);
                    d.add(sh);
                    break;
                }
                case "INSERT": {
                    Block b = blocks.get(e.str(2, ""));
                    if (b == null || depth > 6) { d.skipped++; break; }
                    double sx = e.num(41, 1), sy = e.num(42, 1), rot = Math.toRadians(e.num(50, 0));
                    double ix = e.num(10, 0), iy = e.num(20, 0);
                    double cr = Math.cos(rot), sr = Math.sin(rot);
                    // local: scale, then rotate, then move to the insertion point (block base point to origin first)
                    double la = sx * cr, lb = sx * sr, lc = -sy * sr, ld = sy * cr;
                    double ltx = ix - (la * b.bx + lc * b.by), lty = iy - (lb * b.bx + ld * b.by);
                    double[] nt = {
                            t[0] * la + t[2] * lb, t[1] * la + t[3] * lb,
                            t[0] * lc + t[2] * ld, t[1] * lc + t[3] * ld,
                            t[0] * ltx + t[2] * lty + t[4], t[1] * ltx + t[3] * lty + t[5]};
                    emit(d, b.ents, blocks, nt, layer, depth + 1, budget);
                    break;
                }
                case "VERTEX": case "SEQEND": case "ATTRIB": case "ATTDEF":
                    break;
                default:
                    d.skipped++;
            }
        }
    }

    private static int endOfPolyline(List<Ent> ents, int k) {
        int j = k + 1;
        while (j < ents.size() && ents.get(j).type.equals("VERTEX")) j++;
        if (j < ents.size() && ents.get(j).type.equals("SEQEND")) j++;
        return j - 1;
    }

    private static double parse(String s) {
        try { return Double.parseDouble(s); } catch (NumberFormatException e) { return Double.NaN; }
    }

    /** Vertices with bulges (x, y, bulge) to plain x, y with arc segments filled in. */
    private static double[] bulged(List<double[]> v, boolean closed) {
        List<Double> out = new ArrayList<>();
        int n = v.size();
        for (int i = 0; i < n; i++) {
            double[] a = v.get(i);
            out.add(a[0]); out.add(a[1]);
            boolean last = i == n - 1;
            if (last && !closed) break;
            double[] b = v.get(last ? 0 : i + 1);
            double bulge = a[2];
            if (Math.abs(bulge) < 1e-9) continue;
            double theta = 4 * Math.atan(bulge);              // included angle, + = counter-clockwise
            double chord = Math.hypot(b[0] - a[0], b[1] - a[1]);
            if (chord < 1e-12) continue;
            double rr = chord / (2 * Math.sin(Math.abs(theta) / 2));
            double mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
            double h = Math.sqrt(Math.max(0, rr * rr - chord * chord / 4));
            double ux = (b[0] - a[0]) / chord, uy = (b[1] - a[1]) / chord;
            // centre is to the left of the chord for a CCW arc smaller than a half circle
            double side = (bulge > 0) == (Math.abs(theta) < Math.PI) ? 1 : -1;
            double cx = mx - uy * h * side, cy = my + ux * h * side;
            double a0 = Math.atan2(a[1] - cy, a[0] - cx);
            int seg = Math.max(2, (int) Math.ceil(Math.abs(theta) / (Math.PI / 24)));
            for (int s = 1; s < seg; s++) {
                double ang = a0 + theta * s / seg;
                out.add(cx + rr * Math.cos(ang)); out.add(cy + rr * Math.sin(ang));
            }
        }
        double[] r = new double[out.size()];
        for (int i = 0; i < r.length; i++) r[i] = out.get(i);
        return r;
    }

    private static double[] arc(double cx, double cy, double rr, double a0, double sweep, int seg) {
        double[] r = new double[(seg + 1) * 2];
        for (int s = 0; s <= seg; s++) {
            double ang = a0 + sweep * s / seg;
            r[2 * s] = cx + rr * Math.cos(ang); r[2 * s + 1] = cy + rr * Math.sin(ang);
        }
        return r;
    }

    /** x, y list (DXF order) to a shape in n, e after the block transform. */
    private static Shape shape(String layer, double[] t, int[] budget, double[] xy, boolean closed) {
        Shape s = new Shape();
        s.layer = layer;
        s.closed = closed;
        s.ne = new double[xy.length];
        for (int i = 0; i + 1 < xy.length; i += 2) {
            double x = t[0] * xy[i] + t[2] * xy[i + 1] + t[4];
            double y = t[1] * xy[i] + t[3] * xy[i + 1] + t[5];
            s.ne[i] = y; s.ne[i + 1] = x;
        }
        budget[0] -= xy.length / 2;
        return s;
    }

    /** MTEXT formatting codes removed (\P new line, {\f...;}, \A1; etc.). */
    static String cleanText(String s) {
        String t = s.replace("\\P", " ").replace("\\~", " ");
        t = t.replaceAll("\\\\[A-Za-z][^;\\\\]*;", "").replace("{", "").replace("}", "");
        t = t.replace("%%c", "Ø").replace("%%d", "°").replace("%%p", "±").replace("%%C", "Ø").replace("%%D", "°").replace("%%P", "±");
        return t.trim();
    }

    // ------------------------------------------------------------------ writing (R12)
    public static final class Writer {
        private final StringBuilder sb = new StringBuilder();
        private final java.util.Set<String> layers = new java.util.LinkedHashSet<>();
        private final StringBuilder ent = new StringBuilder();
        private final double textH;

        public Writer(double textHeight) { textH = textHeight; }

        private void g(StringBuilder b, int code, String v) { b.append(code).append("\r\n").append(v).append("\r\n"); }
        private static String f(double v) { return String.format(Locale.US, "%.4f", Double.isNaN(v) ? 0 : v); }

        public static String layerName(String s) {
            String l = s == null ? "" : s.trim().replaceAll("[<>/\\\\\":;?*|=,` ]+", "_");
            return l.isEmpty() ? "TITIK" : l.length() > 60 ? l.substring(0, 60) : l;
        }

        public void point(String layer, String name, double n, double e, double z) {
            layer = layerName(layer); layers.add(layer);
            g(ent, 0, "POINT"); g(ent, 8, layer); g(ent, 10, f(e)); g(ent, 20, f(n)); g(ent, 30, f(z));
            if (name != null && !name.isEmpty()) {
                g(ent, 0, "TEXT"); g(ent, 8, layer); g(ent, 10, f(e + textH * 0.4)); g(ent, 20, f(n + textH * 0.2)); g(ent, 30, f(z));
                g(ent, 40, f(textH)); g(ent, 1, name);
            }
        }

        /** Polyline through {n, e, z} vertices (3D polyline when it has heights). */
        public void polyline(String layer, List<double[]> v, boolean closed) {
            if (v.size() < 2) return;
            layer = layerName(layer); layers.add(layer);
            g(ent, 0, "POLYLINE"); g(ent, 8, layer); g(ent, 66, "1"); g(ent, 10, "0"); g(ent, 20, "0"); g(ent, 30, "0");
            g(ent, 70, String.valueOf((closed ? 1 : 0) | 8));
            for (double[] q : v) {
                g(ent, 0, "VERTEX"); g(ent, 8, layer); g(ent, 10, f(q[1])); g(ent, 20, f(q[0])); g(ent, 30, f(q.length > 2 ? q[2] : 0));
                g(ent, 70, "32");
            }
            g(ent, 0, "SEQEND"); g(ent, 8, layer);
        }

        public String finish() {
            g(sb, 0, "SECTION"); g(sb, 2, "HEADER"); g(sb, 9, "$ACADVER"); g(sb, 1, "AC1009"); g(sb, 0, "ENDSEC");
            g(sb, 0, "SECTION"); g(sb, 2, "TABLES");
            g(sb, 0, "TABLE"); g(sb, 2, "LAYER"); g(sb, 70, String.valueOf(layers.size() + 1));
            int color = 1;
            for (String l : layers) {
                g(sb, 0, "LAYER"); g(sb, 2, l); g(sb, 70, "0"); g(sb, 62, String.valueOf(color)); g(sb, 6, "CONTINUOUS");
                color = color % 6 + 1;
            }
            g(sb, 0, "ENDTAB"); g(sb, 0, "ENDSEC");
            g(sb, 0, "SECTION"); g(sb, 2, "ENTITIES");
            sb.append(ent);
            g(sb, 0, "ENDSEC"); g(sb, 0, "EOF");
            return sb.toString();
        }
    }

    // ------------------------------------------------------------------ KML
    public static String xml(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;");
    }
}
