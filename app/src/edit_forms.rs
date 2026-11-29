//! Forms of the Edit functions, the maths expressions (X, Y, Z, D1... with + - * / ^ and
//! brackets, as the Properties pane accepts) and string smoothing.

use crate::app::*;
use crate::edit::*;
use crate::model::*;
use eframe::egui::{self, RichText};

// ---------------------------------------------------------------- maths expressions

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    p: &'a Point,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(c) = self.peek() {
            if c == b'+' || c == b'-' {
                self.i += 1;
                let r = self.term()?;
                v = if c == b'+' { v + r } else { v - r };
            } else {
                break;
            }
        }
        Ok(v)
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        while let Some(c) = self.peek() {
            if c == b'*' || c == b'/' {
                self.i += 1;
                let r = self.power()?;
                if c == b'/' && r == 0.0 {
                    return Err("division by zero".into());
                }
                v = if c == b'*' { v * r } else { v / r };
            } else {
                break;
            }
        }
        Ok(v)
    }
    fn power(&mut self) -> Result<f64, String> {
        let b = self.unary()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            let e = self.power()?;
            return Ok(b.powf(e));
        }
        Ok(b)
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some(b'+') => {
                self.i += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(b')') {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => {
                let st = self.i;
                while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.' || self.s[self.i] == b'e' || self.s[self.i] == b'E') {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[st..self.i]).unwrap().parse::<f64>().map_err(|_| "bad number".to_string())
            }
            Some(c) if c.is_ascii_alphabetic() => {
                let st = self.i;
                while self.i < self.s.len() && self.s[self.i].is_ascii_alphanumeric() {
                    self.i += 1;
                }
                let name = std::str::from_utf8(&self.s[st..self.i]).unwrap().to_ascii_lowercase();
                field_value(self.p, &name)
            }
            _ => Err("expression expected".into()),
        }
    }
}

fn field_value(p: &Point, name: &str) -> Result<f64, String> {
    match name {
        "x" => Ok(p.p.x),
        "y" => Ok(p.p.y),
        "z" => Ok(p.p.z),
        d if d.starts_with('d') => {
            let k: usize = d[1..].parse().map_err(|_| format!("unknown field {}", name))?;
            if k == 0 || k > 100 {
                return Err(format!("unknown field {}", name));
            }
            let v = p.desc.split(',').nth(k - 1).map(|s| s.trim()).unwrap_or("");
            v.parse::<f64>().map_err(|_| format!("D{} is not a number ('{}')", k, v))
        }
        _ => Err(format!("unknown field {}", name)),
    }
}

pub fn eval(expr: &str, p: &Point) -> Result<f64, String> {
    let mut ps = Parser { s: expr.as_bytes(), i: 0, p };
    let v = ps.expr()?;
    if ps.peek().is_some() {
        return Err(format!("unexpected text in '{}'", expr));
    }
    Ok(v)
}

/// field = expression, for one point. The field is X, Y, Z or D1..D100.
pub fn apply_maths(p: &mut Point, field: &str, expr: &str) -> Result<(), String> {
    let v = eval(expr, p)?;
    let f = field.trim().to_ascii_lowercase();
    match f.as_str() {
        "x" => p.p.x = v,
        "y" => p.p.y = v,
        "z" => p.p.z = v,
        d if d.starts_with('d') => {
            let k: usize = d[1..].parse().map_err(|_| format!("unknown field {}", field))?;
            if k == 0 || k > 100 {
                return Err(format!("unknown field {}", field));
            }
            let mut parts: Vec<String> = if p.desc.is_empty() { Vec::new() } else { p.desc.split(',').map(|s| s.trim().to_string()).collect() };
            while parts.len() < k {
                parts.push(String::new());
            }
            parts[k - 1] = format!("{:.3}", v);
            p.desc = parts.join(",");
        }
        _ => return Err(format!("unknown field {}", field)),
    }
    Ok(())
}

// ---------------------------------------------------------------- smoothing

fn catmull(p0: P3, p1: P3, p2: P3, p3: P3, t: f64) -> P3 {
    let t2 = t * t;
    let t3 = t2 * t;
    let f = |a: f64, b: f64, c: f64, d: f64| 0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
    P3::new(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y), f(p0.z, p1.z, p2.z, p3.z))
}

