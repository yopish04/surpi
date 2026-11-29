//! Drawing strings by their style: lines with patterns and weights, markers (points),
//! filled polygons, direction arrows and text labels (D1, Z, string/segment numbers).

use crate::app::*;
use crate::model::*;
use crate::styles::*;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

const SELECT_ACTIVE: Color32 = Color32::from_rgb(255, 0, 255);

/// A polyline with a dash pattern (pixel lengths: on, off, ...).
pub fn dashed_line(painter: &egui::Painter, pts: &[Pos2], stroke: Stroke, dashes: &[f32]) {
    if pts.len() < 2 {
        return;
    }
    if dashes.is_empty() {
        painter.add(Shape::line(pts.to_vec(), stroke));
        return;
    }
    let mut idx = 0usize;
    let mut left = dashes[0];
    let mut on = true;
    let mut cur: Vec<Pos2> = vec![pts[0]];
    for w in pts.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut seg = (b - a).length();
        while seg > 1e-3 {
            let step = left.min(seg);
            let dir = (b - a) / seg;
            let p = a + dir * step;
            if on {
                cur.push(p);
            }
            seg -= step;
            left -= step;
            a = p;
            if left <= 1e-3 {
                if on && cur.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut cur), stroke));
                }
                cur.clear();
                on = !on;
                idx = (idx + 1) % dashes.len();
                left = dashes[idx];
                if on {
                    cur.push(a);
                }
            }
        }
    }
    if on && cur.len() >= 2 {
        painter.add(Shape::line(cur, stroke));
    }
}

pub fn draw_marker(painter: &egui::Painter, p: Pos2, m: Marker, size: f32, col: Color32) {
    let h = size / 2.0;
    let s = Stroke::new(1.2_f32, col);
    match m {
        Marker::Plus => {
            painter.line_segment([p - Vec2::new(h, 0.0), p + Vec2::new(h, 0.0)], s);
            painter.line_segment([p - Vec2::new(0.0, h), p + Vec2::new(0.0, h)], s);
        }
        Marker::Cross => {
            painter.line_segment([p - Vec2::new(h, h), p + Vec2::new(h, h)], s);
            painter.line_segment([p - Vec2::new(h, -h), p + Vec2::new(h, -h)], s);
        }
        Marker::Star => {
            draw_marker(painter, p, Marker::Plus, size, col);
            draw_marker(painter, p, Marker::Cross, size * 0.8, col);
        }
        Marker::Dot => {
            painter.circle_filled(p, 1.6, col);
        }
        Marker::Circle => {
            painter.circle_stroke(p, h, s);
        }
        Marker::FilledCircle => {
            painter.circle_filled(p, h, col);
        }
        Marker::CircleDot => {
            painter.circle_stroke(p, h, s);
            painter.circle_filled(p, 1.3, col);
        }
        Marker::Triangle | Marker::TriangleDot => {
            let pts = vec![p + Vec2::new(0.0, -h), p + Vec2::new(h, h * 0.8), p + Vec2::new(-h, h * 0.8)];
            painter.add(Shape::closed_line(pts, s));
            if m == Marker::TriangleDot {
                painter.circle_filled(p + Vec2::new(0.0, h * 0.2), 1.2, col);
            }
        }
        Marker::Square => {
            painter.rect_stroke(Rect::from_center_size(p, Vec2::splat(size)), 0.0, s, egui::StrokeKind::Middle);
        }
        Marker::FilledSquare => {
            painter.rect_filled(Rect::from_center_size(p, Vec2::splat(size)), 0.0, col);
        }
        Marker::Diamond => {
            let pts = vec![p + Vec2::new(0.0, -h), p + Vec2::new(h, 0.0), p + Vec2::new(0.0, h), p + Vec2::new(-h, 0.0)];
            painter.add(Shape::closed_line(pts, s));
        }
    }
}

fn cross(o: Pos2, a: Pos2, b: Pos2) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// Triangles filling a simple polygon (ear clipping), as index triples.
pub fn ear_clip(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n).map(|i| { let j = (i + 1) % n; pts[i].x * pts[j].y - pts[j].x * pts[i].y }).sum();
    let ccw = area > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for k in 0..m {
            let (i0, i1, i2) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (pts[i0], pts[i1], pts[i2]);
            let cr = cross(a, b, c);
            if (ccw && cr <= 0.0) || (!ccw && cr >= 0.0) {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == i0 || j == i1 || j == i2 {
                    return false;
                }
                let p = pts[j];
                let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
                if ccw {
                    d1 > 0.0 && d2 > 0.0 && d3 > 0.0
                } else {
                    d1 < 0.0 && d2 < 0.0 && d3 < 0.0
                }
            });
            if inside {
                continue;
            }
            out.push([i0, i1, i2]);
            idx.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            // not a simple polygon: fan the rest
            for k in 1..idx.len() - 1 {
                out.push([idx[0], idx[k], idx[k + 1]]);
            }
            return out;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

