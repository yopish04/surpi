//! Digitising, following the original's Create > Digitise functions (help pages
//! digitiserDigitise, NewString, NextString, EndSegment, CloseSegment, DeleteLastPoint,
//! Midpoint, FollowSegment, Select, SelectSegment) and its messages APP_DIG_*:
//! - points are appended to the end of the digitiser string's current segment;
//! - "Start new segment" makes the next point begin a new segment;
//! - without it, digitising carries on from the last segment of the digitiser string;
//! - snapping (off by default: setting "snap mode" = off in 0x141266780) can take points
//!   or line positions from existing data, with their descriptions if asked.

use crate::app::*;
use crate::model::*;
use eframe::egui::{self, Pos2, RichText};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DigMode {
    /// New point at the cursor (DIGITISER DIGITISE)
    Point,
    /// New point by selecting an existing point (DIGITISER SELECT)
    Select,
    /// Point midway between two selected points (DIGITISER MIDPOINT)
    Midpoint,
    /// Copy part of another segment (DIGITISER FOLLOW SEGMENT)
    Follow,
    /// Choose the segment new points are added to (DIGITISER SELECT SEGMENT)
    Reactivate,
}

impl DigMode {
    pub fn label(&self) -> &'static str {
        match self {
            DigMode::Point => "New point",
            DigMode::Select => "New point by selection",
            DigMode::Midpoint => "New midpoint",
            DigMode::Follow => "By following a segment",
            DigMode::Reactivate => "Reactivate segment",
        }
    }
    fn prompt(&self) -> &'static str {
        match self {
            DigMode::Point => "Digitise a point using the mouse",
            DigMode::Select => "Select a point using the mouse",
            DigMode::Midpoint => "Select the first of two points; a point is added midway between them",
            DigMode::Follow => "Select the point on a segment to start following from",
            DigMode::Reactivate => "Select the segment to add new points to",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snap {
    Off,
    Point,
    Line,
}

impl Snap {
    pub fn label(&self) -> &'static str {
        match self {
            Snap::Off => "No snap",
            Snap::Point => "Snap to point",
            Snap::Line => "Snap to line",
        }
    }
}

pub struct DigState {
    pub mode: DigMode,
    pub snap: Snap,
    pub desc: String,
    /// "Use Desc of selected point" (true) or "User entered Desc" (false)
    pub use_sel_desc: bool,
    /// "Project selections to the current plane"
    pub project: bool,
    /// print y, x, z and desc for each new point
    pub msg_each: bool,
    /// the next point starts a new segment
    pub new_segment: bool,
    pub last_string: u32,
    /// points picked so far for midpoint / follow
    pub picks: Vec<Sel>,
    /// the Digitiser string attributes form: (title, string, z, desc, use_sel_desc, project, snap, msg_each)
    pub form: Option<DigForm>,
}

pub struct DigForm {
    pub title: &'static str,
    pub string: u32,
    pub z: f64,
    pub desc: String,
    pub use_sel_desc: bool,
    pub project: bool,
    pub snap: Snap,
    pub msg_each: bool,
}

impl Default for DigState {
    fn default() -> Self {
        Self {
            mode: DigMode::Point,
            snap: Snap::Off,
            desc: String::new(),
            use_sel_desc: true,
            project: true,
            msg_each: false,
            new_segment: true,
            last_string: 1,
            picks: Vec::new(),
            form: None,
        }
    }
}

impl App {
    /// Start digitising in a mode (the tool stays on until another tool is chosen).
    pub fn dig_start(&mut self, mode: DigMode) {
        self.tool = Tool::Digitise;
        self.dig.mode = mode;
        self.dig.picks.clear();
        self.msg(mode.prompt());
    }

    /// The segment new points go to: the current one, or (unless a new segment was
    /// asked for) the last segment of the digitiser string in the active layer.
    pub fn dig_current(&self) -> Option<(usize, usize)> {
        let a = self.active;
        if let Some((li, si)) = self.digitising {
            if li == a && self.layers.get(li).and_then(|l| l.segments.get(si)).map(|s| s.string == self.digit_string).unwrap_or(false) {
                return Some((li, si));
            }
        }
        if self.dig.new_segment {
            return None;
        }
        let l = self.layers.get(a)?;
        l.segments.iter().rposition(|s| s.string == self.digit_string).map(|si| (a, si))
    }