/// Smooth a segment: every original point is kept and `parts - 1` points are added between
/// each pair on a cubic curve through the neighbours. With `spline`, lines shorter than 0.01
/// are dropped, as the original does for its cubic spline method.
pub fn smooth_segment(seg: &Segment, parts: u32, spline: bool) -> Segment {
    let n = seg.pts.len();
    if n < 3 || parts < 2 {
        return seg.clone();
    }
    let closed = seg.is_closed();
    let m = if closed { n - 1 } else { n };
    let at = |i: isize| -> P3 {
        if closed {
            seg.pts[i.rem_euclid(m as isize) as usize].p
        } else {
            seg.pts[i.clamp(0, m as isize - 1) as usize].p
        }
    };
    let mut out: Vec<Point> = Vec::new();
    let spans = if closed { m } else { m - 1 };
    for i in 0..spans {
        let ii = i as isize;
        out.push(seg.pts[i].clone());
        for k in 1..parts {
            let t = k as f64 / parts as f64;
            let p = catmull(at(ii - 1), at(ii), at(ii + 1), at(ii + 2), t);
            out.push(Point { p, desc: seg.pts[i].desc.clone() });
        }
    }
    if closed {
        out.push(out[0].clone());
    } else {
        out.push(seg.pts[n - 1].clone());
    }
    if spline {
        let mut kept: Vec<Point> = Vec::new();
        for p in out {
            if kept.last().map(|q| q.p.dist3d(&p.p) < 0.01).unwrap_or(false) {
                continue;
            }
            kept.push(p);
        }
        out = kept;
    }
    Segment { string: seg.string, pts: out }
}

// ---------------------------------------------------------------- forms