impl App {
    /// The styles a layer is drawn with: a chosen file for all layers, else the layer's own
    /// (named in its file's header), else the default styles.
    pub fn styles_for<'a>(&'a self, l: &'a Layer) -> &'a StyleSet {
        if let Some(o) = &self.styles_override {
            return o;
        }
        match &l.styles {
            Some(s) => s,
            None => &self.styles_default,
        }
    }

    /// Keep colours visible on the current background (as the original's window contrast does).
    fn contrast(&self, c: Color32) -> Color32 {
        let lum = c.r() as u32 + c.g() as u32 + c.b() as u32;
        if self.black_bg && lum < 60 {
            Color32::WHITE
        } else if !self.black_bg && lum > 700 {
            Color32::BLACK
        } else {
            c
        }
    }

    pub fn draw_styled_strings(&self, painter: &egui::Painter, c: Pos2) {
        let font = egui::FontId::proportional(10.5);
        for (li, l) in self.layers.iter().enumerate() {
            if !l.visible {
                continue;
            }
            let set = self.styles_for(l);
            // very large layers are on the graphics card; only the selected segment is drawn here
            let big = self.is_big_strings(l);
            let mut segno: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
            for (si, s) in l.segments.iter().enumerate() {
                let st = set.for_string(s.string);
                let sn = {
                    let e = segno.entry(s.string).or_insert(0);
                    *e += 1;
                    *e
                };
                let selected = self.sel.map(|x| x.layer == li && x.seg == si).unwrap_or(false);
                if big && !selected {
                    continue;
                }
                let col = if selected { SELECT_ACTIVE } else { self.contrast(st.color) };
                let pts: Vec<Pos2> = s.pts.iter().map(|p| self.cam.project(&p.p, c).0).collect();
                // filled polygon
                if st.polygon && s.is_closed() && pts.len() >= 4 {
                    let ring = &pts[..pts.len() - 1];
                    let face = self.contrast(st.face);
                    let a = (st.face_alpha * 255.0) as u8;
                    let fc = Color32::from_rgba_unmultiplied(face.r(), face.g(), face.b(), a.max(40));
                    let mut mesh = egui::Mesh::default();
                    for p in ring {
                        mesh.colored_vertex(*p, fc);
                    }
                    for t in ear_clip(ring) {
                        mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
                    }
                    painter.add(Shape::mesh(mesh));
                }
                // lines
                let weight = st.weight * if selected { 2.0 } else { 1.0 };
                if (st.line || st.polygon || st.arrow) && pts.len() >= 2 {
                    dashed_line(painter, &pts, Stroke::new(weight.max(1.0), col), st.pattern.dashes());
                }
                if st.arrow {
                    for w in pts.windows(2) {
                        let d = w[1] - w[0];
                        let len = d.length();
                        if len < 14.0 {
                            continue;
                        }
                        let dir = d / len;
                        let m = w[0] + d * 0.5;
                        let nrm = Vec2::new(-dir.y, dir.x);
                        let tip = m + dir * 5.0;
                        let tri = vec![tip, m - dir * 4.0 + nrm * 4.0, m - dir * 4.0 - nrm * 4.0];
                        painter.add(Shape::convex_polygon(tri, col, Stroke::NONE));
                    }
                }
                // markers (points): by style, the Markers switch, a selected or single point
                if st.markers || self.show_markers || selected || pts.len() == 1 {
                    let size = st.marker_px();
                    for p in &pts {
                        draw_marker(painter, *p, st.marker, size, col);
                    }
                }
                // labels from the style
                if !st.labels.is_empty() {
                    for (k, p) in s.pts.iter().enumerate() {
                        let mut parts = Vec::new();
                        for f in &st.labels {
                            match f {
                                LabelField::D(n) => {
                                    if let Some(v) = p.desc.split(',').nth(n - 1).map(|v| v.trim()).filter(|v| !v.is_empty()) {
                                        parts.push(v.to_string());
                                    }
                                }
                                LabelField::X => parts.push(format!("{:.3}", p.p.x)),
                                LabelField::Y => parts.push(format!("{:.3}", p.p.y)),
                                LabelField::Z => parts.push(format!("{:.3}", p.p.z)),
                                LabelField::StringSegment if k == 0 => parts.push(format!("{}.{}", s.string, sn)),
                                LabelField::StringNo if k == 0 => parts.push(s.string.to_string()),
                                _ => {}
                            }
                        }
                        if !parts.is_empty() {
                            painter.text(pts[k] + Vec2::new(4.0, -2.0), egui::Align2::LEFT_BOTTOM, parts.join(" "), font.clone(), col);
                        }
                    }
                }
                // labels switched on from the toolbar
                if self.show_numbers {
                    if let Some(p) = pts.first() {
                        painter.text(*p + Vec2::new(4.0, -4.0), egui::Align2::LEFT_BOTTOM, s.string.to_string(), egui::FontId::proportional(11.0), col);
                    }
                }
                if self.show_desc || self.show_x || self.show_y || self.show_z {
                    let text_col = if self.black_bg { Color32::WHITE } else { Color32::BLACK };
                    for (k, p) in s.pts.iter().enumerate() {
                        let mut parts: Vec<String> = Vec::new();
                        if self.show_y {
                            parts.push(format!("{:.3}", p.p.y));
                        }
                        if self.show_x {
                            parts.push(format!("{:.3}", p.p.x));
                        }
                        if self.show_z {
                            parts.push(format!("{:.3}", p.p.z));
                        }
                        if self.show_desc {
                            if let Some(d1) = p.desc.split(',').next().filter(|d| !d.is_empty()) {
                                parts.push(d1.to_string());
                            }
                        }
                        if !parts.is_empty() {
                            painter.text(pts[k] + Vec2::new(4.0, 2.0), egui::Align2::LEFT_TOP, parts.join("  "), font.clone(), text_col);
                        }
                    }
                }
            }
        }
    }

