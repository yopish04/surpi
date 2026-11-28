//! Tools tab: COGO calculations.

use crate::app::{card, parse, primary, section, value_row, App, PtIn};
use crate::geo::{self, DEG};
use crate::model::{self, Point, PointKind};
use eframe::egui::{self, Color32, RichText};

/// A point typed in, or filled from the project's points.
pub(crate) fn pt_input(ui: &mut egui::Ui, id: &str, label: &str, points: &[Point], pt: &mut PtIn) {
    ui.label(RichText::new(label).strong());
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(id).selected_text("From points").width(110.0).height(300.0).show_ui(ui, |ui| {
            for p in points {
                if ui.selectable_label(false, &p.name).clicked() {
                    pt.set(p);
                }
            }
        });
        ui.label("N");
        ui.add(egui::TextEdit::singleline(&mut pt.n).desired_width(120.0));
        ui.label("E");
        ui.add(egui::TextEdit::singleline(&mut pt.e).desired_width(120.0));
        ui.label("Z");
        ui.add(egui::TextEdit::singleline(&mut pt.z).desired_width(80.0));
    });
    ui.add_space(4.0);
}

impl App {
    fn save_calc_point(&mut self, n: f64, e: f64, z: f64) {
        let name = if self.f.save_name.trim().is_empty() { self.project.next_name() } else { self.f.save_name.trim().to_string() };
        if self.project.find(&name).is_some() {
            self.toast(format!("Point name {name} already exists."));
            return;
        }
        let (lat, lon, h) = self.project.coord.to_geo(n, e, z);
        self.project.points.push(Point {
            name: name.clone(),
            code: "CALC".into(),
            n, e, z, lat, lon, h,
            antenna_height: 0.0,
            solution: crate::gnss::Solution::None,
            hrms: 0.0, vrms: 0.0, pdop: 0.0, sats: 0,
            time: model::now_string(),
            kind: PointKind::Calculated,
        });
        self.project.advance_name(&name);
        self.f.save_name = self.project.next_name();
        self.save();
        self.toast(format!("Point {name} saved"));
    }

    pub(crate) fn save_row(&mut self, ui: &mut egui::Ui, result: Option<(f64, f64, f64)>) {
        if let Some((n, e, z)) = result {
            ui.horizontal(|ui| {
                ui.label("Save as");
                if self.f.save_name.is_empty() {
                    self.f.save_name = self.project.next_name();
                }
                ui.add(egui::TextEdit::singleline(&mut self.f.save_name).desired_width(120.0));
                if primary(ui, "Save point").clicked() {
                    self.save_calc_point(n, e, z);
                }
            });
        }
    }

