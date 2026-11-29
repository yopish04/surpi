//! Drawing the window: menus, toolbar, navigator, preview, properties, layers,
//! message window and status bar. Graphics are in graphics.rs, dialogs in dialogs.rs.

use crate::app::*;
use crate::model::*;
use crate::view::*;
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Shape, Stroke, Vec2};

impl App {
    pub fn draw(&mut self, ctx: &egui::Context) {
        let title = format!("Strata Studio - {}", self.folder.display());
        if ctx.input(|i| i.viewport().title.clone()) != Some(title.clone()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        egui::TopBottomPanel::top("menu").show(ctx, |ui| self.menus(ui, ctx));
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| self.toolbars(ui, ctx));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.status_bar(ui));
        egui::TopBottomPanel::bottom("messages")
            .resizable(true)
            .default_height(118.0)
            .min_height(60.0)
            .show(ctx, |ui| self.message_window(ui));
        egui::SidePanel::left("left").resizable(true).default_width(260.0).min_width(180.0).show(ctx, |ui| {
            let total = ui.available_height();
            self.navigator(ui, total * 0.36);
            self.preview_pane(ui, total * 0.13);
            ui.add_space(2.0);
            self.properties(ui, total * 0.25);
            self.layers_pane(ui);
        });
        egui::SidePanel::right("planes").exact_width(22.0).resizable(false).show(ctx, |ui| {
            let r = ui.max_rect();
            let p = ui.painter();
            let galley = p.layout_no_wrap("Planes".to_string(), egui::FontId::proportional(12.0), Color32::from_gray(60));
            let pos = Pos2::new(r.center().x + 7.0, r.top() + 10.0);
            p.add(Shape::Text(egui::epaint::TextShape::new(pos, galley, Color32::from_gray(60)).with_angle(std::f32::consts::FRAC_PI_2)));
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::from_gray(200)).inner_margin(2.0))
            .show(ctx, |ui| self.graphics(ui));
        self.dialogs(ctx);
        if self.armed.is_some() {
            // the original's "busy cursor" default is the hourglass
            ctx.set_cursor_icon(egui::CursorIcon::Wait);
            ctx.request_repaint();
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New layer").clicked() {
                    self.new_layer();
                    ui.close_menu();
                }
                if ui.button("Open selected file").on_hover_text("Opens the file selected in the Navigator").clicked() {
                    match self.nav_sel.clone() {
                        Some(p) if p.is_file() => self.open_file(&p),
                        _ => self.msg("Select a .str or .dtm file in the Navigator first (double-click opens it)."),
                    }
                    ui.close_menu();
                }
                if ui.button("Save layer        Ctrl+S").clicked() {
                    self.save_active(false);
                    ui.close_menu();
                }
                if ui.button("Save layer as...").clicked() {
                    self.save_active(true);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Load sample pit").clicked() {
                    self.layers.push(sample_pit());
                    self.active = self.layers.len() - 1;
                    self.need_fit = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Undo        Ctrl+Z").clicked() {
                    self.undo();
                    ui.close_menu();
                }
                if ui.button("Redo").clicked() {
                    self.redo();
                    ui.close_menu();
                }
                ui.separator();
                // the original's Edit menu: Layer, String, Segment, Point (help proxyEdit.htm)
                use crate::edit::EditFn::*;
                for (title, items) in [
                    ("Layer", &[LayerClose, LayerCloseAll, LayerMaths][..]),
                    ("String", &[StrRenumber, StrRenumberRange, StrDelete, StrDeleteRange, StrCopy, StrMove, StrReverse, StrRotate, Smooth, StrMaths][..]),
                    ("Segment", &[SegJoin, SegClose, SegRenumber, SegReverse, SegBreak, SegDelete, SegCopy, SegMove, SegRotate, Expand, SegMaths][..]),
                    ("Point", &[PointDelete, PointInsert, PointMove, PointEdit, PointNew, PointMaths][..]),
                    ("Copy constrained by rotation", &[SegCopyRotate, StrCopyRotate][..]),
                ] {
                    ui.menu_button(title, |ui| {
                        for &f in items {
                            let label = f.menu().rsplit(" > ").next().unwrap_or("").to_string();
                            let label = if title.starts_with("Copy") { if f == SegCopyRotate { "Segment".to_string() } else { "String".to_string() } } else { label };
                            if ui.button(label).on_hover_text(f.name()).clicked() {
                                self.edit_start(f);
                                ui.close_menu();
                            }
                        }
                    });
                }
                ui.separator();
                if ui.button("Move layer (translate)...").clicked() {
                    self.dlg_move = Some(MoveDlg { layer: self.active, dx: 0.0, dy: 0.0, dz: 0.0 });
                    ui.close_menu();
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Zoom all        Home").clicked() {
                    self.need_fit = true;
                    ui.close_menu();
                }
                if ui.button("Plan view").clicked() {
                    self.set_plan();
                    ui.close_menu();
                }
                if ui.button("3D view").clicked() {
                    self.set_3d();
                    ui.close_menu();
                }
                ui.separator();
                ui.checkbox(&mut self.black_bg, "Black background");
                ui.menu_button("Graphics cursor", |ui| {
                    for s in [CursorStyle::Crosshair, CursorStyle::FullCrosshair, CursorStyle::Arrow] {
                        if ui.radio_value(&mut self.cursor_style, s, s.label()).clicked() {
                            ui.close_menu();
                        }
                    }
                });
                ui.separator();
                ui.label(RichText::new("Mouse: left drag orbit, right drag pan,\nmiddle drag zoom, wheel zoom at the pointer").weak().small());
            });
            ui.menu_button("Create", |ui| {
                ui.menu_button("Digitise", |ui| {
                    if ui.button("Properties...").clicked() {
                        self.dig_form("Digitise properties");
                        ui.close_menu();
                    }
                    use crate::digitiser::DigMode;
                    for m in [DigMode::Point, DigMode::Midpoint, DigMode::Follow] {
                        if ui.button(m.label()).clicked() {
                            self.dig_start(m);
                            ui.close_menu();
                        }
                    }
                    if ui.button("Start next string").clicked() {
                        self.dig_next_string();
                        ui.close_menu();
                    }
                    if ui.button("Start new string...").clicked() {
                        self.dig_form("Start new string");
                        ui.close_menu();
                    }
                    if ui.button(DigMode::Reactivate.label()).clicked() {
                        self.dig_start(DigMode::Reactivate);
                        ui.close_menu();
                    }
                    if ui.button("Start new segment        Enter").clicked() {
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
                });
                if ui.button("New segment").clicked() {
                    self.dig_new_segment();
                    ui.close_menu();
                }
                if ui.button("New layer").clicked() {
                    self.new_layer();
                    ui.close_menu();
                }
            });
            ui.menu_button("Display", |ui| {
                ui.label(RichText::new("Drawing styles").weak());
                if ui.radio(self.styles_override.is_none(), "Each file's own styles file").clicked() {
                    self.styles_override = None;
                    ui.close_menu();
                }
                let sel_ssi = self.nav_sel.clone().filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ssi")).unwrap_or(false));
                let label = match &sel_ssi {
                    Some(p) => format!("Use {} for all layers", p.file_name().and_then(|n| n.to_str()).unwrap_or("")),
                    None => "Use a styles file for all layers (select a .ssi in the Navigator)".to_string(),
                };
                if ui.add_enabled(sel_ssi.is_some(), egui::Button::new(label)).clicked() {
                    if let Some(p) = sel_ssi {
                        match crate::styles::StyleSet::load(&p) {
                            Some(s) => {
                                self.msg(format!("Styles file {} used for all layers", p.display()));
                                self.styles_override = Some(std::rc::Rc::new(s));
                            }
                            None => self.msg(format!("**ERROR: cannot read {}", p.display())),
                        }
                    }
                    ui.close_menu();
                }
                if let Some(o) = &self.styles_override {
                    ui.label(RichText::new(format!("Now: {}", o.name)).small());
                }
                if ui.button("Legend (styles of the active layer)").clicked() {
                    self.legend = true;
                    ui.close_menu();
                }
                ui.separator();
                ui.checkbox(&mut self.show_markers, "Point markers");
                ui.checkbox(&mut self.show_numbers, "String numbers");
                ui.checkbox(&mut self.show_desc, "Point descriptions (D1)");
                ui.separator();
                let a = self.active;
                if let Some(l) = self.layers.get_mut(a) {
                    ui.label(RichText::new("Active layer DTM").weak());
                    ui.checkbox(&mut l.show_faces, "Faces visible");
                    ui.checkbox(&mut l.show_edges, "Edges visible");
                    ui.checkbox(&mut l.colour_by_z, "Colour by elevation");
                }
            });
            ui.menu_button("Inquire", |ui| {
                if ui.button("Point and segment properties").clicked() {
                    self.tool = Tool::Select;
                    ui.close_menu();
                }
                if ui.button("Distance and bearing").clicked() {
                    self.tool = Tool::Measure;
                    self.measure.clear();
                    ui.close_menu();
                }
                if ui.button("String file report").clicked() {
                    self.string_report();
                    ui.close_menu();
                }
            });
            ui.menu_button("Surfaces", |ui| {
                if ui.button("Create DTM from layer...").clicked() {
                    self.open_dtm_dialog();
                    ui.close_menu();
                }
                if ui.button("Contour DTM...").clicked() {
                    self.open_contour_dialog();
                    ui.close_menu();
                }
                if ui.button("Volume to elevation...").clicked() {
                    self.open_volume_dialog();
                    ui.close_menu();
                }
                if ui.button("DTM cut and fill volumes...").clicked() {
                    self.open_cutfill_dialog();
                    ui.close_menu();
                }
                if ui.button("Remove DTM from active layer").clicked() {
                    let a = self.active;
                    if self.layers[a].dtm.is_some() {
                        self.layers[a].push_undo();
                        self.layers[a].dtm = None;
                    }
                    ui.close_menu();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About and functions").clicked() {
                    self.about = true;
                    ui.close_menu();
                }
            });
        });
    }

    fn pane_header(ui: &mut egui::Ui, title: &str, width: f32) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, Color32::from_rgb(222, 226, 232));
        ui.painter().text(
            r.left_center() + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(12.5),
            Color32::from_rgb(30, 30, 30),
        );
    }

    fn preview_pane(&mut self, ui: &mut egui::Ui, h: f32) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, Color32::WHITE);
        p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::from_gray(170)), egui::StrokeKind::Inside);
        let Some((_, layer)) = &self.preview else {
            p.text(r.center(), egui::Align2::CENTER_CENTER, "Preview", egui::FontId::proportional(12.0), Color32::from_gray(160));
            return;
        };
        let e = layer.extents();
        if !e.valid {
            return;
        }
        let mut cam = Camera::default();
        cam.fit(&e, r.shrink(8.0));
        let c = r.center();
        if let Some(d) = &layer.dtm {
            for t in d.tris.iter().take(20000) {
                let pts: Vec<Pos2> = t.iter().map(|&i| cam.project(&d.verts[i as usize], c).0).collect();
                p.add(Shape::closed_line(pts, Stroke::new(0.5_f32, Color32::from_gray(90))));
            }
        }
        for s in &layer.segments {
            let pts: Vec<Pos2> = s.pts.iter().map(|q| cam.project(&q.p, c).0).collect();
            if pts.len() >= 2 {
                p.add(Shape::line(pts, Stroke::new(1.0_f32, Color32::BLACK)));
            }
        }
    }

    fn properties(&mut self, ui: &mut egui::Ui, h: f32) {
        let w = ui.available_width();
        ui.allocate_ui(Vec2::new(w, h), |ui| {
            ui.set_min_height(h);
            ui.set_max_height(h);
            Self::pane_header(ui, "Properties", w);
            egui::ScrollArea::vertical().id_salt("propscroll").auto_shrink([false, false]).show(ui, |ui| {
                if let Some(s) = self.sel {
                    let ok = self
                        .layers
                        .get(s.layer)
                        .and_then(|l| l.segments.get(s.seg))
                        .map(|g| s.pt < g.pts.len())
                        .unwrap_or(false);
                    if ok {
                        self.point_properties(ui, s);
                        return;
                    }
                }
                if let Some(p) = self.nav_sel.clone() {
                    if p.is_file() {
                        let md = std::fs::metadata(&p).ok();
                        egui::Grid::new("fileprops").num_columns(2).striped(true).show(ui, |ui| {
                            ui.label(RichText::new("Details").strong());
                            ui.end_row();
                            ui.label("Path");
                            ui.label(RichText::new(p.parent().map(|x| x.display().to_string()).unwrap_or_default()).weak());
                            ui.end_row();
                            ui.label("Filename");
                            ui.label(p.file_name().and_then(|x| x.to_str()).unwrap_or(""));
                            ui.end_row();
                            ui.label("Extension");
                            ui.label(p.extension().and_then(|x| x.to_str()).unwrap_or(""));
                            ui.end_row();
                            ui.label("Size");
                            ui.label(md.as_ref().map(|m| format!("{}", m.len())).unwrap_or_default());
                            ui.end_row();
                        });
                        return;
                    }
                }
                if let Some(l) = self.layers.get(self.active) {
                    let e = l.extents();
                    egui::Grid::new("layerprops").num_columns(2).striped(true).show(ui, |ui| {
                        ui.label(RichText::new("Active layer").strong());
                        ui.label(&l.name);
                        ui.end_row();
                        ui.label("Strings");
                        ui.label(l.string_numbers().len().to_string());
                        ui.end_row();
                        ui.label("Segments");
                        ui.label(l.segments.len().to_string());
                        ui.end_row();
                        ui.label("Points");
                        ui.label(l.point_count().to_string());
                        ui.end_row();
                        ui.label("Triangles");
                        ui.label(l.dtm.as_ref().map(|d| d.tris.len()).unwrap_or(0).to_string());
                        ui.end_row();
                        if e.valid {
                            ui.label("Y range");
                            ui.label(format!("{:.3} - {:.3}", e.min.y, e.max.y));
                            ui.end_row();
                            ui.label("X range");
                            ui.label(format!("{:.3} - {:.3}", e.min.x, e.max.x));
                            ui.end_row();
                            ui.label("Z range");
                            ui.label(format!("{:.3} - {:.3}", e.min.z, e.max.z));
                            ui.end_row();
                        }
                    });
                }
            });
        });
    }

    fn point_properties(&mut self, ui: &mut egui::Ui, s: Sel) {
        let mut changed: Option<(f64, f64, f64, String)> = None;
        let mut renum: Option<u32> = None;
        {
            let l = &self.layers[s.layer];
            let seg = &l.segments[s.seg];
            let p = &seg.pts[s.pt];
            let (mut y, mut x, mut z, mut d) = (p.p.y, p.p.x, p.p.z, p.desc.clone());
            let mut sn = seg.string;
            egui::Grid::new("ptprops").num_columns(2).striped(true).show(ui, |ui| {
                ui.label(RichText::new("Point").strong());
                ui.label(format!("{} of {}", s.pt + 1, seg.pts.len()));
                ui.end_row();
                ui.label("Layer");
                ui.label(RichText::new(&l.name).weak());
                ui.end_row();
                ui.label("String");
                if ui.add(egui::DragValue::new(&mut sn).range(1..=32000)).changed() {
                    renum = Some(sn);
                }
                ui.end_row();
                let mut c = false;
                ui.label("Y");
                c |= ui.add(egui::DragValue::new(&mut y).speed(0.1).fixed_decimals(3)).changed();
                ui.end_row();
                ui.label("X");
                c |= ui.add(egui::DragValue::new(&mut x).speed(0.1).fixed_decimals(3)).changed();
                ui.end_row();
                ui.label("Z");
                c |= ui.add(egui::DragValue::new(&mut z).speed(0.1).fixed_decimals(3)).changed();
                ui.end_row();
                ui.label("Descriptions");
                c |= ui.add(egui::TextEdit::singleline(&mut d).desired_width(140.0)).changed();
                ui.end_row();
                if c {
                    changed = Some((x, y, z, d.clone()));
                }
                ui.label(RichText::new("Segment").strong());
                ui.label(seg.direction());
                ui.end_row();
                ui.label("2D length");
                ui.label(RichText::new(format!("{:.3}", seg.len2d())).weak());
                ui.end_row();
                ui.label("3D length");
                ui.label(RichText::new(format!("{:.3}", seg.len3d())).weak());
                ui.end_row();
                ui.label("Area");
                ui.label(RichText::new(format!("{:.3}", seg.signed_area())).weak());
                ui.end_row();
            });
        }
        if let Some((x, y, z, d)) = changed {
            let l = &mut self.layers[s.layer];
            if !l.modified || l.undo.is_empty() {
                l.push_undo();
            }
            l.modified = true;
            let closed = l.segments[s.seg].is_closed();
            let n = l.segments[s.seg].pts.len();
            {
                let pt = &mut l.segments[s.seg].pts[s.pt];
                pt.p = P3::new(x, y, z);
                pt.desc = d;
            }
            // keep closed segments closed when their shared first/last point moves
            if closed && (s.pt == 0 || s.pt == n - 1) {
                let other = if s.pt == 0 { n - 1 } else { 0 };
                l.segments[s.seg].pts[other].p = P3::new(x, y, z);
            }
        }
        if let Some(n) = renum {
            let l = &mut self.layers[s.layer];
            l.push_undo();
            l.segments[s.seg].string = n;
        }
    }

    fn layers_pane(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 44.0).max(40.0);
            Self::pane_header(ui, "Layers", w);
            if ui.small_button("New").clicked() {
                self.new_layer();
            }
        });
        let mut make_active = None;
        let mut delete = None;
        let mut save = None;
        let mut dtm = None;
        let mut rename_state = None;
        let mut start_rename = None;
        let active_now = self.active;
        let renaming = self.renaming.clone();
        egui::ScrollArea::vertical().id_salt("layerscroll").auto_shrink([false, false]).show(ui, |ui| {
            for (i, l) in self.layers.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let active = i == active_now;
                    if ui.selectable_label(active, if active { "✔" } else { "   " }).on_hover_text("Active layer").clicked() {
                        make_active = Some(i);
                    }
                    ui.checkbox(&mut l.visible, "").on_hover_text("Visible");
                    ui.checkbox(&mut l.selectable, "").on_hover_text("Selectable");
                    ui.label(if l.modified { RichText::new("*").color(Color32::RED) } else { RichText::new("  ") })
                        .on_hover_text("Modified");
                    if let Some((ri, txt)) = &renaming {
                        if *ri == i {
                            let mut t = txt.clone();
                            let r = ui.text_edit_singleline(&mut t);
                            let done = r.lost_focus() || ui.input(|x| x.key_pressed(egui::Key::Enter));
                            if !done {
                                r.request_focus();
                            }
                            rename_state = Some((i, t, done));
                            return;
                        }
                    }
                    let mut t = RichText::new(&l.name);
                    if active {
                        t = t.strong().italics();
                    }
                    let r = ui.add(egui::Label::new(t).truncate().sense(Sense::click()));
                    if r.clicked() || r.double_clicked() {
                        make_active = Some(i);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Make active").clicked() {
                            make_active = Some(i);
                            ui.close_menu();
                        }
                        if ui.button("Rename").clicked() {
                            start_rename = Some((i, l.name.clone()));
                            ui.close_menu();
                        }
                        ui.checkbox(&mut l.show_faces, "Faces visible");
                        ui.checkbox(&mut l.show_edges, "Edges visible");
                        ui.checkbox(&mut l.colour_by_z, "Colour by elevation");
                        if ui.button("Create DTM...").clicked() {
                            dtm = Some(i);
                            ui.close_menu();
                        }
                        if ui.button("Save layer").clicked() {
                            save = Some(i);
                            ui.close_menu();
                        }
                        if ui.button("Delete layer").clicked() {
                            delete = Some(i);
                            ui.close_menu();
                        }
                    });
                });
            }
        });
        if let Some(r) = start_rename {
            self.renaming = Some(r);
        }
        if let Some((i, n, done)) = rename_state {
            if done {
                if i < self.layers.len() && !n.trim().is_empty() {
                    self.layers[i].name = n.trim().to_string();
                }
                self.renaming = None;
            } else {
                self.renaming = Some((i, n));
            }
        }
        if let Some(i) = make_active {
            if self.active != i {
                self.end_digitise();
            }
            self.active = i;
            self.nav_sel = None;
        }
        if let Some(i) = dtm {
            self.active = i;
            self.open_dtm_dialog();
        }
        if let Some(i) = save {
            self.active = i;
            self.save_active(false);
        }
        if let Some(i) = delete {
            self.delete_layer(i);
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let c = self.cursor.unwrap_or_default();
            for (l, col, v) in [
                ("Y", Color32::from_rgb(0, 150, 0), c.y),
                ("X", Color32::from_rgb(210, 0, 0), c.x),
                ("Z", Color32::from_rgb(0, 0, 200), c.z),
            ] {
                ui.label(RichText::new(l).color(col).strong());
                ui.add_sized([84.0, 16.0], egui::Label::new(RichText::new(format!("{:.3}", v)).monospace()));
            }
            ui.separator();
            ui.label("Str =");
            ui.add(egui::DragValue::new(&mut self.digit_string).range(1..=32000));
            ui.label("Dig Z =");
            ui.add(egui::DragValue::new(&mut self.digit_z).speed(1.0).fixed_decimals(3));
            ui.separator();
            if ui.selectable_label(self.view3d, "3D").clicked() {
                self.set_3d();
            }
            if ui.selectable_label(!self.view3d, "Plan").clicked() {
                self.set_plan();
            }
            ui.separator();
            ui.label(self.tool.label());
            ui.separator();
            ui.label(format!("Layer: {}", self.layers.get(self.active).map(|l| l.name.as_str()).unwrap_or("")));
            ui.separator();
            ui.label(format!("1 px = {:.3} m", 1.0 / self.cam.scale.max(1e-9)));
        });
    }

    fn message_window(&mut self, ui: &mut egui::Ui) {
        let h = (ui.available_height() - 30.0).max(30.0);
        egui::Frame::default().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, Color32::from_gray(180))).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("msgs")
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .max_height(h)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for m in &self.messages {
                        let col = if m.starts_with("**ERROR") { Color32::from_rgb(190, 0, 0) } else { Color32::from_gray(20) };
                        ui.label(RichText::new(m).monospace().size(11.5).color(col));
                    }
                });
        });
        let r = ui.add(
            egui::TextEdit::singleline(&mut self.chooser)
                .desired_width(f32::INFINITY)
                .hint_text("Function chooser: type a function name (CREATE DTM, VOLUME, ZOOM ALL, HELP...) and press Enter"),
        );
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let c = std::mem::take(&mut self.chooser);
            self.command(&c);
            r.request_focus();
        }
    }
}