    /// Keep the string number on the status bar and the digitiser string in step.
    pub fn dig_sync_string(&mut self) {
        if self.digit_string != self.dig.last_string {
            self.dig.last_string = self.digit_string;
            self.dig.new_segment = true;
            self.digitising = None;
            self.msg(format!("Started new segment for string {}", self.digit_string));
        }
    }

    /// Start new segment (DIGITISER END SEGMENT).
    pub fn dig_new_segment(&mut self) {
        self.end_digitise();
        self.dig.new_segment = true;
        self.dig.picks.clear();
        self.msg(format!("Started new segment for string {}", self.digit_string));
    }

    /// Start next string (DIGITISER NEXT STRING): string number + 1.
    pub fn dig_next_string(&mut self) {
        self.end_digitise();
        self.digit_string = (self.digit_string + 1).min(32000);
        self.dig.last_string = self.digit_string;
        self.dig.new_segment = true;
        self.msg(format!("Digitiser string number is now {}", self.digit_string));
        self.msg(format!("Started new segment for string {}", self.digit_string));
    }

    /// Close current segment (DIGITISER CLOSE SEGMENT).
    pub fn dig_close_segment(&mut self) {
        let Some((li, si)) = self.dig_current() else {
            self.msg("Could not close the segment - insufficient points in segment");
            return;
        };
        let n = self.layers[li].segments[si].pts.len();
        if n < 3 || self.layers[li].segments[si].is_closed() {
            self.msg("Could not close the segment - insufficient points in segment");
            return;
        }
        self.layers[li].push_undo();
        let first = self.layers[li].segments[si].pts[0].clone();
        self.layers[li].segments[si].pts.push(first);
        self.digitising = None;
        self.dig.new_segment = true;
        self.msg(format!("Close segment for string {}", self.digit_string));
        self.msg(format!("Started new segment for string {}", self.digit_string));
    }

    /// Delete last point (DIGITISER DELETE LAST POINT).
    pub fn dig_delete_last(&mut self) {
        let Some((li, si)) = self.dig_current() else { return };
        if self.layers[li].segments[si].pts.is_empty() {
            return;
        }
        self.layers[li].push_undo();
        self.layers[li].segments[si].pts.pop();
        if self.layers[li].segments[si].pts.is_empty() {
            self.layers[li].segments.remove(si);
            self.digitising = None;
            self.dig.new_segment = true;
        } else {
            self.digitising = Some((li, si));
        }
        self.sel = None;
    }

    /// Open the Digitiser string attributes form.
    pub fn dig_form(&mut self, title: &'static str) {
        self.dig.form = Some(DigForm {
            title,
            string: self.digit_string,
            z: self.digit_z,
            desc: self.dig.desc.clone(),
            use_sel_desc: self.dig.use_sel_desc,
            project: self.dig.project,
            snap: self.dig.snap,
            msg_each: self.dig.msg_each,
        });
    }

    /// Append a point to the digitiser string.
    pub fn dig_append(&mut self, p: P3, desc: String) {
        let a = self.active.min(self.layers.len() - 1);
        self.layers[a].push_undo();
        let si = match self.dig_current() {
            Some((_, si)) => si,
            None => {
                self.layers[a].segments.push(Segment { string: self.digit_string, pts: Vec::new() });
                self.layers[a].segments.len() - 1
            }
        };
        self.dig.new_segment = false;
        let seg = &mut self.layers[a].segments[si];
        // a double-click lands twice on the same spot: keep one point
        if seg.pts.last().map(|q| q.p.dist3d(&p) < 1e-9).unwrap_or(false) {
            self.layers[a].undo.pop();
            self.digitising = Some((a, si));
            return;
        }
        seg.pts.push(Point { p, desc: desc.clone() });
        self.layers[a].modified = true;
        self.digitising = Some((a, si));
        if self.dig.msg_each {
            self.msg(format!("y={:.3},x={:.3},z={:.3}", p.y, p.x, p.z));
            self.msg(format!("desc={}", desc));
        }
    }

    /// The description a new point gets, by the form's rule.
    fn dig_desc(&self, from: Option<&Point>) -> String {
        if self.dig.use_sel_desc {
            from.map(|q| q.desc.clone()).unwrap_or_default()
        } else {
            self.dig.desc.clone()
        }
    }

    /// Height for a snapped point: the plane's Z when projecting in plan, else its own.
    fn dig_z(&self, z: f64) -> f64 {
        if self.dig.project && self.cam.el > 89.9 {
            self.digit_z
        } else {
            z
        }
    }