    /// The legend: every string number in the active layer with its style.
    pub fn legend_window(&mut self, ctx: &egui::Context) {
        if !self.legend {
            return;
        }
        let mut open = true;
        let Some(l) = self.layers.get(self.active) else { return };
        let set = self.styles_for(l);
        let title = format!("Legend - {}", set.name);
        let mut rows: Vec<(u32, Style)> = l.string_numbers().into_iter().map(|n| (n, set.for_string(n).clone())).collect();
        rows.truncate(500);
        let bg = if self.black_bg { Color32::BLACK } else { Color32::WHITE };
        egui::Window::new(title).open(&mut open).default_size([380.0, 320.0]).show(ctx, |ui| {
            if rows.is_empty() {
                ui.label("The active layer has no strings.");
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("legend").striped(true).num_columns(4).show(ui, |ui| {
                    ui.label(egui::RichText::new("String").strong());
                    ui.label(egui::RichText::new("Shown as").strong());
                    ui.label(egui::RichText::new("Sample").strong());
                    ui.label(egui::RichText::new("Label").strong());
                    ui.end_row();
                    for (n, st) in &rows {
                        ui.label(n.to_string());
                        ui.label(st.kind());
                        let (r, _) = ui.allocate_exact_size(Vec2::new(60.0, 16.0), egui::Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(r, 0.0, bg);
                        let col = self.contrast(st.color);
                        if st.polygon {
                            let face = self.contrast(st.face);
                            p.rect_filled(r.shrink(3.0), 0.0, Color32::from_rgba_unmultiplied(face.r(), face.g(), face.b(), (st.face_alpha * 255.0) as u8));
                        }
                        if st.line || st.polygon || st.arrow {
                            dashed_line(p, &[r.left_center() + Vec2::new(4.0, 0.0), r.right_center() - Vec2::new(4.0, 0.0)], Stroke::new(st.weight.max(1.0), col), st.pattern.dashes());
                        }
                        if st.markers {
                            draw_marker(p, r.center(), st.marker, st.marker_px(), col);
                        }
                        ui.label(&st.label);
                        ui.end_row();
                    }
                });
            });
        });
        self.legend = open;
    }

    /// Find and load the styles file a layer's header names (cached by path).
    pub fn attach_styles(&mut self, li: usize) {
        let name = self.layers[li].header.styles.clone();
        if name.trim().is_empty() {
            return;
        }
        let dir = self.layers[li].path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf());
        match resolve(&name, dir.as_deref(), &self.folder) {
            Some(p) => {
                let set = match self.style_cache.get(&p) {
                    Some(s) => s.clone(),
                    None => match StyleSet::load(&p) {
                        Some(s) => {
                            let rc = std::rc::Rc::new(s);
                            self.style_cache.insert(p.clone(), rc.clone());
                            rc
                        }
                        None => return,
                    },
                };
                self.layers[li].styles = Some(set);
                self.msg(format!("Styles file {}", p.display()));
            }
            None => self.msg(format!("Styles file {} not found - using {}", name, self.styles_default.name)),
        }
    }
}
