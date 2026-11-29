//! Graphics tools added with the full toolbars: zoom window, move / insert / break point,
//! three-point angle, and the coordinate grid.

use crate::app::*;
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

impl App {
    /// Zoom by `factor` keeping the point under `p` still.
    pub fn zoom_at(&mut self, p: Pos2, c: Pos2, factor: f64) {
        let z = self.cam.center.z;
        let w0 = self.cam.unproject(p, c, z);
        self.cam.scale = (self.cam.scale * factor).clamp(1e-6, 1e6);
        let w1 = self.cam.unproject(p, c, z);
        if let (Some(a), Some(b)) = (w0, w1) {
            self.cam.center.x += a.x - b.x;
            self.cam.center.y += a.y - b.y;
            self.cam.center.z += a.z - b.z;
        }
    }

    /// Left-drag tools: zoom window and move point.
    pub fn drag_tools(&mut self, resp: &egui::Response, c: Pos2) {
        let started = resp.drag_started_by(egui::PointerButton::Primary);
        let stopped = resp.drag_stopped_by(egui::PointerButton::Primary);
        let origin = resp.ctx.input(|i| i.pointer.press_origin());
        match self.tool {
            Tool::ZoomBox => {
                if started {
                    self.box_start = origin;
                }
                if stopped {
                    if let (Some(a), Some(b)) = (self.box_start.take(), resp.hover_pos().or(resp.interact_pointer_pos())) {
                        let r = Rect::from_two_pos(a, b);
                        if r.width() > 4.0 && r.height() > 4.0 {
                            let z = self.cam.center.z;
                            if let Some(w) = self.cam.unproject(r.center(), c, z) {
                                self.cam.center = w;
                            }
                            let rect = self.last_rect;
                            let f = (rect.width() / r.width()).min(rect.height() / r.height()) as f64;
                            self.cam.scale = (self.cam.scale * f * 0.95).clamp(1e-6, 1e6);
                        }
                    }
                }
            }
            Tool::MovePoint => {
                if started {
                    self.moving = origin.and_then(|o| self.pick(o, c)).filter(|s| {
                        let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
                        origin.map(|o| self.cam.project(&p, c).0.distance(o) < 9.0).unwrap_or(false)
                    });
                    if let Some(s) = self.moving {
                        self.layers[s.layer].push_undo();
                        self.sel = Some(s);
                    }
                }
                if let (Some(s), Some(hp)) = (self.moving, resp.interact_pointer_pos()) {
                    let old = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
                    if let Some(mut w) = self.cam.unproject(hp, c, old.z) {
                        // in plan and 3D the point keeps its height; in a section view it moves in Z too
                        if self.cam.el.to_radians().sin().abs() >= 0.05 {
                            w.z = old.z;
                        }
                        self.set_point(s, w);
                    }
                }
                if stopped {
                    if let Some(s) = self.moving.take() {
                        let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
                        self.msg(format!("Point moved to Y {:.3}  X {:.3}  Z {:.3}", p.y, p.x, p.z));
                    }
                }
            }
            _ => {
                self.box_start = None;
                self.moving = None;
            }
        }
    }

    /// Move one point, keeping a closed segment closed.
    fn set_point(&mut self, s: Sel, w: P3) {
        let seg = &mut self.layers[s.layer].segments[s.seg];
        let closed = seg.is_closed();
        let n = seg.pts.len();
        seg.pts[s.pt].p = w;
        if closed && (s.pt == 0 || s.pt == n - 1) {
            let other = if s.pt == 0 { n - 1 } else { 0 };
            seg.pts[other].p = w;
        }
        self.layers[s.layer].modified = true;
    }

