//! The Edit functions of the original's Edit toolbar (help: proxyEdit.htm and the pages
//! it links; icon table oldIconsNewIcons.htm). Each function keeps running until it is
//! cancelled (Esc), and only data in the active layer can be edited.

use crate::app::*;
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EditFn {
    PointMove, SegMove, StrMove, SegRotate, StrRotate,
    PointDelete, SegDelete, StrDelete, StrDeleteRange, LayerClose, LayerCloseAll,
    PointInsert, SegCopy, StrCopy, SegCopyRotate, StrCopyRotate,
    SegRenumber, StrRenumber, StrRenumberRange,
    PointMaths, SegMaths, StrMaths, LayerMaths,
    SegReverse, StrReverse, SegBreak, SegJoin, SegClose, Smooth, Expand, PointEdit, PointNew,
}

use EditFn::*;

/// The Edit toolbar, in the original's order.
pub const EDIT_TOOLBAR: [&[EditFn]; 6] = [
    &[PointMove, SegMove, StrMove, SegRotate, StrRotate],
    &[PointDelete, SegDelete, StrDelete, StrDeleteRange, LayerClose, LayerCloseAll],
    &[PointInsert, SegCopy, StrCopy, SegCopyRotate, StrCopyRotate],
    &[SegRenumber, StrRenumber, StrRenumberRange],
    &[PointMaths, SegMaths, StrMaths, LayerMaths],
    &[SegReverse, StrReverse, SegBreak, SegJoin, SegClose, Smooth, Expand, PointEdit, PointNew],
];

pub const ALL_EDIT: [EditFn; 32] = [
    PointMove, SegMove, StrMove, SegRotate, StrRotate, PointDelete, SegDelete, StrDelete, StrDeleteRange, LayerClose,
    LayerCloseAll, PointInsert, SegCopy, StrCopy, SegCopyRotate, StrCopyRotate, SegRenumber, StrRenumber, StrRenumberRange,
    PointMaths, SegMaths, StrMaths, LayerMaths, SegReverse, StrReverse, SegBreak, SegJoin, SegClose, Smooth, Expand,
    PointEdit, PointNew,
];