    /// A left click in Graphics while digitising.
    pub fn dig_click(&mut self, pos: Pos2, c: Pos2) {
        let hit = self.pick(pos, c).filter(|s| {
            let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
            self.cam.project(&p, c).0.distance(pos) < 9.0
        });
        match self.dig.mode {
            DigMode::Point => {
                let (p, desc) = match self.dig.snap {
                    Snap::Point if hit.is_some() => {
                        let s = hit.unwrap();
                        let q = self.layers[s.layer].segments[s.seg].pts[s.pt].clone();
                        (P3::new(q.p.x, q.p.y, self.dig_z(q.p.z)), self.dig_desc(Some(&q)))
                    }
                    Snap::Line => match self.nearest_on_line(pos, c) {
                        Some((p, near)) => (P3::new(p.x, p.y, self.dig_z(p.z)), self.dig_desc(Some(&near))),
                        None => match self.cam.unproject(pos, c, self.digit_z) {
                            Some(p) => (p, self.dig_desc(None)),
                            None => return,
                        },
                    },
                    _ => match self.cam.unproject(pos, c, self.digit_z) {
                        Some(p) => (p, self.dig_desc(None)),
                        None => return,
                    },
                };
                self.dig_append(p, desc);
            }
            DigMode::Select => match hit {
                Some(s) => {
                    let q = self.layers[s.layer].segments[s.seg].pts[s.pt].clone();
                    let d = self.dig_desc(Some(&q));
                    self.dig_append(P3::new(q.p.x, q.p.y, self.dig_z(q.p.z)), d);
                }
                None => self.msg("Select a point using the mouse"),
            },
            DigMode::Midpoint => match hit {
                Some(s) => {
                    self.dig.picks.push(s);
                    if self.dig.picks.len() == 1 {
                        self.msg("Select the second point");
                    } else {
                        let (a, b) = (self.dig.picks[0], self.dig.picks[1]);
                        self.dig.picks.clear();
                        let pa = self.layers[a.layer].segments[a.seg].pts[a.pt].clone();
                        let pb = self.layers[b.layer].segments[b.seg].pts[b.pt].clone();
                        let m = P3::new((pa.p.x + pb.p.x) / 2.0, (pa.p.y + pb.p.y) / 2.0, (pa.p.z + pb.p.z) / 2.0);
                        let d = self.dig_desc(Some(&pa));
                        self.dig_append(P3::new(m.x, m.y, self.dig_z(m.z)), d);
                        self.msg("Select the first of two points; a point is added midway between them");
                    }
                }
                None => self.msg("Select a point using the mouse"),
            },
            DigMode::Follow => match hit {
                Some(s) => {
                    if let Some(first) = self.dig.picks.first().copied() {
                        if first.layer != s.layer || first.seg != s.seg {
                            self.msg("The end point must be on the same segment; select the end point again");
                            return;
                        }
                        self.dig.picks.clear();
                        let seg = self.layers[s.layer].segments[s.seg].clone();
                        let idx: Vec<usize> = if first.pt <= s.pt { (first.pt..=s.pt).collect() } else { (s.pt..=first.pt).rev().collect() };
                        for i in idx {
                            // followed points keep their own position (not projected)
                            let q = &seg.pts[i];
                            let d = if self.dig.use_sel_desc { q.desc.clone() } else { self.dig.desc.clone() };
                            self.dig_append(q.p, d);
                        }
                        self.msg("Select the point on a segment to start following from");
                    } else {
                        self.dig.picks.push(s);
                        self.msg("Select the point to follow the segment to");
                    }
                }
                None => self.msg("Select a point using the mouse"),
            },
            DigMode::Reactivate => match self.pick(pos, c) {
                Some(s) if s.layer == self.active => {
                    let sn = self.layers[s.layer].segments[s.seg].string;
                    self.digit_string = sn;
                    self.dig.last_string = sn;
                    self.digitising = Some((s.layer, s.seg));
                    self.dig.new_segment = false;
                    self.dig.mode = DigMode::Point;
                    self.msg(format!("Digitiser string number is now {}", sn));
                    self.msg("Digitise a point using the mouse");
                }
                Some(_) => self.msg("The segment must be in the active layer"),
                None => self.msg("Select the segment to add new points to"),
            },
        }
    }

