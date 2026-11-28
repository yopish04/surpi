//! Project tab screens.

use crate::app::{card, danger, field, parse, primary, section, value_row, App, Screen};
use crate::geo::{self, Ellipsoid, ProjKind};
use crate::icons::BLUE;
use crate::model::{self, Point, PointKind, Project};
use eframe::egui::{self, Color32, RichText};

impl App {
    pub fn ui_project_manager(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if primary(ui, "New").clicked() {
                self.open(Screen::ProjectCreate);
            }
            ui.label(RichText::new(format!("Current project: {}", self.project.name)).strong());
        });
        ui.add_space(8.0);
        let list = model::list_projects();
        let mut open: Option<String> = None;
        let mut delete: Option<String> = None;
        card(ui, |ui| {
            if list.is_empty() {
                ui.label("No saved projects yet. Recorded points save the current project automatically.");
            }
            egui::Grid::new("projects").striped(true).num_columns(4).spacing([24.0, 8.0]).show(ui, |ui| {
                ui.label(RichText::new("Project Name").strong());
                ui.label(RichText::new("Created").strong());
                ui.label(RichText::new("Points").strong());
                ui.label("");
                ui.end_row();
                for p in &list {
                    let cur = p.name == self.project.name;
                    let name = if cur { RichText::new(format!("{}  (open)", p.name)).color(BLUE).strong() } else { RichText::new(&p.name) };
                    ui.label(name);
                    ui.label(&p.created);
                    ui.label(p.points.to_string());
                    ui.horizontal(|ui| {
                        if !cur && ui.button("Open").clicked() {
                            open = Some(p.name.clone());
                        }
                        if !cur && ui.button("Delete").clicked() {
                            delete = Some(p.name.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some(n) = open {
            if let Some(p) = model::load_project(&n) {
                self.save();
                self.project = p;
                self.f.survey_name = self.project.next_name();
                self.f.stake_target.clear();
                self.f.line_a.clear();
                self.f.line_b.clear();
                self.save();
                self.toast(format!("Opened project {n}"));
            }
        }
        if let Some(n) = delete {
            model::delete_project(&n);
            self.toast(format!("Deleted project {n}"));
        }
    }

    pub fn ui_project_create(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            egui::Grid::new("newproj").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                field(ui, "Project Name", &mut self.f.new_name);
                field(ui, "Operator", &mut self.f.new_operator);
                field(ui, "Remark", &mut self.f.new_remark);
                ui.label("Coordinate System");
                ui.vertical(|ui| {
                    ui.radio_value(&mut self.f.new_keep_coord, true, format!("Use current project's ({})", self.project.coord.name));
                    ui.radio_value(&mut self.f.new_keep_coord, false, "UTM zone of the current position");
                });
                ui.end_row();
            });
        });
        ui.add_space(10.0);
        if primary(ui, "OK").clicked() {
            let name = self.f.new_name.trim().to_string();
            if name.is_empty() {
                self.toast("Enter a project name.");
            } else if model::list_projects().iter().any(|p| p.name == name) {
                self.toast("A project with this name already exists.");
            } else {
                let cs = if self.f.new_keep_coord { self.project.coord.clone() } else { geo::CoordSystem::for_location(self.recv.lat, self.recv.lon) };
                self.save();
                let mut p = Project::new(&name, cs);
                p.operator = self.f.new_operator.clone();
                p.remark = self.f.new_remark.clone();
                self.project = p;
                self.f.survey_name = self.project.next_name();
                self.f.stake_target.clear();
                self.f.line_a.clear();
                self.f.line_b.clear();
                self.save();
                self.back();
                self.toast(format!("Project {name} created"));
            }
        }
    }

    pub fn ui_project_info(&mut self, ui: &mut egui::Ui) {
        let p = &self.project;
        let surveyed = p.points.iter().filter(|x| x.kind == PointKind::Survey).count();
        card(ui, |ui| {
            egui::Grid::new("pinfo").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                value_row(ui, "Project Name", p.name.clone());
                value_row(ui, "Created", p.created.clone());
                value_row(ui, "Coordinate System", p.coord.name.clone());
                value_row(ui, "Ellipsoid", p.coord.target.name.clone());
                value_row(ui, "Central Meridian", geo::dms(p.coord.proj.central_meridian, 2));
                value_row(ui, "Points", format!("{} ({} surveyed)", p.points.len(), surveyed));
                value_row(ui, "Lines / Polygons", p.features.len().to_string());
                value_row(ui, "Storage", model::projects_dir().display().to_string());
            });
        });
        ui.add_space(10.0);
        card(ui, |ui| {
            egui::Grid::new("pinfo2").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                field(ui, "Operator", &mut self.project.operator);
                field(ui, "Remark", &mut self.project.remark);
            });
            if primary(ui, "Save").clicked() {
                self.save();
                self.toast("Saved");
            }
        });
    }

    pub fn ui_coord_system(&mut self, ui: &mut egui::Ui) {
        let Some(mut cs) = self.f.cs.take() else { return };
        let presets = Ellipsoid::presets();
        card(ui, |ui| {
            section(ui, "Ellipsoid");
            egui::Grid::new("ell").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut cs.name).desired_width(220.0));
                ui.end_row();
                ui.label("Target ellipsoid");
                egui::ComboBox::from_id_salt("ellc")
                    .selected_text(if self.f.cs_ell_custom { "User defined".to_string() } else { cs.target.name.clone() })
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for e in &presets {
                            if ui.selectable_label(!self.f.cs_ell_custom && cs.target == *e, &e.name).clicked() {
                                cs.target = e.clone();
                                self.f.cs_ell_custom = false;
                            }
                        }
                        if ui.selectable_label(self.f.cs_ell_custom, "User defined").clicked() {
                            self.f.cs_ell_custom = true;
                            cs.target.name = "User defined".into();
                        }
                    });
                ui.end_row();
                ui.label("Semi-major axis a (m)");
                ui.add_enabled(self.f.cs_ell_custom, egui::DragValue::new(&mut cs.target.a).speed(1.0).max_decimals(4));
                ui.end_row();
                ui.label("Flattening 1/f");
                ui.add_enabled(self.f.cs_ell_custom, egui::DragValue::new(&mut cs.target.inv_f).speed(0.001).max_decimals(9));
                ui.end_row();
            });
            section(ui, "Projection");
            egui::Grid::new("proj").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Projection");
                egui::ComboBox::from_id_salt("projk")
                    .selected_text(match cs.proj.kind { ProjKind::GaussKruger => "Gauss Kruger", ProjKind::Utm => "UTM" })
                    .show_ui(ui, |ui| {
                        if ui.selectable_value(&mut cs.proj.kind, ProjKind::GaussKruger, "Gauss Kruger").clicked() {
                            cs.proj.scale = 1.0;
                        }
                        if ui.selectable_value(&mut cs.proj.kind, ProjKind::Utm, "UTM").clicked() {
                            cs.proj.scale = 0.9996;
                        }
                    });
                ui.end_row();
                ui.label("Central Meridian (°)");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut cs.proj.central_meridian).speed(0.5).max_decimals(8));
                    if ui.button("From current position").clicked() {
                        let lon = self.recv.lon;
                        cs.proj.central_meridian = if cs.proj.kind == ProjKind::Utm {
                            (((lon + 180.0) / 6.0).floor() + 1.0) * 6.0 - 183.0
                        } else {
                            (lon / 3.0).round() * 3.0
                        };
                    }
                });
                ui.end_row();
                ui.label("False Northing (m)");
                ui.add(egui::DragValue::new(&mut cs.proj.false_northing).speed(100.0).max_decimals(4));
                ui.end_row();
                ui.label("False Easting (m)");
                ui.add(egui::DragValue::new(&mut cs.proj.false_easting).speed(100.0).max_decimals(4));
                ui.end_row();
                ui.label("Scale factor");
                ui.add(egui::DragValue::new(&mut cs.proj.scale).speed(0.0001).max_decimals(10));
                ui.end_row();
                ui.label("Origin Latitude (°)");
                ui.add(egui::DragValue::new(&mut cs.proj.origin_lat).speed(0.5).max_decimals(8));
                ui.end_row();
                ui.label("Projection Height (m)");
                ui.add(egui::DragValue::new(&mut cs.proj.proj_height).speed(1.0).max_decimals(4));
                ui.end_row();
            });
            ui.add_space(6.0);
            let (n, e, _) = cs.to_grid(self.recv.lat, self.recv.lon, self.recv.h);
            ui.label(RichText::new(format!("Current position with these settings:  N {:.3}   E {:.3}", n, e)).color(Color32::from_rgb(0x55, 0x5A, 0x60)));
        });
        ui.add_space(10.0);
        let mut save = false;
        ui.horizontal(|ui| {
            if primary(ui, "Save").clicked() {
                save = true;
            }
            if ui.button("Reset to library defaults").clicked() {
                // the original library's own defaults: Beijing54, CM 0, FE 500000, k 1
                cs.target = Ellipsoid::new("Beijing54", 6378245.0, 298.3);
                cs.proj = geo::Projection::default();
                self.f.cs_ell_custom = false;
            }
        });
        if save {
            self.project.coord = cs.clone();
            self.project.reproject();
            self.save();
            self.toast("Coordinate system saved; points recalculated");
        }
        self.f.cs = Some(cs);
    }

    pub fn ui_point_library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if primary(ui, "Add").clicked() {
                self.open(Screen::PointEdit(None));
            }
            ui.label("Search");
            ui.add(egui::TextEdit::singleline(&mut self.f.filter).desired_width(180.0).hint_text("name or code"));
            ui.label(RichText::new(format!("{} points", self.project.points.len())).color(Color32::GRAY));
        });
        ui.add_space(8.0);
        let filter = self.f.filter.to_lowercase();
        let mut edit: Option<usize> = None;
        let mut stake: Option<String> = None;
        let mut del: Option<usize> = None;
        let d = self.settings.decimals;
        card(ui, |ui| {
            egui::Grid::new("pts").striped(true).num_columns(8).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["Name", "Code", "Northing", "Easting", "Elevation", "Type", "Solution", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, p) in self.project.points.iter().enumerate() {
                    if !filter.is_empty() && !p.name.to_lowercase().contains(&filter) && !p.code.to_lowercase().contains(&filter) {
                        continue;
                    }
                    ui.label(&p.name);
                    ui.label(&p.code);
                    ui.monospace(format!("{:.*}", d, p.n));
                    ui.monospace(format!("{:.*}", d, p.e));
                    ui.monospace(format!("{:.*}", d, p.z));
                    ui.label(p.kind.label());
                    ui.label(if p.kind == PointKind::Survey || p.kind == PointKind::Stakeout { p.solution.label() } else { "-" });
                    ui.horizontal(|ui| {
                        if ui.small_button("Details").clicked() {
                            edit = Some(i);
                        }
                        if ui.small_button("Stake").clicked() {
                            stake = Some(p.name.clone());
                        }
                        if ui.small_button("Delete").clicked() {
                            del = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some(i) = edit {
            self.open(Screen::PointEdit(Some(i)));
        }
        if let Some(n) = stake {
            self.f.stake_target = n;
            self.open(Screen::PointStakeout);
        }
        if let Some(i) = del {
            self.confirm_delete = Some(i);
        }
        if let Some(i) = self.confirm_delete {
            let name = self.project.points.get(i).map(|p| p.name.clone()).unwrap_or_default();
            let mut close = false;
            egui::Window::new("Delete point")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Delete point {name}?"));
                    ui.horizontal(|ui| {
                        if danger(ui, "Delete").clicked() {
                            if i < self.project.points.len() {
                                self.project.points.remove(i);
                                for f in &mut self.project.features {
                                    f.points.retain(|n| *n != name);
                                }
                                self.save();
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.confirm_delete = None;
            }
        }
    }

    pub fn ui_point_edit(&mut self, ui: &mut egui::Ui, idx: Option<usize>) {
        let existing = idx.and_then(|i| self.project.points.get(i).cloned());
        card(ui, |ui| {
            egui::Grid::new("ptedit").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                field(ui, "Point Name", &mut self.f.pt_name);
                ui.label("Code");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.f.pt_code).desired_width(140.0));
                    egui::ComboBox::from_id_salt("ptcode").selected_text("Pick").width(70.0).show_ui(ui, |ui| {
                        for c in &self.project.codes {
                            if ui.selectable_label(false, c).clicked() {
                                self.f.pt_code = c.clone();
                            }
                        }
                    });
                });
                ui.end_row();
                field(ui, "Northing", &mut self.f.pt_n);
                field(ui, "Easting", &mut self.f.pt_e);
                field(ui, "Elevation", &mut self.f.pt_z);
            });
        });
        if let Some(p) = &existing {
            ui.add_space(10.0);
            card(ui, |ui| {
                egui::Grid::new("ptinfo").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Type", p.kind.label());
                    value_row(ui, "Latitude", geo::lat_str(p.lat));
                    value_row(ui, "Longitude", geo::lon_str(p.lon));
                    value_row(ui, "Ellipsoid Height", format!("{:.4}", p.h));
                    if p.kind == PointKind::Survey || p.kind == PointKind::Stakeout {
                        value_row(ui, "Antenna Height", format!("{:.3}", p.antenna_height));
                        value_row(ui, "Solution", p.solution.label());
                        value_row(ui, "HRMS", format!("{:.3}", p.hrms));
                        value_row(ui, "VRMS", format!("{:.3}", p.vrms));
                        value_row(ui, "PDOP", format!("{:.2}", p.pdop));
                        value_row(ui, "Satellites", p.sats.to_string());
                    }
                    value_row(ui, "Time", p.time.clone());
                });
            });
        }
        ui.add_space(10.0);
        if primary(ui, "Save").clicked() {
            let (Some(n), Some(e)) = (parse(&self.f.pt_n), parse(&self.f.pt_e)) else {
                self.toast("Northing and Easting must be numbers.");
                return;
            };
            let z = parse(&self.f.pt_z).unwrap_or(0.0);
            let name = self.f.pt_name.trim().to_string();
            if name.is_empty() {
                self.toast("Enter a point name.");
                return;
            }
            let clash = self.project.points.iter().enumerate().any(|(i, p)| p.name == name && Some(i) != idx);
            if clash {
                self.toast(format!("Point name {name} already exists."));
                return;
            }
            let (lat, lon, h) = self.project.coord.to_geo(n, e, z);
            match idx {
                Some(i) => {
                    let old = self.project.points[i].name.clone();
                    let p = &mut self.project.points[i];
                    let moved = (p.n - n).abs() > 1e-6 || (p.e - e).abs() > 1e-6 || (p.z - z).abs() > 1e-6;
                    p.name = name.clone();
                    p.code = self.f.pt_code.trim().to_string();
                    if moved {
                        p.n = n;
                        p.e = e;
                        p.z = z;
                        p.lat = lat;
                        p.lon = lon;
                        p.h = h;
                        if p.kind == PointKind::Survey {
                            p.kind = PointKind::Input;
                        }
                    }
                    for f in &mut self.project.features {
                        for pn in &mut f.points {
                            if *pn == old {
                                *pn = name.clone();
                            }
                        }
                    }
                }
                None => {
                    self.project.points.push(Point {
                        name: name.clone(),
                        code: self.f.pt_code.trim().to_string(),
                        n,
                        e,
                        z,
                        lat,
                        lon,
                        h,
                        antenna_height: 0.0,
                        solution: crate::gnss::Solution::None,
                        hrms: 0.0,
                        vrms: 0.0,
                        pdop: 0.0,
                        sats: 0,
                        time: model::now_string(),
                        kind: PointKind::Input,
                    });
                    self.project.advance_name(&name);
                }
            }
            self.save();
            self.back();
            self.toast(format!("Point {name} saved"));
        }
    }

    pub fn ui_export(&mut self, ui: &mut egui::Ui) {
        let formats = [
            "Name,Code,N,E,Z (*.csv)",
            "Name,E,N,Z,Code (*.csv)",
            "Name,B,L,H,Code (*.csv)",
            "Full point record (*.csv)",
            "Name N E Z Code (*.txt, space separated)",
        ];
        card(ui, |ui| {
            section(ui, "File format");
            for (i, f) in formats.iter().enumerate() {
                ui.radio_value(&mut self.f.export_format, i, *f);
            }
            ui.add_space(6.0);
            ui.label(format!("{} points in project {}", self.project.points.len(), self.project.name));
        });
        ui.add_space(10.0);
        if primary(ui, "Export").clicked() {
            let p = &self.project;
            let text = match self.f.export_format {
                0 => p.points.iter().map(|x| format!("{},{},{:.4},{:.4},{:.4}\n", x.name, x.code, x.n, x.e, x.z)).collect::<String>(),
                1 => p.points.iter().map(|x| format!("{},{:.4},{:.4},{:.4},{}\n", x.name, x.e, x.n, x.z, x.code)).collect::<String>(),
                2 => p.points.iter().map(|x| format!("{},{:.9},{:.9},{:.4},{}\n", x.name, x.lat, x.lon, x.h, x.code)).collect::<String>(),
                3 => p.csv(),
                _ => p.points.iter().map(|x| format!("{} {:.4} {:.4} {:.4} {}\n", x.name, x.n, x.e, x.z, x.code)).collect::<String>(),
            };
            let ext = if self.f.export_format == 4 { "txt" } else { "csv" };
            let dir = model::exports_dir();
            let path = dir.join(format!("{}_{}.{}", p.name, model::now_string().replace([':', ' '], "-"), ext));
            let res = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text));
            self.f.export_msg = match res {
                Ok(_) => format!("Exported to {}", path.display()),
                Err(e) => format!("Export failed: {e}"),
            };
        }
        if !self.f.export_msg.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(&self.f.export_msg).color(Color32::from_rgb(0x1E, 0x7A, 0x3A)));
        }
    }

    pub fn ui_import(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.label("Import points from a text file with lines of Name,N,E,Z[,Code] (comma, space or tab separated).");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("File path");
                ui.add(egui::TextEdit::singleline(&mut self.f.import_path).desired_width(420.0).hint_text(r"C:\data\points.csv"));
            });
        });
        ui.add_space(10.0);
        if primary(ui, "Import").clicked() {
            match std::fs::read_to_string(self.f.import_path.trim().trim_matches('"')) {
                Err(e) => self.f.import_msg = format!("Can't read the file: {e}"),
                Ok(text) => {
                    let (mut added, mut skipped) = (0, 0);
                    for line in text.lines() {
                        let parts: Vec<&str> = line.split([',', ';', '\t', ' ']).map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                        if parts.len() < 3 {
                            continue;
                        }
                        let (Some(n), Some(e)) = (parse(parts[1]), parse(parts[2])) else { skipped += 1; continue };
                        let z = parts.get(3).and_then(|s| parse(s)).unwrap_or(0.0);
                        let name = parts[0].to_string();
                        if self.project.find(&name).is_some() {
                            skipped += 1;
                            continue;
                        }
                        let (lat, lon, h) = self.project.coord.to_geo(n, e, z);
                        self.project.points.push(Point {
                            name,
                            code: parts.get(4).map(|s| s.to_string()).unwrap_or_default(),
                            n, e, z, lat, lon, h,
                            antenna_height: 0.0,
                            solution: crate::gnss::Solution::None,
                            hrms: 0.0, vrms: 0.0, pdop: 0.0, sats: 0,
                            time: model::now_string(),
                            kind: PointKind::Input,
                        });
                        added += 1;
                    }
                    self.save();
                    self.f.import_msg = format!("Imported {added} points, skipped {skipped}.");
                }
            }
        }
        if !self.f.import_msg.is_empty() {
            ui.add_space(6.0);
            ui.label(&self.f.import_msg);
        }
    }

    pub fn ui_code_library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.f.new_code).desired_width(180.0).hint_text("new code"));
            if primary(ui, "Add").clicked() {
                let c = self.f.new_code.trim().to_string();
                if !c.is_empty() && !self.project.codes.contains(&c) {
                    self.project.codes.push(c);
                    self.f.new_code.clear();
                    self.save();
                }
            }
        });
        ui.add_space(8.0);
        let mut remove: Option<usize> = None;
        card(ui, |ui| {
            egui::Grid::new("codes").striped(true).num_columns(3).spacing([24.0, 6.0]).show(ui, |ui| {
                for (i, c) in self.project.codes.iter().enumerate() {
                    ui.label(c);
                    let used = self.project.points.iter().filter(|p| p.code == *c).count();
                    ui.label(RichText::new(format!("{used} points")).color(Color32::GRAY));
                    if ui.small_button("Delete").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = remove {
            self.project.codes.remove(i);
            self.save();
        }
    }

    pub fn ui_software_settings(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            egui::Grid::new("sw").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Angle format");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.settings.dms_angles, true, "dd°mm'ss\"");
                    ui.radio_value(&mut self.settings.dms_angles, false, "Decimal degrees");
                });
                ui.end_row();
                ui.label("Coordinate decimals");
                ui.horizontal(|ui| {
                    for d in [2usize, 3, 4] {
                        ui.radio_value(&mut self.settings.decimals, d, d.to_string());
                    }
                });
                ui.end_row();
                ui.label("Show point names on map");
                ui.checkbox(&mut self.settings.show_names, "");
                ui.end_row();
            });
        });
    }

    pub fn ui_about(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.label(RichText::new("eSurvey Desk").size(22.0).strong());
            ui.label("Version 0.1 (desktop)");
            ui.add_space(8.0);
            ui.label("A desktop GNSS survey field program: projects, coordinate systems, point survey, stakeout and COGO tools.");
            ui.label("This desktop version connects to a built-in Demo receiver; Bluetooth and Wi-Fi receivers are not supported here.");
            ui.add_space(8.0);
            ui.label(RichText::new("Tip: in Point Survey and Stakeout, move the demo antenna with the arrow keys (hold Shift to walk slowly).").color(BLUE));
        });
    }
}