impl EditFn {
    /// The function name, as typed in the function chooser.
    pub fn name(&self) -> &'static str {
        match self {
            PointMove => "POINT MOVE",
            SegMove => "SEGMENT MOVE",
            StrMove => "STRING MOVE",
            SegRotate => "SEGMENT MOVE ROTATE",
            StrRotate => "STRING MOVE ROTATE",
            PointDelete => "POINT DELETE",
            SegDelete => "SEGMENT DELETE",
            StrDelete => "STRING DELETE",
            StrDeleteRange => "STRING DELETE RANGE",
            LayerClose => "DELETE LAYER",
            LayerCloseAll => "DELETE ALL LAYERS",
            PointInsert => "POINT INSERT",
            SegCopy => "SEGMENT COPY",
            StrCopy => "STRING COPY",
            SegCopyRotate => "SEGMENT COPY ROTATE",
            StrCopyRotate => "STRING COPY ROTATE",
            SegRenumber => "SEGMENT RENUMBER",
            StrRenumber => "STRING RENUMBER",
            StrRenumberRange => "STRING RENUMBER RANGE",
            PointMaths => "GRAPHICS PT MATHS",
            SegMaths => "GRAPHICS SEG MATHS",
            StrMaths => "GRAPHICS STR MATHS",
            LayerMaths => "GRAPHICS LAYER MATHS",
            SegReverse => "SEGMENT REVERSE",
            StrReverse => "STRING REVERSE",
            SegBreak => "SEGMENT BREAK",
            SegJoin => "SEGMENT JOIN",
            SegClose => "SEGMENT CLOSE",
            Smooth => "SMOOTH STRINGS",
            Expand => "EXPAND SEGMENT",
            PointEdit => "POINT EDIT",
            PointNew => "CREATE POINT",
        }
    }

    /// Where it sits in the Edit menu.
    pub fn menu(&self) -> &'static str {
        match self {
            PointMove => "Point > Move",
            SegMove => "Segment > Move",
            StrMove => "String > Move",
            SegRotate => "Segment > Rotate",
            StrRotate => "String > Rotate",
            PointDelete => "Point > Delete",
            SegDelete => "Segment > Delete",
            StrDelete => "String > Delete",
            StrDeleteRange => "String > Delete range",
            LayerClose => "Layer > Close",
            LayerCloseAll => "Layer > Close all",
            PointInsert => "Point > Insert",
            SegCopy => "Segment > Copy",
            StrCopy => "String > Copy",
            SegCopyRotate => "Copy segment constrained by > Rotation",
            StrCopyRotate => "Copy string constrained by > Rotation",
            SegRenumber => "Segment > Renumber",
            StrRenumber => "String > Renumber",
            StrRenumberRange => "String > Renumber range",
            PointMaths => "Point > Maths",
            SegMaths => "Segment > Maths",
            StrMaths => "String > Maths",
            LayerMaths => "Layer > Maths",
            SegReverse => "Segment > Reverse",
            StrReverse => "String > Reverse",
            SegBreak => "Segment > Break",
            SegJoin => "Segment > Join",
            SegClose => "Segment > Close",
            Smooth => "String > Smooth",
            Expand => "Segment > Expand / Contract",
            PointEdit => "Point > Properties",
            PointNew => "Point > New",
        }
    }

    pub fn prompt(&self) -> &'static str {
        match self {
            PointMove => "Select and drag the point to be moved",
            SegMove => "Select and drag the segment to be moved",
            StrMove => "Select and drag the string to be moved",
            SegRotate | SegCopyRotate | StrRotate | StrCopyRotate => "Digitise the pivot point to rotate about",
            PointDelete => "Select the point to be deleted",
            SegDelete => "Select the segment to be deleted",
            StrDelete => "Select the string to be deleted",
            PointInsert => "Select point after which to insert, then drag",
            SegCopy => "Select and drag the segment to be copied",
            StrCopy => "Select and drag the string to be copied",
            SegRenumber => "Select the segment to be renumbered",
            StrRenumber => "Select the string to be renumbered",
            PointMaths => "Select the point to apply the maths to",
            SegMaths => "Select the segment to apply the maths to",
            StrMaths => "Select the string to apply the maths to",
            SegReverse => "Select the segment to be reversed",
            StrReverse => "Select the string to be reversed",
            SegBreak => "Select the point directly before where the break is to be made",
            SegJoin => "Select the first segment to join",
            SegClose => "Select the segment to be closed",
            Expand => "Select the segment to expand or contract",
            PointEdit => "Select the point to edit",
            _ => "",
        }
    }

    fn drag(&self) -> bool {
        matches!(self, PointMove | SegMove | StrMove | SegRotate | StrRotate | PointInsert | SegCopy | StrCopy | SegCopyRotate | StrCopyRotate)
    }

    fn pivot(&self) -> bool {
        matches!(self, SegRotate | StrRotate | SegCopyRotate | StrCopyRotate)
    }

    fn whole_string(&self) -> bool {
        matches!(self, StrMove | StrRotate | StrCopy | StrCopyRotate | StrDelete | StrRenumber | StrReverse | StrMaths)
    }

    /// Whether a left drag in Graphics belongs to this function (not to orbiting).
    pub fn uses_drag(&self) -> bool {
        self.drag()
    }
}

pub struct EditDrag {
    pub sel: Sel,
    pub start: P3,
    pub cur: P3,
}

