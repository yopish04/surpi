//! The graphics viewport: navigation, picking, digitising, measuring and drawing.

use crate::app::*;
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// Selection colours from the original's defaults (function 0x141266780):
/// active r=1.0 g=0.0 b=1.0 (magenta), inactive cyan.
const SELECT_ACTIVE: Color32 = Color32::from_rgb(255, 0, 255);
const SELECT_INACTIVE: Color32 = Color32::from_rgb(0, 255, 255);

pub enum Click {
    None,
    Pick(Option<Sel>),
    Measure(P3),
    Insert(Pos2),
    Break(Option<Sel>),
    Angle(P3),
    ZoomAt(Pos2),
    Digitise(Pos2),
    EditAt(Pos2),
}

impl App {
    pub fn pick(&self, pos: Pos2, c: Pos2) -> Option<Sel> {
        let mut best: Option<(f32, Sel)> = None;
        for (li, l) in self.layers.iter().enumerate() {
            if !l.visible || !l.selectable {
                continue;
            }
            for (si, s) in l.segments.iter().enumerate() {
                for (pi, p) in s.pts.iter().enumerate() {
                    let d = self.cam.project(&p.p, c).0.distance(pos);
                    if d < 9.0 && best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, Sel { layer: li, seg: si, pt: pi }));
                    }
                }
            }
        }
        if best.is_some() {
            return best.map(|b| b.1);
        }
        // otherwise a click on a line selects that segment (its nearest vertex)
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
                    if d < 5.0 && best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, Sel { layer: li, seg: si, pt: if t < 0.5 { pi } else { pi + 1 } }));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn graphics(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        self.last_rect = rect;
        let c = rect.center();
        if self.need_fit {
            let e = match self.fit_only.take().and_then(|i| self.layers.get(i)).map(|l| l.extents()).filter(|e| e.valid) {
                Some(e) => e,
                None => self.extents(),
            };
            self.cam.fit(&e, rect);
            self.need_fit = false;
        }
        let bg = if self.black_bg { Color32::BLACK } else { Color32::WHITE };
        painter.rect_filled(rect, 0.0, bg);

        // ---- navigation
        if let Some(hp) = resp.hover_pos() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll != 0.0 {
                let z = self.cam.center.z;
                let w0 = self.cam.unproject(hp, c, z);
                self.cam.scale = (self.cam.scale * 1.0015f64.powf(scroll as f64)).clamp(1e-6, 1e6);
                let w1 = self.cam.unproject(hp, c, z);
                if let (Some(a), Some(b)) = (w0, w1) {
                    self.cam.center.x += a.x - b.x;
                    self.cam.center.y += a.y - b.y;
                }
            }
        }
        // Mouse buttons follow the original's defaults (function 0x141266780):
        // left drag = Orbit, right drag = Dolly (pan), middle drag = Zoom,
        // wheel = "Zoom - Follow Mouse". The Pan tool makes the left button pan.
        let delta = resp.drag_delta();
        let left = resp.dragged_by(egui::PointerButton::Primary);
        let panning = resp.dragged_by(egui::PointerButton::Secondary) || (self.tool == Tool::Pan && left);
        let edit_drag = self.tool == Tool::Edit && self.edit.f.map(|f| f.uses_drag()).unwrap_or(false);
        let rotating = left && !edit_drag && !matches!(self.tool, Tool::Pan | Tool::ZoomBox | Tool::MovePoint);
        let zooming = resp.dragged_by(egui::PointerButton::Middle);
        if zooming && delta.y != 0.0 {
            self.cam.scale = (self.cam.scale * 1.005f64.powf(-delta.y as f64)).clamp(1e-6, 1e6);
        } else if panning && delta != Vec2::ZERO {
            let z = self.cam.center.z;
            if let (Some(a), Some(b)) = (self.cam.unproject(c, c, z), self.cam.unproject(c - delta, c, z)) {
                self.cam.center.x += b.x - a.x;
                self.cam.center.y += b.y - a.y;
            }
        } else if rotating && delta != Vec2::ZERO {
            self.cam.az = (self.cam.az - delta.x as f64 * 0.4) % 360.0;
            self.cam.el = (self.cam.el + delta.y as f64 * 0.4).clamp(2.0, 90.0);
            self.view3d = self.cam.el < 89.99 || self.cam.az.abs() > 1e-9;
        }

        // ---- the pointer: crosshair over graphics, hourglass while busy
        if resp.hovered() || resp.dragged() {
            let icon = if self.armed.is_some() {
                egui::CursorIcon::Wait
            } else {
                match self.cursor_style {
                    CursorStyle::Crosshair => egui::CursorIcon::Crosshair,
                    CursorStyle::FullCrosshair => egui::CursorIcon::None,
                    CursorStyle::Arrow => egui::CursorIcon::Default,
                }
            };
            ui.ctx().set_cursor_icon(icon);
        }

        // ---- hover and cursor position
        self.cursor = None;
        if let Some(hp) = resp.hover_pos() {
            // finding the point under the pointer scans every point, so only redo it when the
            // pointer or the view moved (keeps millions of points smooth)
            let sig = (hp, [self.cam.center.x, self.cam.center.y, self.cam.center.z, self.cam.scale, self.cam.az, self.cam.el]);
            let valid = |s: &Sel| self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)).map(|g| s.pt < g.pts.len()).unwrap_or(false);
            if self.hover_sig != Some(sig) || !self.hover.map(|s| valid(&s)).unwrap_or(true) {
                self.hover_sig = Some(sig);
                self.hover = self.pick(hp, c).filter(|s| {
                    let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
                    self.cam.project(&p, c).0.distance(hp) < 9.0
                });
            }
            self.cursor = match self.hover {
                Some(s) => Some(self.layers[s.layer].segments[s.seg].pts[s.pt].p),
                None => self.cam.unproject(hp, c, self.digit_z),
            };
        }

        // ---- clicks
        let mut action = Click::None;
        if resp.clicked() {
            match self.tool {
                Tool::Select => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::Pick(self.pick(pp, c));
                    }
                }
                Tool::Digitise => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::Digitise(pp);
                    }
                }
                Tool::Edit => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::EditAt(pp);
                    }
                }
                Tool::Measure => {
                    if let Some(p) = self.cursor {
                        action = Click::Measure(p);
                    }
                }
                Tool::InsertPoint => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::Insert(pp);
                    }
                }
                Tool::Break => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::Break(self.pick(pp, c));
                    }
                }
                Tool::Angle => {
                    if let Some(p) = self.cursor {
                        action = Click::Angle(p);
                    }
                }
                Tool::ZoomBox => {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        action = Click::ZoomAt(pp);
                    }
                }
                _ => {}
            }
        }
        self.apply_click(action, c);
        self.drag_tools(&resp, c);
        if self.tool == Tool::Edit {
            self.edit_drag(&resp, c);
        }
        if self.tool == Tool::Digitise {
            resp.context_menu(|ui| self.dig_context_menu(ui));
        }

        // surfaces and very large string layers: drawn on the graphics card
        self.gpu_sync();
        let frame = self.gpu_frame(rect);
        painter.add(crate::gpu::paint_callback(self.gpu.clone(), rect, frame));
        self.draw_styled_strings(&painter, c);
        if self.show_grid {
            self.draw_grid(&painter, c, rect);
        }
        self.draw_overlays(&painter, c, rect, resp.hover_pos());
        if self.tool == Tool::Edit {
            self.edit_overlay(&painter, c);
            self.edit_breakjoin_overlay(&painter, c, resp.hover_pos());
        }
        if let (Some(a), Some(b)) = (self.box_start, resp.hover_pos()) {
            let r = Rect::from_two_pos(a, b);
            let col = if self.black_bg { Color32::WHITE } else { Color32::BLACK };
            painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
        }
    }

    fn draw_overlays(&self, painter: &egui::Painter, c: Pos2, rect: Rect, hover: Option<Pos2>) {
        // rubber-band lines are white on the default black background (setting "rubberband colour")
        let rubber = if self.black_bg { Color32::WHITE } else { Color32::BLACK };
        if self.cursor_style == CursorStyle::FullCrosshair && self.armed.is_none() {
            if let Some(hp) = hover {
                let s = Stroke::new(1.0_f32, rubber.gamma_multiply(0.7));
                painter.line_segment([Pos2::new(rect.left(), hp.y), Pos2::new(rect.right(), hp.y)], s);
                painter.line_segment([Pos2::new(hp.x, rect.top()), Pos2::new(hp.x, rect.bottom())], s);
            }
        }
        if let Some(s) = self.sel {
            if let Some(p) = self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)).and_then(|g| g.pts.get(s.pt)) {
                painter.circle_stroke(self.cam.project(&p.p, c).0, 6.0, Stroke::new(2.0_f32, SELECT_ACTIVE));
            }
        }
        if let Some(s) = self.hover {
            let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
            painter.circle_stroke(self.cam.project(&p, c).0, 5.0, Stroke::new(1.0_f32, SELECT_INACTIVE));
        }
        // the digitiser's current segment: a circle marker at its last point and,
        // while digitising, a rubber band to the pointer
        if let Some((li, si)) = self.dig_current() {
            if let Some(last) = self.layers.get(li).and_then(|l| l.segments.get(si)).and_then(|s| s.pts.last()) {
                let a = self.cam.project(&last.p, c).0;
                if self.tool == Tool::Digitise {
                    painter.circle_stroke(a, 5.0, Stroke::new(1.5_f32, rubber));
                    if let Some(hp) = hover {
                        if matches!(self.dig.mode, crate::digitiser::DigMode::Point | crate::digitiser::DigMode::Select) {
                            painter.line_segment([a, hp], Stroke::new(1.0_f32, rubber));
                        }
                    }
                }
            }
        }
        for s in &self.dig.picks {
            if let Some(p) = self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)).and_then(|g| g.pts.get(s.pt)) {
                painter.circle_stroke(self.cam.project(&p.p, c).0, 6.0, Stroke::new(2.0_f32, SELECT_INACTIVE));
            }
        }
        if self.tool == Tool::Angle && self.measure.len() >= 2 {
            let a = self.cam.project(&self.measure[1], c).0;
            let b = if self.measure.len() > 2 { Some(self.cam.project(&self.measure[2], c).0) } else { hover };
            if let Some(b) = b {
                painter.line_segment([a, b], Stroke::new(1.5_f32, rubber));
            }
        }
        if !self.measure.is_empty() {
            let a = self.cam.project(&self.measure[0], c).0;
            let b = if self.measure.len() > 1 { Some(self.cam.project(&self.measure[1], c).0) } else { hover };
            if let Some(b) = b {
                painter.line_segment([a, b], Stroke::new(1.5_f32, rubber));
                if self.measure.len() > 1 {
                    let d = self.measure[0].dist2d(&self.measure[1]);
                    painter.text(
                        a + (b - a) * 0.5 + Vec2::new(4.0, -4.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!("{:.3} m", d),
                        egui::FontId::proportional(12.0),
                        Color32::from_rgb(0, 110, 220),
                    );
                }
            }
            painter.circle_filled(a, 3.0, Color32::from_rgb(0, 140, 255));
        }

        // axes indicator
        let o = Pos2::new(rect.left() + 34.0, rect.bottom() - 30.0);
        let base = self.cam.project(&self.cam.center, c).0;
        let len = 1.0 / self.cam.scale.max(1e-9);
        for (v, col, name) in [
            (P3::new(1.0, 0.0, 0.0), Color32::from_rgb(220, 0, 0), "X"),
            (P3::new(0.0, 1.0, 0.0), Color32::from_rgb(0, 170, 0), "Y"),
            (P3::new(0.0, 0.0, 1.0), Color32::from_rgb(0, 0, 220), "Z"),
        ] {
            let tip = self
                .cam
                .project(&P3::new(self.cam.center.x + v.x * len, self.cam.center.y + v.y * len, self.cam.center.z + v.z * len), c)
                .0;
            let dir = tip - base;
            if dir.length() < 0.05 {
                painter.circle_filled(o, 2.5, col);
                continue;
            }
            let n = dir.normalized();
            painter.arrow(o, n * 22.0, Stroke::new(2.0_f32, col));
            painter.text(o + n * 30.0, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(12.0), col);
        }

        // active viewport frame
        painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(2.0_f32, Color32::from_rgb(40, 170, 80)), egui::StrokeKind::Inside);
        if self.layers.iter().all(|l| l.segments.is_empty() && l.dtm.is_none()) {
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "Double-click a .str or .dtm file in the Navigator to open it",
                egui::FontId::proportional(14.0),
                Color32::from_gray(140),
            );
        }
    }

    fn apply_click(&mut self, action: Click, c: Pos2) {
        let action = match action {
            Click::Insert(p) => return self.insert_point_at(p, c),
            Click::Break(s) => return self.break_at(s),
            Click::Angle(p) => return self.angle_point(p),
            Click::ZoomAt(p) => return self.zoom_at(p, c, 2.0),
            Click::Digitise(p) => return self.dig_click(p, c),
            Click::EditAt(p) => return self.edit_click(p, c),
            other => other,
        };
        match action {
            Click::None | Click::Insert(_) | Click::Break(_) | Click::Angle(_) | Click::ZoomAt(_) | Click::Digitise(_) | Click::EditAt(_) => {}
            Click::Pick(s) => {
                self.sel = s;
                if let Some(s) = s {
                    let l = &self.layers[s.layer];
                    let seg = &l.segments[s.seg];
                    let p = seg.pts[s.pt].p;
                    let m = format!(
                        "Layer {}, String {}, Point {} of {}: Y {:.3}  X {:.3}  Z {:.3}  ({}, 2D length {:.3}, area {:.3})",
                        l.name,
                        seg.string,
                        s.pt + 1,
                        seg.pts.len(),
                        p.y,
                        p.x,
                        p.z,
                        seg.direction(),
                        seg.len2d(),
                        seg.signed_area()
                    );
                    self.msg(m);
                    self.nav_sel = None;
                }
            }
            Click::Measure(p) => {
                if self.measure.len() >= 2 {
                    self.measure.clear();
                }
                self.measure.push(p);
                if self.measure.len() == 2 {
                    let (a, b) = (self.measure[0], self.measure[1]);
                    let d2 = a.dist2d(&b);
                    let d3 = a.dist3d(&b);
                    let brg = bearing_deg(&a, &b);
                    let dz = b.z - a.z;
                    let grade = if d2 > 0.0 { dz / d2 * 100.0 } else { 0.0 };
                    let dip = dz.atan2(d2).to_degrees();
                    self.msg(format!(
                        "Horizontal distance {:.3}, slope distance {:.3}, vertical {:.3}; bearing {} (DDD.MMSS) = {:.4} deg; gradient {:.3}% ({:.2} deg)",
                        d2,
                        d3,
                        dz,
                        to_dddmmss(brg),
                        brg,
                        grade,
                        dip
                    ));
                }
            }
        }
    }
}
