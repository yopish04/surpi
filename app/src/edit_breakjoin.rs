//! GRAPHICAL SEGMENT BREAK and GRAPHICAL SEGMENT JOIN, the Edit toolbar's break and join,
//! following the original's code:
//! - Break (function 0x1401168d0): select a line of a segment; that line is removed. An open
//!   segment becomes two segments; a closed segment is opened at that line and stays one
//!   segment, starting after the removed line. "Cannot break a segment after the last point
//!   on a segment" if the last point is picked.
//! - Join (function 0x14010b340): select the first segment, then the second, anywhere along
//!   them. The first is reversed if the pick is nearer its start, the second if the pick is
//!   nearer its end, so the two picked ends are joined; the second segment's points are added
//!   to the first and the second is removed. Checks, in the original's order: same string,
//!   not the same segment, both in the working layer, both open.

use crate::app::*;
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

/// Remove the line after point `i`: an open segment becomes two, a closed one is opened there.
pub fn break_segment(seg: &Segment, i: usize) -> Vec<Segment> {
    let n = seg.pts.len();
    if n < 2 || i >= n - 1 {
        return vec![seg.clone()];
    }
    if seg.is_closed() {
        let mut pts: Vec<Point> = seg.pts[i + 1..n - 1].to_vec();
        pts.extend_from_slice(&seg.pts[..=i]);
        vec![Segment { string: seg.string, pts }]
    } else {
        vec![
            Segment { string: seg.string, pts: seg.pts[..=i].to_vec() },
            Segment { string: seg.string, pts: seg.pts[i + 1..].to_vec() },
        ]
    }
}

/// Join two open segments at the ends nearest the two picked positions.
pub fn join_segments(a: &Segment, pa: P3, b: &Segment, pb: P3) -> Segment {
    let mut j1 = a.clone();
    let mut j2 = b.clone();
    if pa.dist3d(&j1.pts[0].p) < pa.dist3d(&j1.pts[j1.pts.len() - 1].p) {
        j1.pts.reverse();
    }
    if pb.dist3d(&j2.pts[j2.pts.len() - 1].p) < pb.dist3d(&j2.pts[0].p) {
        j2.pts.reverse();
    }
    j1.pts.extend(j2.pts);
    j1
}