pub enum EditForm {
    Point { title: &'static str, layer: usize, seg: usize, pt: usize, insert: bool, string: u32, y: f64, x: f64, z: f64, desc: String },
    NewPoint { string: u32, y: f64, x: f64, z: f64, desc: String },
    Renumber { sel: Sel, whole: bool, to: u32 },
    Copy { sel: Sel, whole: bool, to: u32, drag: (P3, P3), pivot: Option<P3> },
    DeleteRange { range: String },
    RenumberRange { from: String, to: String },
    Maths { scope: EditFn, field: String, expr: String },
    Smooth { range: String, spline: bool, parts: u32 },
    Expand { by_distance: bool, amount: f64 },
    Confirm { what: EditFn },
}

pub struct EditState {
    pub f: Option<EditFn>,
    pub pivot: Option<P3>,
    pub first: Option<Sel>,
    pub first_pos: Option<P3>,
    pub drag: Option<EditDrag>,
    pub form: Option<EditForm>,
    pub maths_field: String,
    pub maths_expr: String,
    pub expand_by_distance: bool,
    pub expand_amount: f64,
}

impl Default for EditState {
    fn default() -> Self {
        Self {
            f: None,
            pivot: None,
            first: None,
            first_pos: None,
            drag: None,
            form: None,
            maths_field: "z".into(),
            maths_expr: "z+0".into(),
            expand_by_distance: true,
            expand_amount: 5.0,
        }
    }
}

pub fn edit_from_name(s: &str) -> Option<EditFn> {
    let u = s.trim().to_ascii_uppercase();
    ALL_EDIT.iter().copied().find(|f| f.name() == u).or(match u.as_str() {
        "STRING ROTATE" => Some(StrRotate),
        "SEGMENT ROTATE" => Some(SegRotate),
        "POINT PROPERTIES" => Some(PointEdit),
        "POINT NEW" => Some(PointNew),
        "CLOSE LAYER" => Some(LayerClose),
        "CLOSE ALL LAYERS" | "CLEAR ALL LAYERS" => Some(LayerCloseAll),
        "LAYER MATHS" => Some(LayerMaths),
        "POINT MATHS" => Some(PointMaths),
        "SEGMENT MATHS" => Some(SegMaths),
        "STRING MATHS" => Some(StrMaths),
        "GRAPHICAL SEGMENT BREAK" => Some(SegBreak),
        "GRAPHICAL SEGMENT JOIN" => Some(SegJoin),
        _ => None,
    })
}

/// Parse a range specifier: `7`, `1,8`, `1,10,2`, `150,120,-10`, joined with `;`.
pub fn parse_range(s: &str) -> Option<Vec<i64>> {
    let mut out = Vec::new();
    for part in s.split(';').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let nums: Vec<f64> = part.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
        match nums.as_slice() {
            [a] => out.push(*a as i64),
            [a, b] | [a, b, _] => {
                let step = if nums.len() == 3 { nums[2] } else if b >= a { 1.0 } else { -1.0 };
                if step == 0.0 || (b - a) / step < 0.0 {
                    return None;
                }
                let mut v = *a;
                let mut guard = 0;
                while (step > 0.0 && v <= *b + 1e-9) || (step < 0.0 && v >= *b - 1e-9) {
                    out.push(v.round() as i64);
                    v += step;
                    guard += 1;
                    if guard > 100000 {
                        return None;
                    }
                }
            }
            _ => return None,
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn rot_xy(p: P3, pivot: P3, ang: f64) -> P3 {
    let (s, c) = ang.sin_cos();
    let dx = p.x - pivot.x;
    let dy = p.y - pivot.y;
    P3::new(pivot.x + dx * c - dy * s, pivot.y + dx * s + dy * c, p.z)
}

impl App {
    /// Start an Edit function (it stays on until Esc).
    pub fn edit_start(&mut self, f: EditFn) {
        self.end_digitise();
        self.edit.f = Some(f);
        self.edit.pivot = None;
        self.edit.first = None;
        self.edit.first_pos = None;
        self.edit.drag = None;
        self.tool = Tool::Edit;
        self.msg(format!("> {}", f.name()));
        match f {
            StrDeleteRange => self.edit.form = Some(EditForm::DeleteRange { range: String::new() }),
            StrRenumberRange => self.edit.form = Some(EditForm::RenumberRange { from: String::new(), to: String::new() }),
            LayerMaths | PointMaths | SegMaths | StrMaths => {
                self.edit.form = Some(EditForm::Maths { scope: f, field: self.edit.maths_field.clone(), expr: self.edit.maths_expr.clone() })
            }
            Smooth => self.edit.form = Some(EditForm::Smooth { range: "1,32000".into(), spline: true, parts: 4 }),
            Expand => self.edit.form = Some(EditForm::Expand { by_distance: self.edit.expand_by_distance, amount: self.edit.expand_amount }),
            PointNew => {
                self.edit.form = Some(EditForm::NewPoint { string: self.digit_string, y: 0.0, x: 0.0, z: self.digit_z, desc: String::new() })
            }
            LayerClose | LayerCloseAll => {
                let modified = if f == LayerClose {
                    self.layers.get(self.active).map(|l| l.modified).unwrap_or(false)
                } else {
                    self.layers.iter().any(|l| l.modified)
                };
                if modified {
                    self.edit.form = Some(EditForm::Confirm { what: f });
                } else {
                    self.edit_close_layers(f);
                }
            }
            _ => self.msg(f.prompt()),
        }
    }

    pub fn edit_cancel(&mut self) {
        self.edit.f = None;
        self.edit.drag = None;
        self.edit.first = None;
        self.edit.pivot = None;
        self.tool = Tool::Select;
        self.msg("Function cancelled");
    }

    pub fn edit_close_layers(&mut self, f: EditFn) {
        if f == LayerClose {
            let a = self.active;
            let n = self.layers.get(a).map(|l| l.name.clone()).unwrap_or_default();
            self.delete_layer(a);
            self.msg(format!("Layer {} closed", n));
        } else {
            self.layers = vec![Layer::new("main graphics layer")];
            self.active = 0;
            self.sel = None;
            self.hover = None;
            self.digitising = None;
            self.msg("All layers closed");
        }
        self.edit.f = None;
        self.tool = Tool::Select;
    }

    /// A selection must be in the active layer.
    fn edit_pick(&mut self, pos: Pos2, c: Pos2, need_point: bool) -> Option<Sel> {
        let s = self.pick(pos, c)?;
        if need_point {
            let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
            if self.cam.project(&p, c).0.distance(pos) > 9.0 {
                return None;
            }
        }
        if s.layer != self.active {
            self.msg("The point selected is not in the working layer and cannot be edited");
            return None;
        }
        Some(s)
    }

    fn segs_of(&self, s: Sel, whole: bool) -> Vec<usize> {
        let l = &self.layers[s.layer];
        if whole {
            let sn = l.segments[s.seg].string;
            (0..l.segments.len()).filter(|&i| l.segments[i].string == sn).collect()
        } else {
            vec![s.seg]
        }
    }

    /// Move or rotate a point as the drag says.
    fn edit_xf(&self, p: P3, start: P3, cur: P3, pivot: Option<P3>) -> P3 {
        match pivot {
            Some(pv) => {
                let a0 = (start.y - pv.y).atan2(start.x - pv.x);
                let a1 = (cur.y - pv.y).atan2(cur.x - pv.x);
                rot_xy(p, pv, a1 - a0)
            }
            None => P3::new(p.x + cur.x - start.x, p.y + cur.y - start.y, p.z + cur.z - start.z),
        }
    }

    /// Left click in Graphics while an Edit function runs.
    pub fn edit_click(&mut self, pos: Pos2, c: Pos2) {
        let Some(f) = self.edit.f else { return };
        if f.pivot() && self.edit.pivot.is_none() {
            let hit = self.pick(pos, c).filter(|s| {
                let p = self.layers[s.layer].segments[s.seg].pts[s.pt].p;
                self.cam.project(&p, c).0.distance(pos) < 9.0
            });
            let p = match hit {
                Some(s) => Some(self.layers[s.layer].segments[s.seg].pts[s.pt].p),
                None => self.cam.unproject(pos, c, self.digit_z),
            };
            if let Some(p) = p {
                self.edit.pivot = Some(p);
                self.msg(format!("Pivot point Y {:.3}  X {:.3}", p.y, p.x));
                self.msg(if f == SegRotate || f == SegCopyRotate {
                    "Select the segment and drag it about the pivot point"
                } else {
                    "Select the string and drag it about the pivot point"
                });
            }
            return;
        }
        if f.drag() {
            return;
        }
        // the toolbar's break and join are the graphical versions (0x1401168d0, 0x14010b340)
        if f == SegBreak {
            self.edit_break(pos, c);
            return;
        }
        if f == SegJoin {
            self.edit_join(pos, c);
            return;
        }
        let need_point = matches!(f, PointDelete | PointEdit | PointMaths);
        let Some(s) = self.edit_pick(pos, c, need_point) else {
            if self.pick(pos, c).is_none() {
                self.msg(f.prompt());
            }
            return;
        };
        let a = s.layer;
        let sn = self.layers[a].segments[s.seg].string;
        match f {
            PointDelete => {
                self.layers[a].push_undo();
                let seg = &mut self.layers[a].segments[s.seg];
                let closed = seg.is_closed();
                seg.pts.remove(s.pt);
                if closed && (s.pt == 0 || s.pt == seg.pts.len()) && seg.pts.len() >= 2 {
                    // keep a closed segment closed when its shared end point goes
                    if s.pt == 0 {
                        let f0 = seg.pts[0].clone();
                        let n = seg.pts.len();
                        seg.pts[n - 1] = f0;
                    } else {
                        let last = seg.pts[seg.pts.len() - 1].clone();
                        seg.pts[0] = last;
                    }
                }
                if seg.pts.is_empty() {
                    self.layers[a].segments.remove(s.seg);
                }
                self.msg(format!("Point deleted from string {}", sn));
            }
            SegDelete => {
                self.layers[a].push_undo();
                self.layers[a].segments.remove(s.seg);
                self.msg(format!("Segment of string {} deleted", sn));
            }
            StrDelete => {
                self.layers[a].push_undo();
                self.layers[a].segments.retain(|x| x.string != sn);
                self.msg(format!("String {} deleted", sn));
            }
            SegReverse | StrReverse => {
                self.layers[a].push_undo();
                for i in self.segs_of(s, f == StrReverse) {
                    self.layers[a].segments[i].pts.reverse();
                }
                self.msg(format!("String {} reversed", sn));
            }
            SegClose => {
                let seg = &self.layers[a].segments[s.seg];
                if seg.is_closed() {
                    self.msg("The selected segment is already closed");
                } else if seg.pts.len() < 3 {
                    self.msg("The segment needs at least 3 points to be closed");
                } else {
                    self.layers[a].push_undo();
                    let f0 = self.layers[a].segments[s.seg].pts[0].clone();
                    self.layers[a].segments[s.seg].pts.push(f0);
                    let d = self.layers[a].segments[s.seg].direction();
                    self.msg(format!("String {} segment closed ({})", sn, d));
                }
            }
            SegRenumber | StrRenumber => {
                self.edit.form = Some(EditForm::Renumber { sel: s, whole: f == StrRenumber, to: sn });
            }
            PointEdit => {
                let p = self.layers[a].segments[s.seg].pts[s.pt].clone();
                self.edit.form = Some(EditForm::Point {
                    title: "POINT EDIT",
                    layer: a,
                    seg: s.seg,
                    pt: s.pt,
                    insert: false,
                    string: sn,
                    y: p.p.y,
                    x: p.p.x,
                    z: p.p.z,
                    desc: p.desc,
                });
            }
            PointMaths | SegMaths | StrMaths => {
                let (field, expr) = (self.edit.maths_field.clone(), self.edit.maths_expr.clone());
                self.layers[a].push_undo();
                let segs = self.segs_of(s, f == StrMaths);
                let mut n = 0;
                let mut err = None;
                for i in segs {
                    let range: Vec<usize> = if f == PointMaths { vec![s.pt] } else { (0..self.layers[a].segments[i].pts.len()).collect() };
                    for k in range {
                        match crate::edit_forms::apply_maths(&mut self.layers[a].segments[i].pts[k], &field, &expr) {
                            Ok(()) => n += 1,
                            Err(e) => err = Some(e),
                        }
                    }
                }
                match err {
                    Some(e) => self.msg(format!("**ERROR: {}", e)),
                    None => self.msg(format!("{} = {} applied to {} points", field, expr, n)),
                }
            }
            Expand => self.edit_expand(s),
            _ => {}
        }
    }

    /// Left-drag for the move, rotate, copy and insert functions.
    pub fn edit_drag(&mut self, resp: &egui::Response, c: Pos2) {
        let Some(f) = self.edit.f else { return };
        if !f.drag() {
            return;
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if f.pivot() && self.edit.pivot.is_none() {
                self.msg("Digitise the pivot point to rotate about");
                return;
            }
            let origin = resp.ctx.input(|i| i.pointer.press_origin());
            let need_point = matches!(f, PointMove | PointInsert);
            if let Some(o) = origin {
                if let Some(s) = self.edit_pick(o, c, need_point) {
                    let z = self.layers[s.layer].segments[s.seg].pts[s.pt].p.z;
                    if let Some(start) = self.cam.unproject(o, c, z) {
                        self.edit.drag = Some(EditDrag { sel: s, start, cur: start });
                    }
                }
            }
        }
        if let (Some(d), Some(hp)) = (self.edit.drag.as_mut(), resp.interact_pointer_pos()) {
            if let Some(p) = self.cam.unproject(hp, c, d.start.z) {
                d.cur = p;
            }
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(d) = self.edit.drag.take() {
                self.edit_finish_drag(f, d);
            }
        }
    }

    fn edit_finish_drag(&mut self, f: EditFn, d: EditDrag) {
        let s = d.sel;
        let a = s.layer;
        let sn = self.layers[a].segments[s.seg].string;
        let pivot = if f.pivot() { self.edit.pivot } else { None };
        match f {
            PointMove => {
                self.layers[a].push_undo();
                let old = self.layers[a].segments[s.seg].pts[s.pt].p;
                let np = self.edit_xf(old, d.start, d.cur, None);
                let seg = &mut self.layers[a].segments[s.seg];
                let closed = seg.is_closed();
                let n = seg.pts.len();
                seg.pts[s.pt].p = np;
                if closed && (s.pt == 0 || s.pt == n - 1) {
                    let other = if s.pt == 0 { n - 1 } else { 0 };
                    seg.pts[other].p = np;
                }
                self.msg(format!("Point moved to Y {:.3}  X {:.3}  Z {:.3}", np.y, np.x, np.z));
            }
            SegMove | StrMove | SegRotate | StrRotate => {
                self.layers[a].push_undo();
                for i in self.segs_of(s, f.whole_string()) {
                    for k in 0..self.layers[a].segments[i].pts.len() {
                        let p = self.layers[a].segments[i].pts[k].p;
                        self.layers[a].segments[i].pts[k].p = self.edit_xf(p, d.start, d.cur, pivot);
                    }
                }
                match pivot {
                    Some(pv) => {
                        let a0 = (d.start.y - pv.y).atan2(d.start.x - pv.x);
                        let a1 = (d.cur.y - pv.y).atan2(d.cur.x - pv.x);
                        let deg = (-(a1 - a0)).to_degrees().rem_euclid(360.0);
                        self.msg(format!("String {} rotated {} (DDD.MMSS clockwise)", sn, to_dddmmss(deg)));
                    }
                    None => self.msg(format!(
                        "String {} moved by Y {:.3}  X {:.3}  Z {:.3}",
                        sn,
                        d.cur.y - d.start.y,
                        d.cur.x - d.start.x,
                        d.cur.z - d.start.z
                    )),
                }
            }
            PointInsert => {
                let base = self.layers[a].segments[s.seg].pts[s.pt].clone();
                self.edit.form = Some(EditForm::Point {
                    title: "POINT INSERT",
                    layer: a,
                    seg: s.seg,
                    pt: s.pt,
                    insert: true,
                    string: sn,
                    y: d.cur.y,
                    x: d.cur.x,
                    z: base.p.z,
                    desc: String::new(),
                });
            }
            SegCopy | StrCopy | SegCopyRotate | StrCopyRotate => {
                self.edit.form = Some(EditForm::Copy { sel: s, whole: f.whole_string(), to: sn, drag: (d.start, d.cur), pivot });
            }
            _ => {}
        }
    }

    /// Copy segments with the drag's move or rotation, as a new string number.
    pub fn edit_do_copy(&mut self, s: Sel, whole: bool, to: u32, drag: (P3, P3), pivot: Option<P3>) {
        let a = s.layer;
        if a >= self.layers.len() || s.seg >= self.layers[a].segments.len() {
            return;
        }
        self.layers[a].push_undo();
        let mut added = 0;
        for i in self.segs_of(s, whole) {
            let mut seg = self.layers[a].segments[i].clone();
            for p in seg.pts.iter_mut() {
                p.p = self.edit_xf(p.p, drag.0, drag.1, pivot);
            }
            seg.string = to;
            self.layers[a].segments.push(seg);
            added += 1;
        }
        self.msg(format!("{} segment(s) copied to string {}", added, to));
    }

    /// Expand or contract a segment; the result is added as a new segment of the same string.
    fn edit_expand(&mut self, s: Sel) {
        let a = s.layer;
        let seg = self.layers[a].segments[s.seg].clone();
        let n = seg.pts.len();
        if n < 2 {
            return;
        }
        let closed = seg.is_closed();
        let amount = self.edit.expand_amount;
        let mut out = seg.clone();
        if self.edit.expand_by_distance {
            // offset outward (to the outside of a closed segment, to the left of an open one)
            let sign = if closed && seg.signed_area() < 0.0 { -1.0 } else { 1.0 };
            let m = if closed { n - 1 } else { n };
            let pt = |i: usize| seg.pts[i].p;
            for i in 0..m {
                let prev = if i > 0 { Some(pt(i - 1)) } else if closed { Some(pt(m - 1)) } else { None };
                let next = if i + 1 < m { Some(pt(i + 1)) } else if closed { Some(pt(0)) } else { None };
                let p = pt(i);
                let norm = |a: P3, b: P3| {
                    let dx = b.x - a.x;
                    let dy = b.y - a.y;
                    let l = (dx * dx + dy * dy).sqrt().max(1e-12);
                    (-dy / l, dx / l)
                };
                let (nx, ny) = match (prev, next) {
                    (Some(pr), Some(nx)) => {
                        let n1 = norm(pr, p);
                        let n2 = norm(p, nx);
                        let (sx, sy) = (n1.0 + n2.0, n1.1 + n2.1);
                        let l = (sx * sx + sy * sy).sqrt().max(1e-12);
                        let (ux, uy) = (sx / l, sy / l);
                        let cosh = (ux * n1.0 + uy * n1.1).max(0.25);
                        (ux / cosh, uy / cosh)
                    }
                    (None, Some(nx)) => norm(p, nx),
                    (Some(pr), None) => norm(pr, p),
                    (None, None) => (0.0, 0.0),
                };
                // walking a clockwise loop, the left side is the outside; for an anticlockwise
                // loop it is the inside, so flip (clockwise = positive area in the original)
                let k = sign * amount;
                out.pts[i].p = P3::new(p.x + nx * k, p.y + ny * k, p.z);
            }
            if closed {
                out.pts[n - 1] = out.pts[0].clone();
            }
        } else {
            if !closed {
                self.msg("Expanding by a percentage works only on closed segments");
                return;
            }
            let m = n - 1;
            let cx = seg.pts[..m].iter().map(|p| p.p.x).sum::<f64>() / m as f64;
            let cy = seg.pts[..m].iter().map(|p| p.p.y).sum::<f64>() / m as f64;
            let f = (1.0 + amount / 100.0).max(0.0).sqrt();
            for p in out.pts.iter_mut() {
                p.p.x = cx + (p.p.x - cx) * f;
                p.p.y = cy + (p.p.y - cy) * f;
            }
        }
        self.layers[a].push_undo();
        let (old_a, new_a) = (seg.signed_area().abs(), out.signed_area().abs());
        self.layers[a].segments.push(out);
        self.msg(format!(
            "New segment added to string {}{}",
            seg.string,
            if closed { format!(" (area {:.3} -> {:.3})", old_a, new_a) } else { String::new() }
        ));
    }

    /// Feedback while dragging, the pivot and a first selection.
    pub fn edit_overlay(&self, painter: &egui::Painter, c: Pos2) {
        let col = if self.black_bg { Color32::WHITE } else { Color32::BLACK };
        if let Some(pv) = self.edit.pivot {
            let p = self.cam.project(&pv, c).0;
            painter.circle_stroke(p, 6.0, Stroke::new(1.5_f32, Color32::from_rgb(255, 0, 255)));
            painter.line_segment([p - egui::vec2(9.0, 0.0), p + egui::vec2(9.0, 0.0)], Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 255)));
            painter.line_segment([p - egui::vec2(0.0, 9.0), p + egui::vec2(0.0, 9.0)], Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 255)));
        }
        if let Some(s) = self.edit.first {
            if let Some(seg) = self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)) {
                let pts: Vec<Pos2> = seg.pts.iter().map(|p| self.cam.project(&p.p, c).0).collect();
                painter.add(Shape::line(pts, Stroke::new(3.0_f32, Color32::from_rgb(0, 255, 255))));
            }
        }
        let (Some(f), Some(d)) = (self.edit.f, self.edit.drag.as_ref()) else { return };
        let s = d.sel;
        let Some(l) = self.layers.get(s.layer) else { return };
        let pivot = if f.pivot() { self.edit.pivot } else { None };
        if matches!(f, PointMove | PointInsert) {
            let seg = &l.segments[s.seg];
            let np = self.cam.project(&d.cur, c).0;
            if f == PointMove {
                if s.pt > 0 {
                    painter.line_segment([self.cam.project(&seg.pts[s.pt - 1].p, c).0, np], Stroke::new(1.0_f32, col));
                }
                if s.pt + 1 < seg.pts.len() {
                    painter.line_segment([np, self.cam.project(&seg.pts[s.pt + 1].p, c).0], Stroke::new(1.0_f32, col));
                }
            } else {
                painter.line_segment([self.cam.project(&seg.pts[s.pt].p, c).0, np], Stroke::new(1.0_f32, col));
                if s.pt + 1 < seg.pts.len() {
                    painter.line_segment([np, self.cam.project(&seg.pts[s.pt + 1].p, c).0], Stroke::new(1.0_f32, col));
                }
            }
            painter.circle_stroke(np, 4.0, Stroke::new(1.0_f32, col));
            return;
        }
        for i in self.segs_of(s, f.whole_string()) {
            let pts: Vec<Pos2> = l.segments[i]
                .pts
                .iter()
                .map(|p| self.cam.project(&self.edit_xf(p.p, d.start, d.cur, pivot), c).0)
                .collect();
            painter.add(Shape::line(pts, Stroke::new(1.0_f32, col)));
        }
    }
}
