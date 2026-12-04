//! Survey tab: Point Survey, Point Stakeout, Line Stakeout (map + bottom card) and settings.

use crate::app::{card, primary, section, App, Screen, SolLimit, GREEN, TEXT};
use crate::geo;
use crate::icons::{BLUE, RED};
use crate::model::PointKind;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke};

const MAP_BG: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xFA);

impl App {
    pub fn survey_screen(&mut self, ctx: &egui::Context, screen: &Screen) {
        egui::TopBottomPanel::bottom("surveycard")
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(14, 10))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xDD, 0xDF, 0xE3))),
            )
            .show(ctx, |ui| {
                // the grab handle of the original's bottom card
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(48.0, 5.0)), 2.5, Color32::from_rgb(0xCC, 0xCC, 0xCC));
                match screen {
                    Screen::PointSurvey => self.card_point_survey(ui),
                    Screen::PointStakeout => self.card_point_stakeout(ui),
                    _ => self.card_line_stakeout(ui),
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(MAP_BG))
            .show(ctx, |ui| self.map_canvas(ui, screen));
    }

    fn live_row(&self, ui: &mut egui::Ui) {
        let (n, e, z) = self.current_grid();
        let d = self.settings.decimals;
        ui.horizontal_wrapped(|ui| {
            for (k, v) in [
                ("N:", format!("{:.*}", d, n)),
                ("E:", format!("{:.*}", d, e)),
                ("Z:", format!("{:.*}", d, z)),
                ("HRMS:", format!("{:.3}", self.recv.hrms)),
                ("VRMS:", format!("{:.3}", self.recv.vrms)),
                ("PDOP:", format!("{:.1}", self.recv.pdop)),
            ] {
                ui.label(RichText::new(k).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
                ui.label(RichText::new(v).monospace().strong());
                ui.add_space(10.0);
            }
        });
    }

    fn code_picker(&mut self, ui: &mut egui::Ui) {
        ui.label("Code");
        ui.add(egui::TextEdit::singleline(&mut self.f.survey_code).desired_width(90.0));
        egui::ComboBox::from_id_salt("svcode").selected_text("▾").width(30.0).show_ui(ui, |ui| {
            for c in &self.project.codes {
                if ui.selectable_label(self.f.survey_code == *c, c).clicked() {
                    self.f.survey_code = c.clone();
                }
            }
        });
    }

    fn card_point_survey(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut self.f.survey_name).desired_width(110.0));
            self.code_picker(ui);
            ui.label("Antenna Height");
            ui.add(egui::TextEdit::singleline(&mut self.f.survey_ant).desired_width(70.0));
        });
        ui.horizontal(|ui| {
            let before = self.f.survey_type;
            ui.radio_value(&mut self.f.survey_type, 0, "point");
            ui.radio_value(&mut self.f.survey_type, 1, "Polyline");
            ui.radio_value(&mut self.f.survey_type, 2, "Polygon");
            if before != self.f.survey_type {
                self.f.current_feature = None;
            }
            if self.f.survey_type > 0 {
                let n = self.f.current_feature.and_then(|i| self.project.features.get(i)).map(|f| f.points.len()).unwrap_or(0);
                ui.label(RichText::new(format!("{n} vertices")).color(Color32::GRAY));
                if ui.button("New line").clicked() {
                    self.f.current_feature = None;
                }
            }
        });
        self.live_row(ui);
        ui.horizontal(|ui| {
            let record = primary(ui, "Survey").on_hover_text("Record the current position (Enter)");
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !ui.ctx().wants_keyboard_input();
            if record.clicked() || enter {
                self.record_point(PointKind::Survey);
            }
            if ui.button("Points").clicked() {
                self.open(Screen::PointLibrary);
            }
            ui.label(RichText::new("Arrow keys move the demo antenna").color(Color32::GRAY).size(12.0));
        });
    }

    fn point_names(&self) -> Vec<String> {
        self.project.points.iter().map(|p| p.name.clone()).collect()
    }

    fn name_combo(ui: &mut egui::Ui, id: &str, names: &[String], sel: &mut String) {
        egui::ComboBox::from_id_salt(id)
            .selected_text(if sel.is_empty() { "Select point".to_string() } else { sel.clone() })
            .width(130.0)
            .height(320.0)
            .show_ui(ui, |ui| {
                for n in names {
                    ui.selectable_value(sel, n.clone(), n);
                }
            });
    }

    fn card_point_stakeout(&mut self, ui: &mut egui::Ui) {
        let names = self.point_names();
        ui.horizontal(|ui| {
            ui.label("Stake point");
            Self::name_combo(ui, "stk", &names, &mut self.f.stake_target);
            if let Some(i) = names.iter().position(|n| *n == self.f.stake_target) {
                if ui.button("◀ Prev").clicked() && i > 0 {
                    self.f.stake_target = names[i - 1].clone();
                }
                if ui.button("Next ▶").clicked() && i + 1 < names.len() {
                    self.f.stake_target = names[i + 1].clone();
                }
            }
            ui.label("Antenna Height");
            ui.add(egui::TextEdit::singleline(&mut self.f.survey_ant).desired_width(70.0));
        });
        let target = self.project.find(&self.f.stake_target).cloned();
        let (n, e, z) = self.current_grid();
        if let Some(t) = target {
            let dn = t.n - n;
            let de = t.e - e;
            let dz = t.z - z;
            let (az, dist) = geo::inverse(n, e, t.n, t.e);
            let arrived = dist <= self.settings.stake_tolerance;
            ui.horizontal_wrapped(|ui| {
                let big = |ui: &mut egui::Ui, k: &str, v: String, col: Color32| {
                    ui.label(RichText::new(k).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
                    ui.label(RichText::new(v).size(20.0).strong().color(col));
                    ui.add_space(14.0);
                };
                let dir_n = if dn >= 0.0 { "North" } else { "South" };
                let dir_e = if de >= 0.0 { "East" } else { "West" };
                big(ui, dir_n, format!("{:.3}", dn.abs()), TEXT);
                big(ui, dir_e, format!("{:.3}", de.abs()), TEXT);
                big(ui, "Distance", format!("{:.3}", dist), if arrived { GREEN } else { TEXT });
                big(ui, if dz >= 0.0 { "Fill" } else { "Cut" }, format!("{:.3}", dz.abs()), if dz >= 0.0 { BLUE } else { RED });
                big(ui, "Azimuth", self.fmt_angle(az), TEXT);
            });
            if arrived {
                ui.label(RichText::new("Arrived: within the stakeout tolerance").color(GREEN).strong());
            }
        } else {
            ui.label(RichText::new("Pick a point to stake from the project's points, or add points first.").color(Color32::GRAY));
        }
        self.live_row(ui);
        ui.horizontal(|ui| {
            if primary(ui, "Record").clicked() {
                let base = format!("{}_S", self.f.stake_target);
                let mut name = base.clone();
                let mut k = 1;
                while self.project.find(&name).is_some() {
                    k += 1;
                    name = format!("{base}{k}");
                }
                let saved_name = std::mem::replace(&mut self.f.survey_name, name);
                let saved_code = std::mem::replace(&mut self.f.survey_code, format!("STAKE {}", self.f.stake_target));
                let saved_type = std::mem::replace(&mut self.f.survey_type, 0);
                let ok = self.record_point(PointKind::Stakeout);
                self.f.survey_code = saved_code;
                self.f.survey_type = saved_type;
                if !ok {
                    self.f.survey_name = saved_name;
                }
            }
            ui.label(RichText::new("Arrow keys move the demo antenna (Shift = slow)").color(Color32::GRAY).size(12.0));
        });
    }

    fn card_line_stakeout(&mut self, ui: &mut egui::Ui) {
        let names = self.point_names();
        ui.horizontal(|ui| {
            ui.label("Start point");
            Self::name_combo(ui, "la", &names, &mut self.f.line_a);
            ui.label("End point");
            Self::name_combo(ui, "lb", &names, &mut self.f.line_b);
            ui.label("Antenna Height");
            ui.add(egui::TextEdit::singleline(&mut self.f.survey_ant).desired_width(70.0));
        });
        let a = self.project.find(&self.f.line_a).cloned();
        let b = self.project.find(&self.f.line_b).cloned();
        let (n, e, z) = self.current_grid();
        match (a, b) {
            (Some(a), Some(b)) if a.name != b.name => {
                let (st, off) = geo::station_offset((a.n, a.e), (b.n, b.e), (n, e));
                let (_, len) = geo::inverse(a.n, a.e, b.n, b.e);
                let t = if len > 0.0 { (st / len).clamp(0.0, 1.0) } else { 0.0 };
                let design_z = a.z + (b.z - a.z) * t;
                let dz = design_z - z;
                ui.horizontal_wrapped(|ui| {
                    let big = |ui: &mut egui::Ui, k: &str, v: String, col: Color32| {
                        ui.label(RichText::new(k).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
                        ui.label(RichText::new(v).size(20.0).strong().color(col));
                        ui.add_space(14.0);
                    };
                    big(ui, "Station", format!("{:.3}", st), TEXT);
                    big(ui, if off >= 0.0 { "Right" } else { "Left" }, format!("{:.3}", off.abs()), if off.abs() <= self.settings.stake_tolerance { GREEN } else { TEXT });
                    big(ui, "To end", format!("{:.3}", len - st), TEXT);
                    big(ui, if dz >= 0.0 { "Fill" } else { "Cut" }, format!("{:.3}", dz.abs()), if dz >= 0.0 { BLUE } else { RED });
                    big(ui, "Line length", format!("{:.3}", len), TEXT);
                });
            }
            _ => {
                ui.label(RichText::new("Pick two different points to define the line.").color(Color32::GRAY));
            }
        }
        self.live_row(ui);
        ui.horizontal(|ui| {
            if primary(ui, "Record").clicked() {
                self.record_point(PointKind::Stakeout);
            }
            ui.label(RichText::new("Arrow keys move the demo antenna (Shift = slow)").color(Color32::GRAY).size(12.0));
        });
    }

    fn map_canvas(&mut self, ui: &mut egui::Ui, screen: &Screen) {
        let rect = ui.max_rect();
        let resp = ui.interact(rect, ui.id().with("map"), Sense::click_and_drag());
        let (cn, ce, _) = self.current_grid();
        if self.map.follow || self.map.center.is_none() {
            self.map.center = Some((cn, ce));
        }
        let (mut vn, mut ve) = self.map.center.unwrap();
        let mut s = self.map.px_per_m;
        if resp.dragged() {
            let d = resp.drag_delta();
            ve -= (d.x / s) as f64;
            vn += (d.y / s) as f64;
            self.map.follow = false;
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                s = (s * (1.0 + scroll * 0.002)).clamp(0.002, 400.0);
            }
        }
        self.map.center = Some((vn, ve));
        self.map.px_per_m = s;
        let c = rect.center();
        let to_px = |n: f64, e: f64| -> Pos2 { pos2(c.x + ((e - ve) as f32) * s, c.y - ((n - vn) as f32) * s) };
        let p = ui.painter_at(rect);

        // grid lines at a round spacing
        let target_px = 90.0;
        let raw = target_px / s;
        let mag = 10f32.powf(raw.log10().floor());
        let step = [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * mag).find(|v| *v >= raw).unwrap_or(10.0 * mag) as f64;
        let gstroke = Stroke::new(1.0_f32, Color32::from_rgb(0xE6, 0xE8, 0xEC));
        let half_w = (rect.width() / 2.0 / s) as f64;
        let half_h = (rect.height() / 2.0 / s) as f64;
        let mut ge = ((ve - half_w) / step).floor() * step;
        while ge <= ve + half_w {
            let x = to_px(vn, ge).x;
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], gstroke);
            ge += step;
        }
        let mut gn = ((vn - half_h) / step).floor() * step;
        while gn <= vn + half_h {
            let y = to_px(gn, ve).y;
            p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], gstroke);
            gn += step;
        }

        // lines and polygons recorded in Polyline / Polygon mode
        for f in &self.project.features {
            let pts: Vec<Pos2> = f.points.iter().filter_map(|n| self.project.find(n)).map(|q| to_px(q.n, q.e)).collect();
            if pts.len() >= 2 {
                if f.closed && pts.len() >= 3 {
                    p.add(Shape::closed_line(pts, Stroke::new(2.0_f32, Color32::from_rgb(0x1E, 0x8E, 0x3E))));
                } else {
                    p.add(Shape::line(pts, Stroke::new(2.0_f32, Color32::from_rgb(0x1E, 0x8E, 0x3E))));
                }
            }
        }
        // stakeout line
        if *screen == Screen::LineStakeout {
            if let (Some(a), Some(b)) = (self.project.find(&self.f.line_a), self.project.find(&self.f.line_b)) {
                p.line_segment([to_px(a.n, a.e), to_px(b.n, b.e)], Stroke::new(3.0_f32, RED));
                let (st, _) = geo::station_offset((a.n, a.e), (b.n, b.e), (cn, ce));
                let (_, len) = geo::inverse(a.n, a.e, b.n, b.e);
                if len > 0.0 {
                    let foot = (a.n + (b.n - a.n) * st / len, a.e + (b.e - a.e) * st / len);
                    p.line_segment([to_px(cn, ce), to_px(foot.0, foot.1)], Stroke::new(1.5_f32, Color32::from_rgb(0xF5, 0xA6, 0x23)));
                }
            }
        }
        // points
        for q in &self.project.points {
            let pp = to_px(q.n, q.e);
            if !rect.expand(40.0).contains(pp) {
                continue;
            }
            let col = match q.kind {
                PointKind::Survey => BLUE,
                PointKind::Stakeout => Color32::from_rgb(0x1E, 0x8E, 0x3E),
                _ => Color32::from_rgb(0x6A, 0x3D, 0xC8),
            };
            let tri = vec![pp + vec2(0.0, -6.0), pp + vec2(5.5, 4.0), pp + vec2(-5.5, 4.0)];
            p.add(Shape::convex_polygon(tri, col, Stroke::NONE));
            if self.settings.show_names {
                p.text(pp + vec2(7.0, -7.0), Align2::LEFT_BOTTOM, &q.name, FontId::proportional(12.0), Color32::from_rgb(0x30, 0x30, 0x30));
            }
        }
        // stake target
        if *screen == Screen::PointStakeout {
            if let Some(t) = self.project.find(&self.f.stake_target) {
                let tp = to_px(t.n, t.e);
                p.circle_stroke(tp, 10.0, Stroke::new(2.0_f32, RED));
                p.line_segment([tp - vec2(14.0, 0.0), tp + vec2(14.0, 0.0)], Stroke::new(1.5_f32, RED));
                p.line_segment([tp - vec2(0.0, 14.0), tp + vec2(0.0, 14.0)], Stroke::new(1.5_f32, RED));
                let cp = to_px(cn, ce);
                p.add(Shape::dashed_line(&[cp, tp], Stroke::new(1.5_f32, RED), 6.0, 4.0));
                // tolerance ring
                let tol_px = (self.settings.stake_tolerance as f32 * s).max(2.0);
                p.circle_stroke(tp, tol_px, Stroke::new(1.0_f32, GREEN));
            }
        }
        // current position: the original's location marker (accuracy ring + dot)
        let cp = to_px(cn, ce);
        let acc = (self.recv.hrms as f32 * s).clamp(8.0, 200.0);
        p.circle_filled(cp, acc, Color32::from_rgba_unmultiplied(0x2E, 0x6C, 0xF6, 40));
        p.circle_filled(cp, 8.0, Color32::WHITE);
        p.circle_filled(cp, 6.0, if self.recv.connected { RED } else { Color32::GRAY });

        // north arrow
        let na = pos2(rect.right() - 30.0, rect.top() + 36.0);
        p.add(Shape::convex_polygon(vec![na + vec2(0.0, -16.0), na + vec2(8.0, 10.0), na + vec2(0.0, 5.0), na + vec2(-8.0, 10.0)], Color32::from_rgb(0x44, 0x44, 0x44), Stroke::NONE));
        p.text(na + vec2(0.0, -26.0), Align2::CENTER_CENTER, "N", FontId::proportional(13.0), Color32::from_rgb(0x44, 0x44, 0x44));
        // scale bar
        let bar_px = (step as f32) * s;
        let sb = pos2(rect.left() + 70.0, rect.bottom() - 18.0);
        let st = Stroke::new(2.0_f32, Color32::from_rgb(0x44, 0x44, 0x44));
        p.line_segment([sb, sb + vec2(bar_px, 0.0)], st);
        p.line_segment([sb, sb + vec2(0.0, -6.0)], st);
        p.line_segment([sb + vec2(bar_px, 0.0), sb + vec2(bar_px, -6.0)], st);
        let label = if step >= 1000.0 { format!("{} km", step / 1000.0) } else if step >= 1.0 { format!("{} m", step) } else { format!("{} cm", step * 100.0) };
        p.text(sb + vec2(bar_px / 2.0, -10.0), Align2::CENTER_BOTTOM, label, FontId::proportional(12.0), Color32::from_rgb(0x44, 0x44, 0x44));
        if !self.recv.connected {
            p.text(rect.center_top() + vec2(0.0, 24.0), Align2::CENTER_CENTER, "No device connected — open Device › Communication", FontId::proportional(15.0), RED);
        }

        // left tool column (the original's GeoToolMenu)
        let tools = ["+", "−", "◎", "⛶"];
        let mut y = rect.top() + 12.0;
        for (i, t) in tools.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.left() + 10.0, y), vec2(40.0, 40.0));
            let resp = ui.interact(r, ui.id().with(("tool", i)), Sense::click());
            p.rect_filled(r, 6.0, if resp.hovered() { Color32::from_rgb(0xEE, 0xF3, 0xFE) } else { Color32::WHITE });
            p.rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(0xCF, 0xD3, 0xD9)), egui::StrokeKind::Inside);
            let active = i == 2 && self.map.follow;
            p.text(r.center(), Align2::CENTER_CENTER, *t, FontId::proportional(20.0), if active { BLUE } else { Color32::from_rgb(0x44, 0x44, 0x44) });
            if resp.clicked() {
                match i {
                    0 => self.map.px_per_m = (self.map.px_per_m * 1.6).min(400.0),
                    1 => self.map.px_per_m = (self.map.px_per_m / 1.6).max(0.002),
                    2 => self.map.follow = true,
                    _ => self.zoom_extent(rect),
                }
            }
            y += 48.0;
        }
    }

    fn zoom_extent(&mut self, rect: Rect) {
        let (cn, ce, _) = self.current_grid();
        let mut pts: Vec<(f64, f64)> = self.project.points.iter().map(|p| (p.n, p.e)).collect();
        pts.push((cn, ce));
        let (mut n0, mut n1, mut e0, mut e1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (n, e) in pts {
            n0 = n0.min(n);
            n1 = n1.max(n);
            e0 = e0.min(e);
            e1 = e1.max(e);
        }
        let span_n = (n1 - n0).max(5.0);
        let span_e = (e1 - e0).max(5.0);
        let s = ((rect.width() as f64 * 0.8) / span_e).min((rect.height() as f64 * 0.8) / span_n);
        self.map.px_per_m = (s as f32).clamp(0.002, 400.0);
        self.map.center = Some(((n0 + n1) / 2.0, (e0 + e1) / 2.0));
        self.map.follow = false;
    }

    pub fn ui_survey_settings(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            section(ui, "Record limits");
            egui::Grid::new("ss").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Solution limit");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.settings.sol_limit, SolLimit::FixedOnly, "Fixed");
                    ui.radio_value(&mut self.settings.sol_limit, SolLimit::FloatUp, "Float");
                    ui.radio_value(&mut self.settings.sol_limit, SolLimit::Any, "Any");
                });
                ui.end_row();
                ui.label("HRMS limit (m)");
                ui.add(egui::DragValue::new(&mut self.settings.hrms_limit).speed(0.005).range(0.001..=100.0).max_decimals(3));
                ui.end_row();
                ui.label("VRMS limit (m)");
                ui.add(egui::DragValue::new(&mut self.settings.vrms_limit).speed(0.005).range(0.001..=100.0).max_decimals(3));
                ui.end_row();
                ui.label("PDOP limit");
                ui.add(egui::DragValue::new(&mut self.settings.pdop_limit).speed(0.1).range(1.0..=99.0).max_decimals(1));
                ui.end_row();
            });
            section(ui, "Stakeout");
            egui::Grid::new("ss2").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Stakeout tolerance (m)");
                ui.add(egui::DragValue::new(&mut self.settings.stake_tolerance).speed(0.005).range(0.001..=10.0).max_decimals(3));
                ui.end_row();
            });
            section(ui, "Point name");
            egui::Grid::new("ss3").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Prefix");
                ui.add(egui::TextEdit::singleline(&mut self.project.point_prefix).desired_width(100.0));
                ui.end_row();
                ui.label("Next number");
                ui.add(egui::DragValue::new(&mut self.project.next_index).range(0..=999999));
                ui.end_row();
            });
        });
        ui.add_space(8.0);
        if primary(ui, "Save").clicked() {
            self.f.survey_name = self.project.next_name();
            self.save();
            self.toast("Saved");
        }
    }
}