/// The nearest line (or lone point) of any visible segment to a screen position:
/// (selection with `pt` = start of the line, world position on it, distance in pixels).
pub fn nearest_line(app: &App, pos: Pos2, c: Pos2, tol: f32) -> Option<(Sel, P3, f32)> {
    let mut best: Option<(Sel, P3, f32)> = None;
    for (li, l) in app.layers.iter().enumerate() {
        if !l.visible || !l.selectable {
            continue;
        }
        for (si, s) in l.segments.iter().enumerate() {
            if s.pts.len() == 1 {
                let a = app.cam.project(&s.pts[0].p, c).0;
                let d = a.distance(pos);
                if d < tol && best.as_ref().map(|b| d < b.2).unwrap_or(true) {
                    best = Some((Sel { layer: li, seg: si, pt: 0 }, s.pts[0].p, d));
                }
                continue;
            }
            for (pi, w) in s.pts.windows(2).enumerate() {
                let a = app.cam.project(&w[0].p, c).0;
                let b = app.cam.project(&w[1].p, c).0;
                let ab = b - a;
                let t = ((pos - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                let d = (a + ab * t).distance(pos);
                if d < tol && best.as_ref().map(|b| d < b.2).unwrap_or(true) {
                    let t = t as f64;
                    let p = P3::new(
                        w[0].p.x + (w[1].p.x - w[0].p.x) * t,
                        w[0].p.y + (w[1].p.y - w[0].p.y) * t,
                        w[0].p.z + (w[1].p.z - w[0].p.z) * t,
                    );
                    best = Some((Sel { layer: li, seg: si, pt: pi }, p, d));
                }
            }
        }
    }
    best
}

impl App {
    pub fn edit_break(&mut self, pos: Pos2, c: Pos2) {
        let Some((s, _, _)) = nearest_line(self, pos, c, 8.0) else {
            self.msg("Select the segment to break");
            return;
        };
        if s.layer != self.active {
            self.msg("The point selected is not in the working layer and cannot be edited");
            return;
        }
        let a = s.layer;
        let seg = self.layers[a].segments[s.seg].clone();
        let n = seg.pts.len();
        if n < 2 {
            self.msg("The selected line segment is invalid or not found.");
            return;
        }
        let i = s.pt;
        if i >= n - 1 {
            self.msg("Cannot break a segment after the last point on a segment");
            return;
        }
        self.layers[a].push_undo();
        let parts = break_segment(&seg, i);
        let closed = seg.is_closed();
        self.layers[a].segments.splice(s.seg..=s.seg, parts);
        if closed {
            self.msg(format!("String {} segment opened by removing the line after point {}", seg.string, i + 1));
        } else {
            self.msg(format!("String {} segment broken into two by removing the line after point {}", seg.string, i + 1));
        }
        self.sel = None;
        self.msg("Select the segment to break");
    }

    pub fn edit_join(&mut self, pos: Pos2, c: Pos2) {
        let Some((s, p, _)) = nearest_line(self, pos, c, 8.0) else {
            self.msg(if self.edit.first.is_none() { "Select the first segment to join" } else { "Select the second segment to join" });
            return;
        };
        let Some(first) = self.edit.first else {
            self.edit.first = Some(s);
            self.edit.first_pos = Some(p);
            self.msg("Select the second segment to join");
            return;
        };
        let p1 = self.edit.first_pos.unwrap_or(p);
        self.edit.first = None;
        self.edit.first_pos = None;
        let s1 = self.layers[first.layer].segments.get(first.seg).cloned();
        let s2 = self.layers[s.layer].segments.get(s.seg).cloned();
        let (Some(a1), Some(a2)) = (s1, s2) else { return };
        if a1.string != a2.string {
            self.msg("The segments selected are not in the same string");
        } else if first.layer == s.layer && first.seg == s.seg {
            self.msg("The points selected are on the same segment.");
        } else if first.layer != self.active || s.layer != self.active {
            self.msg("The point selected is not in the working layer and cannot be edited");
        } else if a1.is_closed() {
            self.msg(format!("String {} is closed - It MUST be open", a1.string));
        } else if a2.is_closed() {
            self.msg(format!("String {} is closed - It MUST be open", a2.string));
        } else {
            let la = self.active;
            self.layers[la].push_undo();
            // the picked end of the first becomes its last point, the picked end of the second its first
            let j1 = join_segments(&a1, p1, &a2, p);
            self.layers[la].segments[first.seg] = j1;
            self.layers[la].segments.remove(s.seg);
            self.sel = None;
            self.msg(format!("Segments of string {} joined", a1.string));
        }
        self.msg("Select the first segment to join");
    }

    /// Hover feedback: the line a break would remove, or the join that would be made.
    pub fn edit_breakjoin_overlay(&self, painter: &egui::Painter, c: Pos2, hover: Option<Pos2>) {
        let Some(f) = self.edit.f else { return };
        let rubber = if self.black_bg { Color32::WHITE } else { Color32::BLACK };
        match f {
            crate::edit::EditFn::SegBreak => {
                let Some(hp) = hover else { return };
                if let Some((s, _, _)) = nearest_line(self, hp, c, 8.0) {
                    let seg = &self.layers[s.layer].segments[s.seg];
                    if s.pt + 1 < seg.pts.len() {
                        let a = self.cam.project(&seg.pts[s.pt].p, c).0;
                        let b = self.cam.project(&seg.pts[s.pt + 1].p, c).0;
                        painter.line_segment([a, b], Stroke::new(3.0_f32, Color32::from_rgb(255, 40, 40)));
                        painter.circle_stroke(a, 4.0, Stroke::new(1.5_f32, Color32::from_rgb(255, 0, 255)));
                        painter.circle_stroke(b, 4.0, Stroke::new(1.5_f32, Color32::from_rgb(255, 0, 255)));
                    }
                }
            }
            crate::edit::EditFn::SegJoin => {
                let end_of = |s: Sel, p: P3| -> Option<P3> {
                    let seg = self.layers.get(s.layer)?.segments.get(s.seg)?;
                    let (f0, l0) = (seg.pts[0].p, seg.pts[seg.pts.len() - 1].p);
                    let near_first = p.dist3d(&f0) <= p.dist3d(&l0);
                    Some(if near_first { f0 } else { l0 })
                };
                let mut from: Option<Pos2> = None;
                if let (Some(s), Some(p)) = (self.edit.first, self.edit.first_pos) {
                    if let Some(seg) = self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)) {
                        let pts: Vec<Pos2> = seg.pts.iter().map(|q| self.cam.project(&q.p, c).0).collect();
                        painter.add(Shape::line(pts, Stroke::new(3.0_f32, Color32::from_rgb(0, 255, 255))));
                    }
                    if let Some(e) = end_of(s, p) {
                        let ep = self.cam.project(&e, c).0;
                        painter.circle_stroke(ep, 6.0, Stroke::new(2.0_f32, Color32::from_rgb(255, 0, 255)));
                        from = Some(ep);
                    }
                }
                if let Some(hp) = hover {
                    if let Some((s, p, _)) = nearest_line(self, hp, c, 8.0) {
                        if let Some(e) = end_of(s, p) {
                            let ep = self.cam.project(&e, c).0;
                            painter.circle_stroke(ep, 5.0, Stroke::new(1.5_f32, Color32::from_rgb(255, 0, 255)));
                            if let Some(a) = from {
                                if self.edit.first.map(|f| f.seg != s.seg || f.layer != s.layer).unwrap_or(false) {
                                    painter.line_segment([a, ep], Stroke::new(1.5_f32, rubber));
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
