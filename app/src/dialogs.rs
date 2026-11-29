//! Dialog windows: create DTM, contours, volume, cut and fill, save, renumber,
//! move layer, report and about.

use crate::app::*;
use crate::model::*;
use crate::surface;
use eframe::egui::{self, RichText};

impl App {
    fn layer_combo(ui: &mut egui::Ui, id: &str, layers: &[Layer], sel: &mut usize, need_dtm: bool) {
        let name = layers.get(*sel).map(|l| l.name.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt(id).selected_text(name).width(220.0).show_ui(ui, |ui| {
            for (i, l) in layers.iter().enumerate() {
                if need_dtm && l.dtm.is_none() {
                    continue;
                }
                ui.selectable_value(sel, i, &l.name);
            }
        });
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) {
        self.dlg_create_dtm(ctx);
        self.dlg_contours(ctx);
        self.dlg_volume(ctx);
        self.dlg_cutfill(ctx);
        self.dlg_save_as(ctx);
        self.dlg_renumber(ctx);
        self.dlg_move_layer(ctx);
        self.dlg_report(ctx);
        self.dlg_about(ctx);
        self.dig_form_window(ctx);
        self.edit_forms(ctx);
        self.legend_window(ctx);
    }

    fn dlg_create_dtm(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_dtm.take() else { return };
        let mut open = true;
        let apply = self.take_armed("dtm");
        egui::Window::new("Create DTM from layer").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("dtmdlg").num_columns(2).show(ui, |ui| {
                ui.label("Layer");
                Self::layer_combo(ui, "dtmlayer", &self.layers, &mut d.layer, false);
                ui.end_row();
                ui.label("Use strings as breaklines");
                ui.checkbox(&mut d.breaklines, "");
                ui.end_row();
                ui.label("Boundary string (0 = none)");
                ui.add(egui::DragValue::new(&mut d.boundary).range(0..=32000));
                ui.end_row();
            });
            ui.label(RichText::new("Clockwise boundary segments keep the triangles inside; anticlockwise ones cut holes.").weak().small());
            if ui.button("Apply").clicked() { self.armed = Some("dtm"); self.armed_wait = 1; }
        });
        if apply {
            let li = d.layer.min(self.layers.len() - 1);
            let b = if d.boundary > 0 { Some(d.boundary) } else { None };
            match surface::create_dtm(&self.layers[li].segments, d.breaklines, b) {
                Ok(r) => {
                    let l = &mut self.layers[li];
                    l.push_undo();
                    let n = r.dtm.tris.len();
                    l.dtm = Some(r.dtm);
                    l.show_faces = true;
                    let m = format!(
                        "DTM created for {}: {} triangles from {} points; {} breakline edges used, {} skipped (crossing){}",
                        l.name,
                        n,
                        r.points,
                        r.breaklines_used,
                        r.breaklines_skipped,
                        if r.removed_outside > 0 { format!("; {} triangles outside the boundary removed", r.removed_outside) } else { String::new() }
                    );
                    self.msg(m);
                    open = false;
                }
                Err(e) => self.msg(format!("**ERROR: {}", e)),
            }
        }
        if open {
            self.dlg_dtm = Some(d);
        }
    }

    fn dlg_contours(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_contour.take() else { return };
        let mut open = true;
        let apply = self.take_armed("contour");
        egui::Window::new("Contour DTM").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("condlg").num_columns(2).show(ui, |ui| {
                ui.label("DTM layer");
                Self::layer_combo(ui, "conlayer", &self.layers, &mut d.layer, true);
                ui.end_row();
                ui.label("Contour interval");
                ui.add(egui::DragValue::new(&mut d.interval).speed(0.5).range(0.01..=10000.0));
                ui.end_row();
                ui.label("Lowest elevation");
                ui.add(egui::DragValue::new(&mut d.zmin).speed(1.0));
                ui.end_row();
                ui.label("Highest elevation");
                ui.add(egui::DragValue::new(&mut d.zmax).speed(1.0));
                ui.end_row();
            });
            if ui.button("Apply").clicked() { self.armed = Some("contour"); self.armed_wait = 1; }
        });
        if apply {
            if let Some(dtm) = self.layers.get(d.layer).and_then(|l| l.dtm.clone()) {
                let lines = surface::contours(&dtm, d.interval, d.zmin, d.zmax);
                let base = self.layers[d.layer].name.trim_end_matches(".dtm").trim_end_matches(".str").to_string();
                let mut layer = Layer::new(&format!("contours_{}", base));
                let mut levels: Vec<i64> = Vec::new();
                for (z, pts) in &lines {
                    let k = (z / d.interval).round() as i64;
                    if !levels.contains(&k) {
                        levels.push(k);
                    }
                    let sn = levels.iter().position(|&x| x == k).unwrap() as u32 + 1;
                    layer.segments.push(Segment {
                        string: sn,
                        pts: pts.iter().map(|p| Point { p: *p, desc: format!("{:.3}", z) }).collect(),
                    });
                }
                layer.modified = true;
                let m = format!("{} contour segments at {} levels written to new layer {}", lines.len(), levels.len(), layer.name);
                self.layers.push(layer);
                self.active = self.layers.len() - 1;
                self.msg(m);
                open = false;
            }
        }
        if open {
            self.dlg_contour = Some(d);
        }
    }

    fn dlg_volume(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_vol.take() else { return };
        let mut open = true;
        let apply = self.take_armed("volume");
        egui::Window::new("Volume to elevation").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("voldlg").num_columns(2).show(ui, |ui| {
                ui.label("DTM layer");
                Self::layer_combo(ui, "vollayer", &self.layers, &mut d.layer, true);
                ui.end_row();
                ui.label("Reference elevation (Z)");
                ui.add(egui::DragValue::new(&mut d.z).speed(1.0).fixed_decimals(3));
                ui.end_row();
            });
            if ui.button("Calculate").clicked() { self.armed = Some("volume"); self.armed_wait = 1; }
            if !d.result.is_empty() {
                ui.separator();
                ui.label(RichText::new(&d.result).monospace());
            }
        });
        if apply {
            if let Some(dtm) = self.layers.get(d.layer).and_then(|l| l.dtm.as_ref()) {
                let (a, b, area) = surface::volume_to_plane(dtm, d.z);
                d.result = format!(
                    "Volume above Z {:.3} = {:.3}\nVolume below Z {:.3} = {:.3}\nPlan area = {:.3}\nSurface area = {:.3}",
                    d.z,
                    a,
                    d.z,
                    b,
                    area,
                    dtm.surface_area()
                );
                let m = format!(
                    "Volume of {} relative to Z {:.3}: above {:.3}, below {:.3}, plan area {:.3}",
                    self.layers[d.layer].name, d.z, a, b, area
                );
                self.msg(m);
            }
        }
        if open {
            self.dlg_vol = Some(d);
        }
    }

    fn dlg_cutfill(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_cf.take() else { return };
        let mut open = true;
        let apply = self.take_armed("cutfill");
        let mut save = false;
        egui::Window::new("DTM cut and fill volumes").open(&mut open).collapsible(false).resizable(true).default_width(760.0).show(ctx, |ui| {
            egui::Grid::new("cfdlg").num_columns(2).show(ui, |ui| {
                ui.label("First DTM (earlier surface)");
                Self::layer_combo(ui, "cfa", &self.layers, &mut d.a, true);
                ui.end_row();
                ui.label("Second DTM (later surface)");
                Self::layer_combo(ui, "cfb", &self.layers, &mut d.b, true);
                ui.end_row();
                ui.label("Boundary layer");
                let name = d.bdy.and_then(|i| self.layers.get(i)).map(|l| l.name.clone()).unwrap_or_else(|| "(none - where both surfaces exist)".into());
                egui::ComboBox::from_id_salt("cfbdy").selected_text(name).width(260.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.bdy, None, "(none - where both surfaces exist)");
                    for (i, l) in self.layers.iter().enumerate() {
                        if l.segments.iter().any(|s| s.is_closed()) {
                            ui.selectable_value(&mut d.bdy, Some(i), &l.name);
                        }
                    }
                });
                ui.end_row();
                if d.bdy.is_some() {
                    ui.label("Boundary string");
                    ui.add(egui::DragValue::new(&mut d.bdy_string).range(1..=32000));
                    ui.end_row();
                }
                ui.label("Density");
                ui.add(egui::DragValue::new(&mut d.density).speed(0.01).range(0.0..=100.0).fixed_decimals(3));
                ui.end_row();
            });
            ui.label(RichText::new("Cut: the second surface is below the first. Fill: it is above. Common area: both at the same height.").weak().small());
            ui.horizontal(|ui| {
                if ui.button("Calculate").clicked() {
                    self.armed = Some("cutfill");
                    self.armed_wait = 1;
                }
                if !d.results.is_empty() && ui.button("Save boundaries and volumes (.str)").clicked() {
                    save = true;
                }
            });
            if !d.results.is_empty() {
                ui.separator();
                ui.label(RichText::new(format!("Volumes ({} segments, {:.2} s)", d.results.len(), d.seconds)).strong());
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    egui::Grid::new("cfres").striped(true).num_columns(8).show(ui, |ui| {
                        for h in ["Segment", "Cut Vol", "Cut Area", "Fill Vol", "Fill Area", "Nett Vol", "Nett Tonnage", "Common Area"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        let mut tot = crate::volume::SegVolume::default();
                        let num = |ui: &mut egui::Ui, v: f64| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(format!("{:.3}", v)).monospace()));
                        };
                        for (i, r) in d.results.iter().enumerate() {
                            ui.label((i + 1).to_string());
                            for v in [r.cut_vol, r.cut_area, r.fill_vol, r.fill_area, r.nett(), r.nett() * d.density, r.common_area] {
                                num(ui, v);
                            }
                            ui.end_row();
                            tot.cut_vol += r.cut_vol;
                            tot.cut_area += r.cut_area;
                            tot.fill_vol += r.fill_vol;
                            tot.fill_area += r.fill_area;
                            tot.common_area += r.common_area;
                        }
                        ui.label(RichText::new("Total").strong());
                        for v in [tot.cut_vol, tot.cut_area, tot.fill_vol, tot.fill_area, tot.nett(), tot.nett() * d.density, tot.common_area] {
                            num(ui, v);
                        }
                        ui.end_row();
                    });
                });
            }
        });
        if apply {
            let a = self.layers.get(d.a).and_then(|l| l.dtm.as_ref());
            let b = self.layers.get(d.b).and_then(|l| l.dtm.as_ref());
            if let (Some(a), Some(b)) = (a, b) {
                // the boundary segments (closed segments of the boundary string), or a box round both surfaces
                let owned: Vec<Segment>;
                let segs: Vec<&Segment> = match d.bdy.and_then(|i| self.layers.get(i)) {
                    Some(l) => l.segments.iter().filter(|s| s.string == d.bdy_string && s.is_closed()).collect(),
                    None => {
                        let (ea, eb) = (a.extents(), b.extents());
                        let (x0, y0) = (ea.min.x.max(eb.min.x), ea.min.y.max(eb.min.y));
                        let (x1, y1) = (ea.max.x.min(eb.max.x), ea.max.y.min(eb.max.y));
                        owned = vec![Segment {
                            string: 1,
                            pts: [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)].iter().map(|&(x, y)| Point::new(x, y, 0.0)).collect(),
                        }];
                        owned.iter().collect()
                    }
                };
                if segs.is_empty() {
                    self.msg(format!("**ERROR: the boundary layer has no closed segments in string {}", d.bdy_string));
                } else {
                    let t = std::time::Instant::now();
                    d.results = crate::volume::cut_fill_boundary(a, b, &segs);
                    d.seconds = t.elapsed().as_secs_f64();
                    let (c, f): (f64, f64) = d.results.iter().fold((0.0, 0.0), |acc, r| (acc.0 + r.cut_vol, acc.1 + r.fill_vol));
                    self.msg(format!(
                        "DTM cut and fill: {} segments, total CUT volume {:.3}, total FILL volume {:.3}, nett {:.3} ({:.2} s)",
                        d.results.len(),
                        c,
                        f,
                        f - c,
                        d.seconds
                    ));
                }
            }
        }
        if save {
            self.save_cutfill_str(&d);
        }
        if open {
            self.dlg_cf = Some(d);
        }
    }

    /// The boundary segments with their volumes in the first point's descriptions, as the
    /// original writes them: D1 cut vol, D2 cut area, D3 fill vol, D4 fill area,
    /// D5 common area, D6 nett vol.
    fn save_cutfill_str(&mut self, d: &crate::app::CutFillDlg) {
        let Some(bl) = d.bdy.and_then(|i| self.layers.get(i)) else {
            self.msg("Choose a boundary layer to save the boundaries and volumes");
            return;
        };
        let segs: Vec<&Segment> = bl.segments.iter().filter(|s| s.string == d.bdy_string && s.is_closed()).collect();
        let base = self.layers.get(d.b).map(|l| l.name.trim_end_matches(".dtm").trim_end_matches(".str").to_string()).unwrap_or_else(|| "cutfill".into());
        let name = format!("{}_vol_.str", base);
        let path = self.folder.join(&name);
        let mut out = format!("{}, {}, Cut/Fill boundaries and volumes,\n0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0\n", name, crate::files::today());
        for (s, r) in segs.iter().zip(d.results.iter()) {
            for (k, p) in s.pts.iter().enumerate() {
                if k == 0 {
                    out.push_str(&format!(
                        "{}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3},\n",
                        s.string, p.p.y, p.p.x, p.p.z, r.cut_vol, r.cut_area, r.fill_vol, r.fill_area, r.common_area, r.nett()
                    ));
                } else {
                    out.push_str(&format!("{}, {:.3}, {:.3}, {:.3},\n", s.string, p.p.y, p.p.x, p.p.z));
                }
            }
            out.push_str("0, 0.000, 0.000, 0.000,\n");
        }
        out.push_str("0, 0.000, 0.000, 0.000, END\n");
        match std::fs::write(&path, out) {
            Ok(()) => {
                self.msg(format!("Saved {}", path.display()));
                self.refresh_nav();
            }
            Err(e) => self.msg(format!("**ERROR: cannot write {}: {}", path.display(), e)),
        }
    }
    fn dlg_save_as(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_save.take() else { return };
        let mut open = true;
        let mut apply = false;
        egui::Window::new("Save layer").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(format!("Folder: {}", self.folder.display()));
            ui.horizontal(|ui| {
                ui.label("File name");
                let r = ui.text_edit_singleline(&mut d.name);
                ui.label(".str");
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
            });
            if self.layers.get(d.layer).map(|l| l.dtm.is_some()).unwrap_or(false) {
                ui.label(RichText::new("This layer has a DTM: a .dtm file with the same name is saved too.").weak().small());
            }
            if ui.button("Save").clicked() {
                apply = true;
            }
        });
        if apply && !d.name.trim().is_empty() {
            let name = d.name.trim().trim_end_matches(".str").trim_end_matches(".dtm").to_string();
            let p = self.folder.join(format!("{}.str", name));
            self.do_save(d.layer, p);
            open = false;
        }
        if open {
            self.dlg_save = Some(d);
        }
    }

    fn dlg_renumber(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_renum.take() else { return };
        let mut open = true;
        let mut apply = false;
        egui::Window::new("Renumber").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("New string number");
                ui.add(egui::DragValue::new(&mut d.to).range(1..=32000));
            });
            ui.checkbox(&mut d.whole_string, "Renumber every segment of this string");
            apply = ui.button("Apply").clicked();
        });
        if apply {
            if let Some(l) = self.layers.get_mut(d.sel.layer) {
                if d.sel.seg < l.segments.len() {
                    l.push_undo();
                    let old = l.segments[d.sel.seg].string;
                    if d.whole_string {
                        for s in l.segments.iter_mut().filter(|s| s.string == old) {
                            s.string = d.to;
                        }
                    } else {
                        l.segments[d.sel.seg].string = d.to;
                    }
                    self.msg(format!("String {} renumbered to {}", old, d.to));
                }
            }
            open = false;
        }
        if open {
            self.dlg_renum = Some(d);
        }
    }

    fn dlg_move_layer(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg_move.take() else { return };
        let mut open = true;
        let mut apply = false;
        egui::Window::new("Move layer").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("movedlg").num_columns(2).show(ui, |ui| {
                ui.label("Layer");
                Self::layer_combo(ui, "movelayer", &self.layers, &mut d.layer, false);
                ui.end_row();
                ui.label("Y shift");
                ui.add(egui::DragValue::new(&mut d.dy).speed(1.0));
                ui.end_row();
                ui.label("X shift");
                ui.add(egui::DragValue::new(&mut d.dx).speed(1.0));
                ui.end_row();
                ui.label("Z shift");
                ui.add(egui::DragValue::new(&mut d.dz).speed(1.0));
                ui.end_row();
            });
            apply = ui.button("Apply").clicked();
        });
        if apply {
            if let Some(l) = self.layers.get_mut(d.layer) {
                l.push_undo();
                for s in l.segments.iter_mut() {
                    for p in s.pts.iter_mut() {
                        p.p.x += d.dx;
                        p.p.y += d.dy;
                        p.p.z += d.dz;
                    }
                }
                if let Some(t) = l.dtm.as_mut() {
                    for v in t.verts.iter_mut() {
                        v.x += d.dx;
                        v.y += d.dy;
                        v.z += d.dz;
                    }
                }
                let n = l.name.clone();
                self.msg(format!("Layer {} moved by Y {:.3}, X {:.3}, Z {:.3}", n, d.dy, d.dx, d.dz));
            }
            open = false;
        }
        if open {
            self.dlg_move = Some(d);
        }
    }

    fn dlg_report(&mut self, ctx: &egui::Context) {
        let Some(r) = self.report.take() else { return };
        let mut open = true;
        egui::Window::new("Report").open(&mut open).default_size([760.0, 380.0]).show(ctx, |ui| {
            ui.label(RichText::new(&r.title).strong());
            ui.separator();
            egui::ScrollArea::both().show(ui, |ui| {
                egui::Grid::new("report").striped(true).show(ui, |ui| {
                    for h in &r.header {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for row in &r.rows {
                        for c in row {
                            ui.label(RichText::new(c).monospace());
                        }
                        ui.end_row();
                    }
                });
            });
        });
        if open {
            self.report = Some(r);
        }
    }

    fn dlg_about(&mut self, ctx: &egui::Context) {
        if !self.about {
            return;
        }
        let mut open = true;
        egui::Window::new("About Strata Studio").open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.label("A personal mine-planning workspace for string (.str) and DTM (.dtm) files.");
            ui.separator();
            ui.label("Mouse: left drag orbits (rotates), right drag pans, middle drag zooms, the wheel zooms at the pointer.");
            ui.label("Pointer: crosshair over the graphics (View > Graphics cursor), arrow elsewhere, hourglass while busy.");
            ui.label("Select: click a point or line. Digitise: each click adds a point to the digitiser string; Enter (Start new segment) begins a new segment; right-click for the digitiser menu.");
            ui.label("Measure: click two points for distance, bearing and gradient.");
            ui.label("Keys: Home zoom all, Ctrl+Z undo, Ctrl+S save, Delete removes the selected point, Esc leaves the digitiser, Enter starts a new segment.");
            ui.separator();
            ui.label("Function chooser: ZOOM ALL, PLAN, 3D, CREATE DTM, CONTOUR, VOLUME, CUT AND FILL, REPORT, NEW LAYER, SAVE, SAVE AS, UNDO, SELECT, DIGITISE, NEW SEGMENT, MEASURE, PAN, CLEAR, HELP");
        });
        self.about = open;
    }
}
