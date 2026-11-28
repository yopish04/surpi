//! Localization (4-parameter + height shift), more COGO tools, and the comparison page.

use crate::app::{card, parse, primary, section, value_row, App};
use crate::geo::{self, FourParam};
use crate::icons::{BLUE, RED};
use crate::screens_tools::{angle_field, pt_input};
use eframe::egui::{self, Color32, RichText};

const OK: Color32 = Color32::from_rgb(0x1E, 0x8E, 0x3E);

impl App {
    pub fn ui_localization(&mut self, ui: &mut egui::Ui) {
        let names: Vec<String> = self.project.points.iter().map(|p| p.name.clone()).collect();
        card(ui, |ui| {
            ui.label("Pair each known control point (local coordinates) with the same point measured by GNSS. One pair gives a shift; two or more also solve rotation and scale.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Known point");
                combo(ui, "lk", &names, &mut self.f.loc_known);
                ui.label("Measured point");
                combo(ui, "lm", &names, &mut self.f.loc_meas);
                if primary(ui, "Add").clicked() {
                    if self.f.loc_known.is_empty() || self.f.loc_meas.is_empty() || self.f.loc_known == self.f.loc_meas {
                        self.toast("Pick two different points.");
                    } else {
                        self.f.loc_pairs.push((self.f.loc_known.clone(), self.f.loc_meas.clone()));
                    }
                }
            });
            ui.checkbox(&mut self.f.loc_height, "Also fit height (average height difference)");
        });
        ui.add_space(8.0);

        // measured points as plain projected grid (without any localization already applied)
        let cs = self.project.coord.clone();
        let mut pairs = Vec::new();
        let mut dhs = Vec::new();
        for (k, m) in &self.f.loc_pairs {
            if let (Some(kp), Some(mp)) = (self.project.find(k), self.project.find(m)) {
                let (pn, pe, pz) = cs.to_plane(mp.lat, mp.lon, mp.h);
                pairs.push(((pn, pe), (kp.n, kp.e)));
                dhs.push(kp.z - pz);
            }
        }
        let fit = FourParam::fit(&pairs);
        let dh = if self.f.loc_height && !dhs.is_empty() { dhs.iter().sum::<f64>() / dhs.len() as f64 } else { 0.0 };

        let mut remove = None;
        card(ui, |ui| {
            egui::Grid::new("locp").striped(true).num_columns(6).spacing([20.0, 6.0]).show(ui, |ui| {
                for h in ["Known", "Measured", "HR residual", "VR residual", "", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, (k, m)) in self.f.loc_pairs.iter().enumerate() {
                    ui.label(k);
                    ui.label(m);
                    match (fit, pairs.get(i)) {
                        (Some(f), Some(((sn, se), (tn, te)))) => {
                            let (n, e) = f.apply(*sn, *se);
                            let hr = ((n - tn).powi(2) + (e - te).powi(2)).sqrt();
                            let vr = if self.f.loc_height { (dhs[i] - dh).abs() } else { 0.0 };
                            ui.monospace(format!("{:.4}", hr));
                            ui.monospace(format!("{:.4}", vr));
                        }
                        _ => {
                            ui.label("-");
                            ui.label("-");
                        }
                    }
                    ui.label("");
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if self.f.loc_pairs.is_empty() {
                ui.label(RichText::new("No point pairs yet.").color(Color32::GRAY));
            }
        });
        if let Some(i) = remove {
            self.f.loc_pairs.remove(i);
        }
        ui.add_space(8.0);
        if let Some(f) = fit {
            card(ui, |ui| {
                section(ui, "Four parameters");
                egui::Grid::new("locr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "North translation (m)", format!("{:.4}", f.dn));
                    value_row(ui, "East translation (m)", format!("{:.4}", f.de));
                    value_row(ui, "Rotation", geo::dms(f.rot_deg, 4));
                    value_row(ui, "Scale", format!("{:.10}", f.scale));
                    value_row(ui, "Height shift (m)", format!("{:.4}", dh));
                });
            });
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            if fit.is_some() && primary(ui, "Apply").clicked() {
                self.project.coord.four = fit;
                self.project.coord.dh = dh;
                self.reproject_after_localization();
                self.toast("Localization applied to the project");
            }
            if (self.project.coord.four.is_some() || self.project.coord.dh != 0.0) && ui.button("Remove localization").clicked() {
                self.project.coord.four = None;
                self.project.coord.dh = 0.0;
                self.reproject_after_localization();
                self.toast("Localization removed");
            }
        });
        if let Some(f) = self.project.coord.four {
            ui.add_space(6.0);
            ui.label(RichText::new(format!(
                "In use: ΔN {:.4}  ΔE {:.4}  rotation {}  scale {:.8}  ΔH {:.4}",
                f.dn, f.de, geo::dms(f.rot_deg, 2), f.scale, self.project.coord.dh
            )).color(OK));
        }
    }

    /// Survey points get new grid values; known (typed) points keep theirs.
    fn reproject_after_localization(&mut self) {
        let cs = self.project.coord.clone();
        for p in &mut self.project.points {
            match p.kind {
                crate::model::PointKind::Survey | crate::model::PointKind::Stakeout => {
                    let (n, e, z) = cs.to_grid(p.lat, p.lon, p.h);
                    p.n = n;
                    p.e = e;
                    p.z = z;
                }
                _ => {
                    let (lat, lon, h) = cs.to_geo(p.n, p.e, p.z);
                    p.lat = lat;
                    p.lon = lon;
                    p.h = h;
                }
            }
        }
        self.save();
    }

    pub fn ui_tool_extend(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "ex1", "Start point", &pts, &mut self.f.p1);
            pt_input(ui, "ex2", "End point", &pts, &mut self.f.p2);
            ui.horizontal(|ui| {
                ui.label("Extend distance beyond the end point (m, negative = back toward start)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dist).desired_width(110.0));
            });
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(d)) = (self.f.p1.get(), self.f.p2.get(), parse(&self.f.dist)) {
            let (az, len) = geo::inverse(a.0, a.1, b.0, b.1);
            if len <= 0.0 {
                return;
            }
            let (n, e) = geo::forward(b.0, b.1, az, d);
            let z = b.2 + (b.2 - a.2) * d / len;
            let res = Some((n, e, z));
            card(ui, |ui| {
                egui::Grid::new("exr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Northing", format!("{:.4}", n));
                    value_row(ui, "Easting", format!("{:.4}", e));
                    value_row(ui, "Elevation (on slope)", format!("{:.4}", z));
                });
                self.save_row(ui, res);
            });
        }
    }

    pub fn ui_tool_angle_intersect(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "ai1", "Point A", &pts, &mut self.f.p1);
            pt_input(ui, "ai2", "Point B", &pts, &mut self.f.p2);
            egui::Grid::new("ai").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Angle at A (dd.mmss)");
                ui.add(egui::TextEdit::singleline(&mut self.f.az).desired_width(140.0));
                ui.end_row();
                ui.label("Angle at B (dd.mmss)");
                ui.add(egui::TextEdit::singleline(&mut self.f.angle2).desired_width(140.0));
                ui.end_row();
                ui.label("Unknown point lies");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.f.left_side, true, "Left of A→B");
                    ui.radio_value(&mut self.f.left_side, false, "Right of A→B");
                });
                ui.end_row();
            });
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(al), Some(be)) = (self.f.p1.get(), self.f.p2.get(), angle_field(&self.f.az), angle_field(&self.f.angle2)) {
            match geo::angle_intersect((a.0, a.1), (b.0, b.1), al, be, self.f.left_side) {
                Some((n, e)) if al + be < 180.0 => {
                    let res = Some((n, e, 0.0));
                    card(ui, |ui| {
                        egui::Grid::new("air").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                            value_row(ui, "Northing", format!("{:.4}", n));
                            value_row(ui, "Easting", format!("{:.4}", e));
                        });
                        self.save_row(ui, res);
                    });
                }
                _ => {
                    ui.label(RichText::new("No intersection: the two angles must add up to less than 180°.").color(RED));
                }
            }
        }
    }

    pub fn ui_tool_dist_intersect(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "di1", "Point A", &pts, &mut self.f.p1);
            pt_input(ui, "di2", "Point B", &pts, &mut self.f.p2);
            egui::Grid::new("di").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Distance from A (m)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dist).desired_width(140.0));
                ui.end_row();
                ui.label("Distance from B (m)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dist2).desired_width(140.0));
                ui.end_row();
                ui.label("Unknown point lies");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.f.left_side, true, "Left of A→B");
                    ui.radio_value(&mut self.f.left_side, false, "Right of A→B");
                });
                ui.end_row();
            });
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(da), Some(db)) = (self.f.p1.get(), self.f.p2.get(), parse(&self.f.dist), parse(&self.f.dist2)) {
            match geo::distance_intersect((a.0, a.1), (b.0, b.1), da, db, self.f.left_side) {
                Some((n, e)) => {
                    let res = Some((n, e, 0.0));
                    card(ui, |ui| {
                        egui::Grid::new("dir").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                            value_row(ui, "Northing", format!("{:.4}", n));
                            value_row(ui, "Easting", format!("{:.4}", e));
                        });
                        self.save_row(ui, res);
                    });
                }
                None => {
                    ui.label(RichText::new("No solution: the two distances don't reach each other.").color(RED));
                }
            }
        }
    }

    pub fn ui_tool_equal(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "eq1", "Start point", &pts, &mut self.f.p1);
            pt_input(ui, "eq2", "End point", &pts, &mut self.f.p2);
            ui.horizontal(|ui| {
                ui.label("Number of equal parts");
                ui.add(egui::TextEdit::singleline(&mut self.f.parts).desired_width(80.0));
            });
        });
        ui.add_space(10.0);
        let parts = self.f.parts.trim().parse::<usize>().ok().filter(|n| (2..=500).contains(n));
        if let (Some(a), Some(b), Some(k)) = (self.f.p1.get(), self.f.p2.get(), parts) {
            let list: Vec<(f64, f64, f64)> = (1..k)
                .map(|i| {
                    let t = i as f64 / k as f64;
                    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
                })
                .collect();
            let (_, len) = geo::inverse(a.0, a.1, b.0, b.1);
            let mut save_all = false;
            card(ui, |ui| {
                ui.label(format!("Segment length {:.4} m", len / k as f64));
                egui::Grid::new("eqr").striped(true).num_columns(4).spacing([24.0, 4.0]).show(ui, |ui| {
                    for (i, (n, e, z)) in list.iter().enumerate() {
                        ui.label(format!("{}", i + 1));
                        ui.monospace(format!("{:.4}", n));
                        ui.monospace(format!("{:.4}", e));
                        ui.monospace(format!("{:.4}", z));
                        ui.end_row();
                    }
                });
                if primary(ui, "Save all points").clicked() {
                    save_all = true;
                }
            });
            if save_all {
                for (n, e, z) in list {
                    self.f.save_name = self.project.next_name();
                    self.save_calc_point_pub(n, e, z);
                }
            }
        }
    }

    pub fn ui_tool_vertical(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "vd1", "Line start", &pts, &mut self.f.p1);
            pt_input(ui, "vd2", "Line end", &pts, &mut self.f.p2);
            pt_input(ui, "vd3", "Point", &pts, &mut self.f.p3);
        });
        ui.add_space(10.0);
        if let (Some(a), Some(b), Some(p)) = (self.f.p1.get(), self.f.p2.get(), self.f.p3.get()) {
            let (st, off) = geo::station_offset((a.0, a.1), (b.0, b.1), (p.0, p.1));
            let (az, _) = geo::inverse(a.0, a.1, b.0, b.1);
            let (fn_, fe) = geo::forward(a.0, a.1, az, st);
            let res = Some((fn_, fe, 0.0));
            card(ui, |ui| {
                egui::Grid::new("vdr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Perpendicular distance", format!("{:.4} m ({})", off.abs(), if off >= 0.0 { "right" } else { "left" }));
                    value_row(ui, "Foot distance from start", format!("{:.4} m", st));
                    value_row(ui, "Foot Northing", format!("{:.4}", fn_));
                    value_row(ui, "Foot Easting", format!("{:.4}", fe));
                });
                self.save_row(ui, res);
            });
        }
    }

    pub fn ui_tool_bisector(&mut self, ui: &mut egui::Ui) {
        let pts = self.project.points.clone();
        card(ui, |ui| {
            pt_input(ui, "bs1", "Vertex", &pts, &mut self.f.p1);
            pt_input(ui, "bs2", "Point on first side", &pts, &mut self.f.p2);
            pt_input(ui, "bs3", "Point on second side", &pts, &mut self.f.p3);
            ui.horizontal(|ui| {
                ui.label("Distance along the bisector (m)");
                ui.add(egui::TextEdit::singleline(&mut self.f.dist).desired_width(110.0));
            });
        });
        ui.add_space(10.0);
        if let (Some(v), Some(a), Some(b)) = (self.f.p1.get(), self.f.p2.get(), self.f.p3.get()) {
            let (az1, _) = geo::inverse(v.0, v.1, a.0, a.1);
            let (az2, _) = geo::inverse(v.0, v.1, b.0, b.1);
            let ang = (az2 - az1).rem_euclid(360.0);
            let bis = (az1 + ang / 2.0).rem_euclid(360.0);
            let mut res = None;
            card(ui, |ui| {
                egui::Grid::new("bsr").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    value_row(ui, "Included angle", self.fmt_angle(ang));
                    value_row(ui, "Bisector azimuth", self.fmt_angle(bis));
                    if let Some(d) = parse(&self.f.dist) {
                        let (n, e) = geo::forward(v.0, v.1, bis, d);
                        value_row(ui, "Northing", format!("{:.4}", n));
                        value_row(ui, "Easting", format!("{:.4}", e));
                        res = Some((n, e, v.2));
                    }
                });
                self.save_row(ui, res);
            });
        }
    }

    pub fn ui_compare(&mut self, ui: &mut egui::Ui) {
        let row = |ui: &mut egui::Ui, what: &str, status: &str, note: &str| {
            let col = match status {
                "Same" => OK,
                "Partly" => Color32::from_rgb(0xC7, 0x7C, 0x02),
                _ => RED,
            };
            ui.label(what);
            ui.label(RichText::new(status).color(col).strong());
            ui.label(RichText::new(note).color(Color32::from_rgb(0x55, 0x5A, 0x60)));
            ui.end_row();
        };
        card(ui, |ui| {
            section(ui, "Calculation engine");
            egui::Grid::new("cmp1").striped(true).num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                row(ui, "Ellipsoids and BLH ↔ XYZ", "Same", "Same constants and formula as the original's coordinate library");
                row(ui, "Gauss / UTM projection", "Same", "Same parameters (central meridian, false N/E, scale, origin, projection height)");
                row(ui, "Localization (4 parameters)", "Same", "Same least-squares method; height uses an average shift");
                row(ui, "7-parameter, grid and geoid files", "Not yet", "Not rebuilt");
                row(ui, "Real GNSS receiver", "Same", "In the Android rover app (Bluetooth NMEA, any brand, plus NTRIP); this desktop is the drafter console");
            });
            section(ui, "Features");
            egui::Grid::new("cmp2").striped(true).num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                row(ui, "Projects, points, codes, export/import", "Same", "CSV/TXT; DXF & KML export of rover points (drafter console); no SHP yet");
                row(ui, "Point survey (point/polyline/polygon)", "Same", "");
                row(ui, "Point and line stakeout", "Same", "");
                row(ui, "GPS status, sky plot, signal", "Same", "Values from the Demo receiver");
                row(ui, "Rover / Base / Static settings", "Partly", "Settings screens only; nothing is sent to a device");
                row(ui, "Road, curve, railway, electric, GIS, CAD, AR", "Not yet", "Large modules of the original not rebuilt");
            });
            section(ui, "Tools");
            egui::Grid::new("cmp3").striped(true).num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                row(ui, "COGO calculations (15 tools)", "Same", "Converter, inverse, positive, area, angles, intersections, offset, extend, equal points, bisector...");
                row(ui, "Volume, area cut, slow bending, ionosphere", "Not yet", "Not rebuilt");
            });
        });
        let _ = BLUE;
    }

    pub fn save_calc_point_pub(&mut self, n: f64, e: f64, z: f64) {
        let name = if self.f.save_name.trim().is_empty() { self.project.next_name() } else { self.f.save_name.trim().to_string() };
        if self.project.find(&name).is_some() {
            return;
        }
        let (lat, lon, h) = self.project.coord.to_geo(n, e, z);
        self.project.points.push(crate::model::Point {
            name: name.clone(),
            code: "CALC".into(),
            n, e, z, lat, lon, h,
            antenna_height: 0.0,
            solution: crate::gnss::Solution::None,
            hrms: 0.0, vrms: 0.0, pdop: 0.0, sats: 0,
            time: crate::model::now_string(),
            kind: crate::model::PointKind::Calculated,
        });
        self.project.advance_name(&name);
        self.save();
    }
}

fn combo(ui: &mut egui::Ui, id: &str, names: &[String], sel: &mut String) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if sel.is_empty() { "Select point".to_string() } else { sel.clone() })
        .width(130.0)
        .height(300.0)
        .show_ui(ui, |ui| {
            for n in names {
                ui.selectable_value(sel, n.clone(), n);
            }
        });
}