impl App {
    pub fn edit_forms(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.edit.form.take() else { return };
        let mut open = true;
        let mut apply = false;
        let layer_name = self.layers.get(self.active).map(|l| l.name.clone()).unwrap_or_default();
        let title = match &form {
            EditForm::Point { title, .. } => format!("Enter/Edit a point - {}", title),
            EditForm::NewPoint { .. } => "Create point by coordinates".to_string(),
            EditForm::Renumber { whole, .. } => if *whole { "Renumber a string".into() } else { "Renumber a segment".into() },
            EditForm::Copy { whole, .. } => if *whole { "Copy a string".into() } else { "Copy a string segment".into() },
            EditForm::DeleteRange { .. } => "String delete range".into(),
            EditForm::RenumberRange { .. } => "String renumber range".into(),
            EditForm::Maths { scope, .. } => format!("{} maths", scope.menu().split(' ').next().unwrap_or("")),
            EditForm::Smooth { .. } => "Smooth strings".into(),
            EditForm::Expand { .. } => "Expand or contract a segment".into(),
            EditForm::Confirm { .. } => "Confirm further processing".into(),
        };
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            match &mut form {
                EditForm::Point { string, y, x, z, desc, .. } => {
                    egui::Grid::new("ptform").num_columns(2).show(ui, |ui| {
                        ui.label("String");
                        ui.label(string.to_string());
                        ui.end_row();
                        ui.label("Y value");
                        ui.add(egui::DragValue::new(y).speed(0.1).fixed_decimals(3));
                        ui.end_row();
                        ui.label("X value");
                        ui.add(egui::DragValue::new(x).speed(0.1).fixed_decimals(3));
                        ui.end_row();
                        ui.label("Z value");
                        ui.add(egui::DragValue::new(z).speed(0.1).fixed_decimals(3));
                        ui.end_row();
                        ui.label("Descriptions");
                        ui.add(egui::TextEdit::singleline(desc).desired_width(200.0).hint_text("D1,D2,..."));
                        ui.end_row();
                    });
                }
                EditForm::NewPoint { string, y, x, z, desc } => {
                    egui::Grid::new("newptform").num_columns(2).show(ui, |ui| {
                        ui.label("String");
                        ui.add(egui::DragValue::new(string).range(1..=32000));
                        ui.end_row();
                        ui.label("Y value");
                        ui.add(egui::DragValue::new(y).speed(1.0).fixed_decimals(3));
                        ui.end_row();
                        ui.label("X value");
                        ui.add(egui::DragValue::new(x).speed(1.0).fixed_decimals(3));
                        ui.end_row();
                        ui.label("Z value");
                        ui.add(egui::DragValue::new(z).speed(1.0).fixed_decimals(3));
                        ui.end_row();
                        ui.label("Descriptions");
                        ui.add(egui::TextEdit::singleline(desc).desired_width(200.0).hint_text("D1,D2,..."));
                        ui.end_row();
                    });
                    ui.label(RichText::new("The point is added to the end of the digitiser string.").weak().small());
                }
                EditForm::Renumber { sel, to, whole } => {
                    let l = &self.layers[sel.layer];
                    let from = l.segments.get(sel.seg).map(|s| s.string).unwrap_or(0);
                    egui::Grid::new("renform").num_columns(2).show(ui, |ui| {
                        ui.label("Layer name");
                        ui.label(&l.name);
                        ui.end_row();
                        ui.label("Renumber string");
                        ui.label(from.to_string());
                        ui.end_row();
                        if !*whole {
                            let segno = l.segments[..=sel.seg].iter().filter(|s| s.string == from).count();
                            ui.label("segment");
                            ui.label(segno.to_string());
                            ui.end_row();
                        }
                        ui.label("to string");
                        ui.add(egui::DragValue::new(to).range(1..=32000));
                        ui.end_row();
                    });
                }
                EditForm::Copy { sel, to, .. } => {
                    let l = &self.layers[sel.layer];
                    let from = l.segments.get(sel.seg).map(|s| s.string).unwrap_or(0);
                    egui::Grid::new("copyform").num_columns(2).show(ui, |ui| {
                        ui.label("From layer");
                        ui.label(&l.name);
                        ui.end_row();
                        ui.label("String");
                        ui.label(from.to_string());
                        ui.end_row();
                        ui.label("To layer");
                        ui.label(&layer_name);
                        ui.end_row();
                        ui.label("String");
                        ui.add(egui::DragValue::new(to).range(1..=32000));
                        ui.end_row();
                    });
                }
                EditForm::DeleteRange { range } => {
                    egui::Grid::new("delrange").num_columns(2).show(ui, |ui| {
                        ui.label("Layer");
                        ui.label(&layer_name);
                        ui.end_row();
                        ui.label("String range");
                        ui.add(egui::TextEdit::singleline(range).desired_width(160.0).hint_text("e.g. 1,5;23"));
                        ui.end_row();
                    });
                }
                EditForm::RenumberRange { from, to } => {
                    egui::Grid::new("renrange").num_columns(2).show(ui, |ui| {
                        ui.label("Layer");
                        ui.label(&layer_name);
                        ui.end_row();
                        ui.label("String range from");
                        ui.add(egui::TextEdit::singleline(from).desired_width(160.0).hint_text("e.g. 1,5"));
                        ui.end_row();
                        ui.label("String range to");
                        ui.add(egui::TextEdit::singleline(to).desired_width(160.0).hint_text("e.g. 10,50,10 or 10"));
                        ui.end_row();
                    });
                    ui.label(RichText::new("One-to-one (1,5 -> 10,50,10) or many-to-one (1,5 -> 10).").weak().small());
                }
                EditForm::Maths { scope, field, expr } => {
                    egui::Grid::new("mathsform").num_columns(2).show(ui, |ui| {
                        ui.label("Field");
                        egui::ComboBox::from_id_salt("mathsfield").selected_text(field.to_uppercase()).show_ui(ui, |ui| {
                            for f in ["x", "y", "z", "d1", "d2", "d3", "d4", "d5"] {
                                ui.selectable_value(field, f.to_string(), f.to_uppercase());
                            }
                        });
                        ui.end_row();
                        ui.label("Expression");
                        ui.add(egui::TextEdit::singleline(expr).desired_width(200.0).hint_text("e.g. z*2.5 or d2+d3"));
                        ui.end_row();
                    });
                    ui.label(RichText::new(match scope {
                        EditFn::LayerMaths => "Applied to every point of the active layer.",
                        EditFn::PointMaths => "Then select the points to apply it to.",
                        EditFn::SegMaths => "Then select the segments to apply it to.",
                        _ => "Then select the strings to apply it to.",
                    }).weak().small());
                }
                EditForm::Smooth { range, spline, parts } => {
                    egui::Grid::new("smoothform").num_columns(2).show(ui, |ui| {
                        ui.label("Layer");
                        ui.label(&layer_name);
                        ui.end_row();
                        ui.label("String range");
                        ui.add(egui::TextEdit::singleline(range).desired_width(160.0));
                        ui.end_row();
                        ui.label("Method");
                        ui.vertical(|ui| {
                            ui.radio_value(spline, true, "Cubic spline curve fitting");
                            ui.radio_value(spline, false, "Simple cubic interpolation");
                        });
                        ui.end_row();
                        ui.label("Sub-segments per line");
                        ui.add(egui::DragValue::new(parts).range(2..=50));
                        ui.end_row();
                    });
                }
                EditForm::Expand { by_distance, amount } => {
                    egui::Grid::new("expandform").num_columns(2).show(ui, |ui| {
                        ui.label("By");
                        ui.horizontal(|ui| {
                            ui.radio_value(by_distance, true, "Distance");
                            ui.radio_value(by_distance, false, "Percentage");
                        });
                        ui.end_row();
                        ui.label("Offset amount");
                        ui.add(egui::DragValue::new(amount).speed(0.5));
                        ui.end_row();
                    });
                    ui.label(RichText::new("A negative amount contracts. The new segment is added to the string.").weak().small());
                }
                EditForm::Confirm { what } => {
                    ui.label(if *what == EditFn::LayerClose {
                        format!("Layer {} has been modified. Close it without saving?", layer_name)
                    } else {
                        "Some layers have been modified. Close all layers without saving?".to_string()
                    });
                }
            }
            apply = ui.button("Apply").clicked();
        });
        if apply {
            self.edit_apply_form(form);
            return;
        }
        if open {
            self.edit.form = Some(form);
        } else if matches!(self.edit.f, Some(EditFn::StrDeleteRange | EditFn::StrRenumberRange | EditFn::LayerMaths | EditFn::Smooth | EditFn::PointNew | EditFn::LayerClose | EditFn::LayerCloseAll)) {
            // functions that are only a form end when the form is cancelled
            self.edit.f = None;
            self.tool = Tool::Select;
        }
    }

    fn edit_apply_form(&mut self, form: EditForm) {
        let a = self.active;
        match form {
            EditForm::Point { layer, seg, pt, insert, y, x, z, desc, .. } => {
                if layer >= self.layers.len() || seg >= self.layers[layer].segments.len() {
                    return;
                }
                self.layers[layer].push_undo();
                let np = P3::new(x, y, z);
                if insert {
                    self.layers[layer].segments[seg].pts.insert(pt + 1, Point { p: np, desc });
                    self.msg(format!("Point inserted: Y {:.3}  X {:.3}  Z {:.3}", y, x, z));
                } else {
                    let s = &mut self.layers[layer].segments[seg];
                    let closed = s.is_closed();
                    let n = s.pts.len();
                    s.pts[pt].p = np;
                    s.pts[pt].desc = desc;
                    if closed && (pt == 0 || pt == n - 1) {
                        let other = if pt == 0 { n - 1 } else { 0 };
                        s.pts[other].p = np;
                    }
                    self.msg(format!("Point changed to Y {:.3}  X {:.3}  Z {:.3}", y, x, z));
                }
                self.msg(self.edit.f.map(|f| f.prompt()).unwrap_or(""));
            }
            EditForm::NewPoint { string, y, x, z, desc } => {
                if string != self.digit_string {
                    self.digit_string = string;
                    self.dig.last_string = string;
                    self.dig.new_segment = true;
                }
                self.dig_append(P3::new(x, y, z), desc);
                self.msg(format!("Point created in string {}: Y {:.3}  X {:.3}  Z {:.3}", string, y, x, z));
                self.edit.form = Some(EditForm::NewPoint { string, y, x, z, desc: String::new() });
            }
            EditForm::Renumber { sel, whole, to } => {
                if sel.layer < self.layers.len() && sel.seg < self.layers[sel.layer].segments.len() {
                    self.layers[sel.layer].push_undo();
                    let from = self.layers[sel.layer].segments[sel.seg].string;
                    if whole {
                        for s in self.layers[sel.layer].segments.iter_mut().filter(|s| s.string == from) {
                            s.string = to;
                        }
                    } else {
                        self.layers[sel.layer].segments[sel.seg].string = to;
                    }
                    self.msg(format!("String {} renumbered to {}", from, to));
                }
            }
            EditForm::Copy { sel, whole, to, drag, pivot } => self.edit_do_copy(sel, whole, to, drag, pivot),
            EditForm::DeleteRange { range } => match parse_range(&range) {
                Some(r) => {
                    self.layers[a].push_undo();
                    let before = self.layers[a].segments.len();
                    self.layers[a].segments.retain(|s| !r.contains(&(s.string as i64)));
                    let n = before - self.layers[a].segments.len();
                    self.msg(format!("{} segments deleted from strings {}", n, range));
                    self.edit.f = None;
                    self.tool = Tool::Select;
                }
                None => {
                    self.msg(format!("**ERROR: '{}' is not a valid range", range));
                    self.edit.form = Some(EditForm::DeleteRange { range });
                }
            },
            EditForm::RenumberRange { from, to } => {
                let (Some(f), Some(t)) = (parse_range(&from), parse_range(&to)) else {
                    self.msg("**ERROR: enter valid ranges");
                    self.edit.form = Some(EditForm::RenumberRange { from, to });
                    return;
                };
                if t.len() != 1 && t.len() != f.len() {
                    self.msg("**ERROR: the 'to' range must have one value, or as many values as the 'from' range");
                    self.edit.form = Some(EditForm::RenumberRange { from, to });
                    return;
                }
                self.layers[a].push_undo();
                let mut n = 0;
                for s in self.layers[a].segments.iter_mut() {
                    if let Some(i) = f.iter().position(|&v| v == s.string as i64) {
                        let nv = if t.len() == 1 { t[0] } else { t[i] };
                        s.string = nv.clamp(1, 32000) as u32;
                        n += 1;
                    }
                }
                self.msg(format!("{} segments renumbered", n));
                self.edit.f = None;
                self.tool = Tool::Select;
            }
            EditForm::Maths { scope, field, expr } => {
                // check the expression on a sample point first
                if let Err(e) = eval(&expr, &Point::new(1.0, 1.0, 1.0)).or_else(|e| if e.starts_with('D') { Ok(0.0) } else { Err(e) }) {
                    self.msg(format!("**ERROR: {}", e));
                    self.edit.form = Some(EditForm::Maths { scope, field, expr });
                    return;
                }
                self.edit.maths_field = field.clone();
                self.edit.maths_expr = expr.clone();
                if scope == EditFn::LayerMaths {
                    self.layers[a].push_undo();
                    let mut n = 0;
                    let mut err = None;
                    for s in self.layers[a].segments.iter_mut() {
                        for p in s.pts.iter_mut() {
                            match apply_maths(p, &field, &expr) {
                                Ok(()) => n += 1,
                                Err(e) => err = Some(e),
                            }
                        }
                    }
                    if let Some(e) = err {
                        self.msg(format!("**ERROR: {}", e));
                    }
                    self.msg(format!("{} = {} applied to {} points of layer {}", field.to_uppercase(), expr, n, self.layers[a].name));
                    self.edit.f = None;
                    self.tool = Tool::Select;
                } else {
                    self.msg(scope.prompt());
                }
            }
            EditForm::Smooth { range, spline, parts } => match parse_range(&range) {
                Some(r) => {
                    self.layers[a].push_undo();
                    let mut n = 0;
                    for s in self.layers[a].segments.iter_mut() {
                        if r.contains(&(s.string as i64)) && s.pts.len() >= 3 {
                            *s = smooth_segment(s, parts, spline);
                            n += 1;
                        }
                    }
                    self.msg(format!("{} segments smoothed", n));
                    self.edit.f = None;
                    self.tool = Tool::Select;
                }
                None => {
                    self.msg(format!("**ERROR: '{}' is not a valid range", range));
                    self.edit.form = Some(EditForm::Smooth { range, spline, parts });
                }
            },
            EditForm::Expand { by_distance, amount } => {
                self.edit.expand_by_distance = by_distance;
                self.edit.expand_amount = amount;
                self.msg(EditFn::Expand.prompt());
            }
            EditForm::Confirm { what } => self.edit_close_layers(what),
        }
    }
}