    /// Closest position on any line near the pointer, Z interpolated, with its nearest vertex.
    fn nearest_on_line(&self, pos: Pos2, c: Pos2) -> Option<(P3, Point)> {
        let mut best: Option<(f32, P3, Point)> = None;
        for l in self.layers.iter().filter(|l| l.visible && l.selectable) {
            for s in &l.segments {
                for w in s.pts.windows(2) {
                    let a = self.cam.project(&w[0].p, c).0;
                    let b = self.cam.project(&w[1].p, c).0;
                    let ab = b - a;
                    let t = ((pos - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                    let d = (a + ab * t).distance(pos);
                    if d < 8.0 && best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                        let t = t as f64;
                        let p = P3::new(
                            w[0].p.x + (w[1].p.x - w[0].p.x) * t,
                            w[0].p.y + (w[1].p.y - w[0].p.y) * t,
                            w[0].p.z + (w[1].p.z - w[0].p.z) * t,
                        );
                        let near = if t < 0.5 { w[0].clone() } else { w[1].clone() };
                        best = Some((d, p, near));
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Right-click menu while digitising, like the original's digitiser context menu.
    pub fn dig_context_menu(&mut self, ui: &mut egui::Ui) {
        for m in [DigMode::Point, DigMode::Select, DigMode::Midpoint, DigMode::Follow, DigMode::Reactivate] {
            if ui.selectable_label(self.dig.mode == m, m.label()).clicked() {
                self.dig_start(m);
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Start new segment").clicked() {
            self.dig_new_segment();
            ui.close_menu();
        }
        if ui.button("Close current segment").clicked() {
            self.dig_close_segment();
            ui.close_menu();
        }
        if ui.button("Delete last point").clicked() {
            self.dig_delete_last();
            ui.close_menu();
        }
        if ui.button("Start next string").clicked() {
            self.dig_next_string();
            ui.close_menu();
        }
        if ui.button("Start new string...").clicked() {
            self.dig_form("Start new string");
            ui.close_menu();
        }
        if ui.button("Properties...").clicked() {
            self.dig_form("Digitise properties");
            ui.close_menu();
        }
        ui.separator();
        for s in [Snap::Off, Snap::Point, Snap::Line] {
            if ui.radio(self.dig.snap == s, s.label()).clicked() {
                self.dig.snap = s;
                ui.close_menu();
            }
        }
    }

    /// The Digitiser string attributes form.
    pub fn dig_form_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.dig.form.take() else { return };
        let mut open = true;
        let mut apply = false;
        let plan = self.cam.el > 89.9;
        egui::Window::new(f.title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("digform").num_columns(2).show(ui, |ui| {
                ui.label("String");
                ui.add(egui::DragValue::new(&mut f.string).range(1..=32000));
                ui.end_row();
                ui.label("Z");
                ui.add_enabled(plan, egui::DragValue::new(&mut f.z).speed(1.0).fixed_decimals(3))
                    .on_disabled_hover_text("Only used when the active plane is horizontal (plan view)");
                ui.end_row();
                ui.label("Desc");
                ui.add(egui::TextEdit::singleline(&mut f.desc).desired_width(180.0).hint_text("D1,D2,..."));
                ui.end_row();
                ui.label("Snap");
                egui::ComboBox::from_id_salt("digsnap").selected_text(f.snap.label()).show_ui(ui, |ui| {
                    for s in [Snap::Off, Snap::Point, Snap::Line] {
                        ui.selectable_value(&mut f.snap, s, s.label());
                    }
                });
                ui.end_row();
            });
            ui.label(RichText::new("Snapping properties").strong());
            ui.radio_value(&mut f.use_sel_desc, true, "Use Desc of selected point");
            ui.radio_value(&mut f.use_sel_desc, false, "User entered Desc");
            ui.checkbox(&mut f.project, "Project selections to the current plane");
            ui.checkbox(&mut f.msg_each, "Show a message for each point");
            apply = ui.button("Apply").clicked();
        });
        if apply {
            let string_changed = f.string != self.digit_string || f.title == "Start new string";
            self.digit_z = f.z;
            self.dig.desc = f.desc.clone();
            self.dig.use_sel_desc = f.use_sel_desc;
            self.dig.project = f.project;
            self.dig.snap = f.snap;
            self.dig.msg_each = f.msg_each;
            if string_changed {
                self.end_digitise();
                self.digit_string = f.string;
                self.dig.last_string = f.string;
                self.dig.new_segment = true;
                self.msg(format!("Started new segment for string {}", f.string));
            }
            if self.tool != Tool::Digitise {
                self.dig_start(DigMode::Point);
            }
            open = false;
        }
        if open {
            self.dig.form = Some(f);
        }
    }
}