    pub fn ui_tool_convert(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.f.conv_dir, 0, "BLH → NEZ");
                ui.radio_value(&mut self.f.conv_dir, 1, "NEZ → BLH");
            });
            ui.add_space(6.0);
            if self.f.conv_dir == 0 {
                egui::Grid::new("cv").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    ui.label("Latitude (dd.mmss or d m s)");
                    ui.add(egui::TextEdit::singleline(&mut self.f.conv_b).desired_width(200.0).hint_text("-6.103"));
                    ui.end_row();
                    ui.label("Longitude");
                    ui.add(egui::TextEdit::singleline(&mut self.f.conv_l).desired_width(200.0).hint_text("106.4937"));
                    ui.end_row();
                    ui.label("Ellipsoid Height (m)");
                    ui.add(egui::TextEdit::singleline(&mut self.f.conv_h).desired_width(200.0));
                    ui.end_row();
                });
                if ui.button("Use current position").clicked() {
                    self.f.conv_b = format!("{:.9}", geo::deg_to_dmmss(self.recv.lat));
                    self.f.conv_l = format!("{:.9}", geo::deg_to_dmmss(self.recv.lon));
                    self.f.conv_h = format!("{:.4}", self.recv.h);
                }
            } else {
                let pts = self.project.points.clone();
                pt_input(ui, "cvp", "Grid point", &pts, &mut self.f.conv_pt);
            }
        });
        ui.add_space(10.0);
        let cs = self.project.coord.clone();
        let res = if self.f.conv_dir == 0 {
            let b = angle_field(&self.f.conv_b);
            let l = angle_field(&self.f.conv_l);
            let h = parse(&self.f.conv_h).unwrap_or(0.0);
            match (b, l) {
                (Some(b), Some(l)) => {
                    let (n, e, z) = cs.to_grid(b, l, h);
                    Some((b, l, h, n, e, z))
                }
                _ => None,
            }
        } else {
            self.f.conv_pt.get().map(|(n, e, z)| {
                let (b, l, h) = cs.to_geo(n, e, z);
                (b, l, h, n, e, z)
            })
        };
        if let Some((b, l, h, n, e, z)) = res {
            let (x, y, zz) = geo::blh_to_xyz(&cs.target, b, l, h);
            card(ui, |ui| {
                section(ui, &format!("Result ({})", cs.name));
                egui::Grid::new("cvr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Latitude", geo::lat_str(b));
                    value_row(ui, "Longitude", geo::lon_str(l));
                    value_row(ui, "Ellipsoid Height", format!("{:.4}", h));
                    value_row(ui, "Northing", format!("{:.4}", n));
                    value_row(ui, "Easting", format!("{:.4}", e));
                    value_row(ui, "Elevation", format!("{:.4}", z));
                    value_row(ui, "X (ECEF)", format!("{:.4}", x));
                    value_row(ui, "Y (ECEF)", format!("{:.4}", y));
                    value_row(ui, "Z (ECEF)", format!("{:.4}", zz));
                });
            });
        } else {
            ui.label(RichText::new("Enter coordinates to convert.").color(Color32::GRAY));
        }
    }

    pub fn ui_tool_inverse(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "inv1", "Start point", &pts, &mut self.f.p1);
            pt_input(ui, "inv2", "End point", &pts, &mut self.f.p2);
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b)) = (self.f.p1.get(), self.f.p2.get()) {
            let (az, d) = geo::inverse(a.0, a.1, b.0, b.1);
            let dz = b.2 - a.2;
            let slope = (d * d + dz * dz).sqrt();
            let back = (az + 180.0) % 360.0;
            card(ui, |ui| {
                egui::Grid::new("invr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Azimuth", self.fmt_angle(az));
                    value_row(ui, "Back azimuth", self.fmt_angle(back));
                    value_row(ui, "Horizontal distance", format!("{:.4} m", d));
                    value_row(ui, "Slope distance", format!("{:.4} m", slope));
                    value_row(ui, "Height difference", format!("{:.4} m", dz));
                    value_row(ui, "Slope", if d > 0.0 { format!("{:.3} %", dz / d * 100.0) } else { "-".into() });
                    value_row(ui, "ΔN / ΔE", format!("{:.4} / {:.4}", b.0 - a.0, b.1 - a.1));
                });
            });
        }
    }

    pub fn ui_tool_forward(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "fw1", "Start point", &pts, &mut self.f.p1);
            egui::Grid::new("fw").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Azimuth (dd.mmss)");
                ui.add(egui::TextEdit::singleline(&mut self.f.az).desired_width(160.0));
                ui.end_row();
                ui.label("Horizontal distance (m)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dist).desired_width(160.0));
                ui.end_row();
                ui.label("Height difference (m)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dz).desired_width(160.0));
                ui.end_row();
            });
        });
        ui.add_space(10.0);
        let res = match (self.f.p1.get(), angle_field(&self.f.az), parse(&self.f.dist)) {
            (Some(a), Some(az), Some(d)) => {
                let (n, e) = geo::forward(a.0, a.1, az, d);
                Some((n, e, a.2 + parse(&self.f.dz).unwrap_or(0.0)))
            }
            _ => None,
        };
        if let Some((n, e, z)) = res {
            card(ui, |ui| {
                egui::Grid::new("fwr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Northing", format!("{:.4}", n));
                    value_row(ui, "Easting", format!("{:.4}", e));
                    value_row(ui, "Elevation", format!("{:.4}", z));
                });
                self.save_row(ui, res);
            });
        }
    }

    pub fn ui_tool_area(&mut self, ui: &mut egui::Ui) {
        let names: Vec<String> = self.project.points.iter().map(|p| p.name.clone()).collect();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("arp")
                    .selected_text(if self.f.area_pick.is_empty() { "Select point".to_string() } else { self.f.area_pick.clone() })
                    .width(140.0)
                    .height(300.0)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut self.f.area_pick, n.clone(), n);
                        }
                    });
                if ui.button("Add").clicked() && !self.f.area_pick.is_empty() {
                    self.f.area_pts.push(self.f.area_pick.clone());
                }
                if ui.button("Add all points").clicked() {
                    self.f.area_pts = names.clone();
                }
                if ui.button("Clear").clicked() {
                    self.f.area_pts.clear();
                }
            });
            ui.add_space(6.0);
            let mut remove = None;
            egui::Grid::new("arl").striped(true).num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
                for (i, n) in self.f.area_pts.iter().enumerate() {
                    ui.label(format!("{}", i + 1));
                    ui.label(n);
                    if let Some(p) = self.project.find(n) {
                        ui.monospace(format!("{:.3}, {:.3}", p.n, p.e));
                    } else {
                        ui.label("missing");
                    }
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                self.f.area_pts.remove(i);
            }
        });
        ui.add_space(10.0);
        let pts: Vec<(f64, f64)> = self.f.area_pts.iter().filter_map(|n| self.project.find(n)).map(|p| (p.n, p.e)).collect();
        if pts.len() >= 3 {
            let (a, per) = geo::area_perimeter(&pts);
            card(ui, |ui| {
                egui::Grid::new("arr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Area", format!("{:.3} m²", a));
                    value_row(ui, "Area", format!("{:.4} ha", a / 10000.0));
                    value_row(ui, "Perimeter", format!("{:.3} m", per));
                    value_row(ui, "Vertices", pts.len().to_string());
                });
            });
        } else {
            ui.label(RichText::new("Add at least three points.").color(Color32::GRAY));
        }
    }

    pub fn ui_tool_angle(&mut self, ui: &mut egui::Ui) {
        let units = ["dd.mmss", "Decimal degrees", "Radians", "Gon"];
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Input");
                ui.add(egui::TextEdit::singleline(&mut self.f.angle_in).desired_width(160.0));
                egui::ComboBox::from_id_salt("angu").selected_text(units[self.f.angle_unit]).show_ui(ui, |ui| {
                    for (i, u) in units.iter().enumerate() {
                        ui.selectable_value(&mut self.f.angle_unit, i, *u);
                    }
                });
            });
        });
        ui.add_space(10.0);
        if let Some(v) = parse(&self.f.angle_in) {
            let deg = match self.f.angle_unit {
                0 => geo::dmmss_to_deg(v),
                1 => v,
                2 => v / DEG,
                _ => v * 0.9,
            };
            card(ui, |ui| {
                egui::Grid::new("angr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Degrees, minutes, seconds", geo::dms(deg, 4));
                    value_row(ui, "dd.mmss", format!("{:.8}", geo::deg_to_dmmss(deg)));
                    value_row(ui, "Decimal degrees", format!("{:.10}", deg));
                    value_row(ui, "Radians", format!("{:.10}", deg * DEG));
                    value_row(ui, "Gon", format!("{:.8}", deg / 0.9));
                });
            });
        }
    }

    pub fn ui_tool_two_lines(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            section(ui, "Line 1");
            pt_input(ui, "tl1", "Point 1", &pts, &mut self.f.p1);
            pt_input(ui, "tl2", "Point 2", &pts, &mut self.f.p2);
            section(ui, "Line 2");
            pt_input(ui, "tl3", "Point 3", &pts, &mut self.f.p3);
            pt_input(ui, "tl4", "Point 4", &pts, &mut self.f.p4);
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(c), Some(d)) = (self.f.p1.get(), self.f.p2.get(), self.f.p3.get(), self.f.p4.get()) {
            let (az1, _) = geo::inverse(a.0, a.1, b.0, b.1);
            let (az2, _) = geo::inverse(c.0, c.1, d.0, d.1);
            let mut ang = (az2 - az1).rem_euclid(360.0);
            let acute = if ang > 180.0 { 360.0 - ang } else { ang };
            let acute = if acute > 90.0 { 180.0 - acute } else { acute };
            if ang < 0.0 {
                ang += 360.0;
            }
            card(ui, |ui| {
                egui::Grid::new("tlr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Azimuth of line 1", self.fmt_angle(az1));
                    value_row(ui, "Azimuth of line 2", self.fmt_angle(az2));
                    value_row(ui, "Angle (line 1 → line 2, clockwise)", self.fmt_angle(ang));
                    value_row(ui, "Acute angle", self.fmt_angle(acute));
                });
            });
        }
    }

    pub fn ui_tool_offset(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            section(ui, "Line");
            pt_input(ui, "of1", "Start point", &pts, &mut self.f.p1);
            pt_input(ui, "of2", "End point", &pts, &mut self.f.p2);
            section(ui, "Point to place on the line (optional)");
            pt_input(ui, "of3", "Point", &pts, &mut self.f.p3);
            section(ui, "Or: station and offset to coordinates");
            ui.horizontal(|ui| {
                ui.label("Station");
                ui.add(egui::TextEdit::singleline(&mut self.f.station).desired_width(110.0));
                ui.label("Offset (right +)");
                ui.add(egui::TextEdit::singleline(&mut self.f.offset).desired_width(110.0));
            });
        });
        ui.add_space(10.0);
        let (Some(a), Some(b)) = (self.f.p1.get(), self.f.p2.get()) else { return };
        let (az, len) = geo::inverse(a.0, a.1, b.0, b.1);
        let mut result = None;
        card(ui, |ui| {
            egui::Grid::new("ofr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                value_row(ui, "Line azimuth", self.fmt_angle(az));
                value_row(ui, "Line length", format!("{:.4} m", len));
                if let Some(p) = self.f.p3.get() {
                    let (st, off) = geo::station_offset((a.0, a.1), (b.0, b.1), (p.0, p.1));
                    value_row(ui, "Point station", format!("{:.4} m", st));
                    value_row(ui, "Point offset", format!("{:.4} m {}", off.abs(), if off >= 0.0 { "right" } else { "left" }));
                }
                if let (Some(st), Some(off)) = (parse(&self.f.station), parse(&self.f.offset)) {
                    let (n0, e0) = geo::forward(a.0, a.1, az, st);
                    let (n, e) = geo::forward(n0, e0, az + 90.0, off);
                    let t = if len > 0.0 { st / len } else { 0.0 };
                    let z = a.2 + (b.2 - a.2) * t;
                    value_row(ui, "Northing", format!("{:.4}", n));
                    value_row(ui, "Easting", format!("{:.4}", e));
                    value_row(ui, "Elevation (on line)", format!("{:.4}", z));
                    result = Some((n, e, z));
                }
            });
            self.save_row(ui, result);
        });
    }

    pub fn ui_tool_intersect(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            section(ui, "Line 1");
            pt_input(ui, "ix1", "Point 1", &pts, &mut self.f.p1);
            pt_input(ui, "ix2", "Point 2", &pts, &mut self.f.p2);
            section(ui, "Line 2");
            pt_input(ui, "ix3", "Point 3", &pts, &mut self.f.p3);
            pt_input(ui, "ix4", "Point 4", &pts, &mut self.f.p4);
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(c), Some(d)) = (self.f.p1.get(), self.f.p2.get(), self.f.p3.get(), self.f.p4.get()) {
            match geo::intersect((a.0, a.1), (b.0, b.1), (c.0, c.1), (d.0, d.1)) {
                Some((n, e)) => {
                    let res = Some((n, e, 0.0));
                    card(ui, |ui| {
                        egui::Grid::new("ixr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                            value_row(ui, "Northing", format!("{:.4}", n));
                            value_row(ui, "Easting", format!("{:.4}", e));
                        });
                        self.save_row(ui, res);
                    });
                }
                None => {
                    ui.label(RichText::new("The lines are parallel: no intersection.").color(Color32::RED));
                }
            }
        }
    }

    pub fn ui_tool_great_circle(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            egui::Grid::new("gc").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                let labels = ["Latitude 1 (dd.mmss)", "Longitude 1", "Latitude 2", "Longitude 2"];
                for (i, l) in labels.iter().enumerate() {
                    ui.label(*l);
                    ui.add(egui::TextEdit::singleline(&mut self.f.gc[i]).desired_width(180.0));
                    ui.end_row();
                }
            });
            if ui.button("Point 1 = current position").clicked() {
                self.f.gc[0] = format!("{:.9}", geo::deg_to_dmmss(self.recv.lat));
                self.f.gc[1] = format!("{:.9}", geo::deg_to_dmmss(self.recv.lon));
            }
        });
        ui.add_space(10.0);
        let v: Vec<Option<f64>> = self.f.gc.iter().map(|s| angle_field(s)).collect();
        if let (Some(a), Some(b), Some(c), Some(d)) = (v[0], v[1], v[2], v[3]) {
            let dist = geo::great_circle(&self.project.coord.target, a, b, c, d);
            card(ui, |ui| {
                egui::Grid::new("gcr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Great-circle distance", format!("{:.3} m", dist));
                    value_row(ui, "", format!("{:.4} km", dist / 1000.0));
                });
            });
        }
    }
}

/// Angle text: "dd.mmss" when it is a single number, otherwise "d m s" / "d°m's\"".
pub(crate) fn angle_field(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<f64>() {
        return Some(geo::dmmss_to_deg(v));
    }
    geo::parse_angle(t)
}