    /// Insert a point on the nearest line under the pointer; Z is interpolated along it.
    pub fn insert_point_at(&mut self, pos: Pos2, c: Pos2) {
        let mut best: Option<(f32, usize, usize, usize, f64)> = None;
        for (li, l) in self.layers.iter().enumerate() {
            if !l.visible || !l.selectable {
                continue;
            }
            for (si, s) in l.segments.iter().enumerate() {
                for (pi, w) in s.pts.windows(2).enumerate() {
                    let a = self.cam.project(&w[0].p, c).0;
                    let b = self.cam.project(&w[1].p, c).0;
                    let ab = b - a;
                    let t = ((pos - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                    let d = (a + ab * t).distance(pos);
                    if d < 6.0 && best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, li, si, pi, t as f64));
                    }
                }
            }
        }
        let Some((_, li, si, pi, t)) = best else {
            self.msg("Click on a line to insert a point");
            return;
        };
        let l = &mut self.layers[li];
        l.push_undo();
        let a = l.segments[si].pts[pi].p;
        let b = l.segments[si].pts[pi + 1].p;
        let p = P3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
        l.segments[si].pts.insert(pi + 1, Point { p, desc: String::new() });
        let sn = l.segments[si].string;
        self.sel = Some(Sel { layer: li, seg: si, pt: pi + 1 });
        self.msg(format!("Point inserted in string {}: Y {:.3}  X {:.3}  Z {:.3}", sn, p.y, p.x, p.z));
    }

    /// Break a segment into two at the clicked point (the point ends one and starts the other).
    pub fn break_at(&mut self, s: Option<Sel>) {
        let Some(s) = s else {
            self.msg("Click on a point of the segment to break it there");
            return;
        };
        let l = &mut self.layers[s.layer];
        let n = l.segments[s.seg].pts.len();
        if s.pt == 0 || s.pt + 1 >= n {
            self.msg("Pick a point inside the segment, not at its ends");
            return;
        }
        l.push_undo();
        let seg = &mut l.segments[s.seg];
        let mut rest: Vec<Point> = seg.pts.split_off(s.pt);
        seg.pts.push(rest[0].clone());
        if rest.len() < 2 {
            rest.clear();
        }
        let sn = seg.string;
        if !rest.is_empty() {
            l.segments.insert(s.seg + 1, Segment { string: sn, pts: rest });
        }
        self.sel = None;
        self.msg(format!("String {} broken into two segments", sn));
    }

    /// Three clicks: first line end, the shared vertex, second line end.
    /// Reports the clockwise angle between the lines, as the original does in DDD.MMSS.
    pub fn angle_point(&mut self, p: P3) {
        if self.measure.len() >= 3 {
            self.measure.clear();
        }
        self.measure.push(p);
        if self.measure.len() == 3 {
            let (a, v, b) = (self.measure[0], self.measure[1], self.measure[2]);
            let b1 = bearing_deg(&v, &a);
            let b2 = bearing_deg(&v, &b);
            let ang = (b2 - b1).rem_euclid(360.0);
            self.msg(format!("Clockwise angle between lines = {} DDD.MMSS ({:.4} deg)", to_dddmmss(ang), ang));
        }
    }

    /// A coordinate grid with labels, at a round spacing for the current zoom.
    pub fn draw_grid(&self, painter: &egui::Painter, c: Pos2, rect: Rect) {
        let m_per_px = 1.0 / self.cam.scale.max(1e-9);
        let raw = m_per_px * 90.0;
        let mag = 10f64.powf(raw.log10().floor());
        let step = [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
        let z = self.cam.center.z;
        let corners: Vec<P3> = [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()]
            .iter()
            .filter_map(|p| self.cam.unproject(*p, c, z))
            .collect();
        if corners.len() < 4 || !self.cam.el.is_finite() {
            return;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in &corners {
            x0 = x0.min(p.x);
            x1 = x1.max(p.x);
            y0 = y0.min(p.y);
            y1 = y1.max(p.y);
        }
        if (x1 - x0) / step > 400.0 || (y1 - y0) / step > 400.0 {
            return;
        }
        let col = Color32::from_rgb(130, 130, 130).gamma_multiply(0.6);
        let txt = Color32::from_rgb(255, 0, 255);
        let font = egui::FontId::proportional(10.0);
        let mut x = (x0 / step).floor() * step;
        while x <= x1 {
            let a = self.cam.project(&P3::new(x, y0, z), c).0;
            let b = self.cam.project(&P3::new(x, y1, z), c).0;
            painter.line_segment([a, b], Stroke::new(0.6_f32, col));
            if let Some(p) = clip_label(a, b, rect) {
                painter.text(p + Vec2::new(2.0, -2.0), egui::Align2::LEFT_BOTTOM, format!("{}", x), font.clone(), txt);
            }
            x += step;
        }
        let mut y = (y0 / step).floor() * step;
        while y <= y1 {
            let a = self.cam.project(&P3::new(x0, y, z), c).0;
            let b = self.cam.project(&P3::new(x1, y, z), c).0;
            painter.line_segment([a, b], Stroke::new(0.6_f32, col));
            if let Some(p) = clip_label(b, a, rect) {
                painter.text(p + Vec2::new(4.0, -2.0), egui::Align2::LEFT_BOTTOM, format!("{}", y), font.clone(), txt);
            }
            y += step;
        }
    }
}

/// Where a grid line enters the view, for its label.
fn clip_label(a: Pos2, b: Pos2, rect: Rect) -> Option<Pos2> {
    let r = rect.shrink(14.0);
    for k in 0..=50 {
        let t = k as f32 / 50.0;
        let p = a + (b - a) * t;
        if r.contains(p) {
            return Some(p);
        }
    }
    None
}
