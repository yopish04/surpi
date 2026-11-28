//! Drafter console: rovers live, measured points, stakeout design, files and accounts.

use crate::app::{card, danger, parse, primary, section, App, GREEN};
use crate::gnss::Solution;
use crate::icons::{BLUE, RED};
use crate::model::{self, Point, PointKind};
use crate::server::{self, b64_encode, features, helmert_fit, job_coord_system, poly_area, poly_length, raw_ne, solution_label, vertical_fit, Tag};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Sense, Shape, Stroke};
use serde_json::{json, Value};

const VIEWS: [&str; 6] = ["Pantau Live", "Pekerjaan", "Titik Ukur", "Desain Stakeout", "File", "Akun & Koneksi"];
const ORANGE: Color32 = Color32::from_rgb(0xE6, 0x7E, 0x00);
const MUTED: Color32 = Color32::from_rgb(0x70, 0x74, 0x7A);

const GEOID_SOURCES: [&str; 4] = ["EGM96 bawaan (Indonesia)", "File geoid pekerjaan", "MSL dari receiver", "Tinggi elipsoid"];
const GEOID_MODES: [&str; 3] = ["Bilinear", "Quadratic", "Bi Cubic Spline"];

fn is_geoid_file(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".ggf") || l.ends_with(".gtx") || l.ends_with(".txt") || l.ends_with(".asc") || l.ends_with(".csv")
}

const TM3_ZONES: [&str; 16] = [
    "46.2", "47.1", "47.2", "48.1", "48.2", "49.1", "49.2", "50.1", "50.2", "51.1", "51.2", "52.1", "52.2", "53.1", "53.2",
    "54.1",
];

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}

fn f3(x: f64) -> String {
    if x.is_nan() { "-".into() } else { format!("{:.3}", x) }
}

fn f1(x: f64) -> String {
    if x.is_nan() { "-".into() } else { format!("{:.1}", x) }
}

fn sol_color(q: i64) -> Color32 {
    match q {
        4 => GREEN,
        5 => ORANGE,
        _ => RED,
    }
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn mime_for(path: &str) -> &'static str {
    let l = path.to_lowercase();
    if l.ends_with(".pdf") { "application/pdf" }
    else if l.ends_with(".dxf") { "image/vnd.dxf" }
    else if l.ends_with(".dwg") { "image/vnd.dwg" }
    else if l.ends_with(".csv") { "text/csv" }
    else if l.ends_with(".txt") { "text/plain" }
    else if l.ends_with(".kml") { "application/vnd.google-earth.kml+xml" }
    else if l.ends_with(".png") { "image/png" }
    else if l.ends_with(".jpg") || l.ends_with(".jpeg") { "image/jpeg" }
    else if l.ends_with(".xlsx") { "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" }
    else { "application/octet-stream" }
}

/// Lines of Name,N,E[,Z[,Code]] (comma, semicolon, tab or space separated); header lines are skipped.
pub fn parse_design_text(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split([',', ';', '\t', ' ']).map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
        if parts.len() < 3 {
            continue;
        }
        let (Some(n), Some(e)) = (parse(parts[1]), parse(parts[2])) else { continue };
        let z = parts.get(3).and_then(|x| parse(x));
        let code = parts.get(4).map(|x| x.to_string()).unwrap_or_default();
        out.push(json!({ "name": parts[0], "n": n, "e": e, "z": z, "code": code }));
    }
    out
}

impl App {
    pub fn ui_server(&mut self, ui: &mut egui::Ui) {
        if !self.srv.connected() {
            self.srv.view = 5;
        }
        ui.horizontal(|ui| {
            for (i, v) in VIEWS.iter().enumerate() {
                let enabled = self.srv.connected() || i == 5;
                ui.add_enabled_ui(enabled, |ui| {
                    ui.selectable_value(&mut self.srv.view, i, RichText::new(*v).size(16.0));
                });
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.srv.status).color(MUTED));
            if self.srv.connected() {
                ui.label(RichText::new(format!("·  Pekerjaan: {}", self.srv.job_name())).color(MUTED));
            }
            if self.srv.busy > 0 {
                ui.spinner();
            }
        });
        ui.add_space(6.0);
        match self.srv.view {
            0 => self.srv_live(ui),
            1 => self.srv_jobs(ui),
            2 => self.srv_points(ui),
            3 => self.srv_design(ui),
            4 => self.srv_files(ui),
            _ => self.srv_accounts(ui),
        }
    }

    // ---------------- live ----------------
    fn srv_live(&mut self, ui: &mut egui::Ui) {
        let rovers = self.srv.rovers.clone();
        card(ui, |ui| {
            section(ui, "Rover (diperbarui tiap 3 detik)");
            if rovers.is_empty() {
                ui.label(RichText::new("Belum ada rover yang mengirim posisi di pekerjaan ini.").color(MUTED));
                return;
            }
            egui::Grid::new("rovers").striped(true).num_columns(11).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Rover", "Status", "Solusi", "Sat", "HRMS", "VRMS", "PDOP", "Age", "Baterai", "N / E / Z", "Receiver"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for r in &rovers {
                    let ago = r["seconds_ago"].as_i64().unwrap_or(9999);
                    let q = r["solution"].as_i64().unwrap_or(0);
                    ui.label(RichText::new(s(r, "rover")).strong());
                    if ago < 15 {
                        ui.label(RichText::new("Online").color(GREEN));
                    } else {
                        ui.label(RichText::new(format!("Offline {} mnt", ago / 60)).color(MUTED));
                    }
                    ui.label(RichText::new(solution_label(q)).color(sol_color(q)).strong());
                    ui.label(r["sats"].as_i64().map(|x| x.to_string()).unwrap_or("-".into()));
                    ui.label(f3(num(r, "hrms")));
                    ui.label(f3(num(r, "vrms")));
                    ui.label(f1(num(r, "pdop")));
                    ui.label(f1(num(r, "age")));
                    ui.label(r["battery"].as_i64().filter(|b| *b >= 0).map(|b| format!("{b}%")).unwrap_or("-".into()));
                    ui.monospace(format!("{} / {} / {}", f3(num(r, "n")), f3(num(r, "e")), f3(num(r, "z"))));
                    ui.label(s(r, "receiver"));
                    ui.end_row();
                }
            });
        });
        ui.add_space(8.0);
        self.srv_map(ui, &rovers);
    }

    fn srv_map(&mut self, ui: &mut egui::Ui, rovers: &[Value]) {
        let h = 460.0_f32.min(ui.available_height().max(300.0));
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, Color32::WHITE);
        p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(0xE2, 0xE4, 0xE8)), egui::StrokeKind::Inside);
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for r in rovers {
            if let (Some(n), Some(e)) = (r["n"].as_f64(), r["e"].as_f64()) {
                pts.push((n, e));
            }
        }
        for d in self.srv.design.iter() {
            if let (Some(n), Some(e)) = (d["n"].as_f64(), d["e"].as_f64()) {
                pts.push((n, e));
            }
        }
        for q in self.srv.points.iter().rev().take(3000) {
            if let (Some(n), Some(e)) = (q["n"].as_f64(), q["e"].as_f64()) {
                pts.push((n, e));
            }
        }
        if pts.is_empty() {
            p.text(rect.center(), Align2::CENTER_CENTER, "Belum ada posisi rover, titik ukur, atau desain", FontId::proportional(15.0), Color32::GRAY);
            return;
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.srv.map_zoom = (self.srv.map_zoom * (1.0 + scroll * 0.002)).clamp(0.05, 500.0);
            }
        }
        if resp.double_clicked() {
            self.srv.map_zoom = 1.0;
        }
        let (mut n0, mut n1, mut e0, mut e1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (n, e) in &pts {
            n0 = n0.min(*n);
            n1 = n1.max(*n);
            e0 = e0.min(*e);
            e1 = e1.max(*e);
        }
        let span = (n1 - n0).max(e1 - e0).max(10.0) * 1.15;
        let sc = (rect.width().min(rect.height()) as f64 / span) * self.srv.map_zoom as f64;
        let (cn, ce) = ((n0 + n1) / 2.0, (e0 + e1) / 2.0);
        let c = rect.center();
        let to_px = |n: f64, e: f64| pos2(c.x + ((e - ce) * sc) as f32, c.y - ((n - cn) * sc) as f32);
        let small = FontId::proportional(11.0);

        // design lines
        for l in self.srv.lines.iter() {
            let line: Vec<egui::Pos2> = l["vertices"]
                .as_array()
                .map(|vs| vs.iter().filter_map(|v| Some(to_px(v[0].as_f64()?, v[1].as_f64()?))).collect())
                .unwrap_or_default();
            if line.len() >= 2 {
                if let Some(first) = line.first().copied() {
                    p.text(first + vec2(4.0, -4.0), Align2::LEFT_BOTTOM, s(l, "name"), small.clone(), BLUE);
                }
                p.add(Shape::line(line, Stroke::new(2.0_f32, BLUE)));
            }
        }
        // design points: blue crosses
        for d in self.srv.design.iter() {
            if let (Some(n), Some(e)) = (d["n"].as_f64(), d["e"].as_f64()) {
                let q = to_px(n, e);
                let st = Stroke::new(1.5_f32, BLUE);
                p.line_segment([q - vec2(5.0, 0.0), q + vec2(5.0, 0.0)], st);
                p.line_segment([q - vec2(0.0, 5.0), q + vec2(0.0, 5.0)], st);
                if sc > 0.5 {
                    p.text(q + vec2(6.0, 0.0), Align2::LEFT_CENTER, s(d, "name"), small.clone(), BLUE);
                }
            }
        }
        // lines and polygons measured by the rovers
        for (_, name, geom, v) in features(&self.srv.points) {
            let px: Vec<egui::Pos2> = v.iter().map(|(n, e)| to_px(*n, *e)).collect();
            if px.len() < 2 {
                continue;
            }
            let col = Color32::from_rgb(0x2F, 0x6B, 0xD8);
            if geom == "polygon" && px.len() > 2 {
                let mut closed = px.clone();
                closed.push(px[0]);
                // light fill drawn as a fan of triangles from the first vertex (fine for building outlines)
                let mut mesh = egui::Mesh::default();
                for q in &px {
                    mesh.colored_vertex(*q, Color32::from_rgba_unmultiplied(0x2F, 0x6B, 0xD8, 40));
                }
                for i in 1..px.len() as u32 - 1 {
                    mesh.add_triangle(0, i, i + 1);
                }
                p.add(Shape::mesh(mesh));
                p.add(Shape::line(closed, Stroke::new(2.0_f32, col)));
            } else {
                p.add(Shape::line(px.clone(), Stroke::new(2.0_f32, col)));
            }
            p.text(px[0] + vec2(4.0, -6.0), Align2::LEFT_BOTTOM, name, small.clone(), col);
        }
        // measured points: dark dots (stakeout results green)
        for q in self.srv.points.iter().rev().take(3000) {
            if let (Some(n), Some(e)) = (q["n"].as_f64(), q["e"].as_f64()) {
                let col = if s(q, "kind") == "stakeout" { GREEN } else { Color32::from_rgb(0x44, 0x44, 0x44) };
                p.circle_filled(to_px(n, e), 2.5, col);
            }
        }
        // rovers
        for r in rovers {
            if let (Some(n), Some(e)) = (r["n"].as_f64(), r["e"].as_f64()) {
                let q = to_px(n, e);
                let online = r["seconds_ago"].as_i64().unwrap_or(9999) < 15;
                let col = if online { sol_color(r["solution"].as_i64().unwrap_or(0)) } else { Color32::GRAY };
                p.circle_filled(q, 8.0, col);
                p.circle_stroke(q, 8.0, Stroke::new(2.0_f32, Color32::WHITE));
                p.text(q + vec2(11.0, 0.0), Align2::LEFT_CENTER, s(r, "rover"), FontId::proportional(13.0), Color32::from_rgb(0x22, 0x22, 0x22));
            }
        }
        // scale bar
        let target = 100.0 / sc;
        let mag = 10f64.powf(target.log10().floor());
        let step = [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * mag).find(|v| *v >= target).unwrap_or(10.0 * mag);
        let bar = (step * sc) as f32;
        let sb = pos2(rect.left() + 16.0, rect.bottom() - 16.0);
        let st = Stroke::new(2.0_f32, Color32::from_rgb(0x33, 0x33, 0x33));
        p.line_segment([sb, sb + vec2(bar, 0.0)], st);
        p.text(sb + vec2(bar / 2.0, -4.0), Align2::CENTER_BOTTOM, format!("{} m", step), small.clone(), Color32::from_rgb(0x33, 0x33, 0x33));
        p.text(rect.right_top() + vec2(-10.0, 10.0), Align2::RIGHT_TOP, "Gulir = zoom · klik dua kali = reset", small, MUTED);
    }

    // ---------------- jobs ----------------
    fn job_coord_json(&self) -> Value {
        let mut v = self.job_grid_json();
        let mode = ["bilinear", "quadratic", "bicubic"][self.srv.job_geoid_mode.min(2)];
        v["geoid"] = match self.srv.job_geoid_src {
            1 => json!({ "source": "file", "file_id": self.srv.job_geoid_file_id, "file_name": self.srv.job_geoid_file_name, "mode": mode }),
            2 => json!({ "source": "receiver" }),
            3 => json!({ "source": "ellipsoid" }),
            _ => json!({ "source": "builtin", "mode": mode }),
        };
        if let Some(vert) = &self.srv.job_vertical {
            v["vertical"] = vert.clone();
        }
        if let Some(h) = &self.srv.job_horizontal {
            v["horizontal"] = h.clone();
        }
        let codes: Vec<Value> = self
            .srv
            .code_rows
            .iter()
            .filter(|c| !c.0.trim().is_empty())
            .map(|c| {
                let geom = ["point", "line", "polygon"][c.2.min(2)];
                json!({ "code": c.0.trim(), "desc": c.1.trim(), "geom": geom })
            })
            .collect();
        if !codes.is_empty() {
            v["codes"] = Value::Array(codes);
        }
        v
    }

    fn job_grid_json(&self) -> Value {
        match self.srv.job_cs_type {
            0 => json!({ "type": "tm3", "zone": self.srv.job_tm3_zone }),
            1 => json!({ "type": "utm", "zone": self.srv.job_utm_zone, "south": self.srv.job_utm_south }),
            _ => json!({
                "type": "custom", "name": "Custom TM",
                "cm": parse(&self.srv.job_cm).unwrap_or(0.0),
                "k": parse(&self.srv.job_k).unwrap_or(1.0),
                "fe": parse(&self.srv.job_fe).unwrap_or(500000.0),
                "fn": parse(&self.srv.job_fn).unwrap_or(0.0),
            }),
        }
    }

    fn srv_jobs(&mut self, ui: &mut egui::Ui) {
        let jobs = self.srv.jobs.clone();
        let mut pick: Option<String> = None;
        let mut edit: Option<Value> = None;
        let mut delete: Option<String> = None;
        card(ui, |ui| {
            section(ui, "Daftar pekerjaan");
            if jobs.is_empty() {
                ui.label(RichText::new("Belum ada pekerjaan. Buat di bawah.").color(MUTED));
            }
            egui::Grid::new("jobs").striped(true).num_columns(7).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["Nama", "Sistem koordinat", "Titik ukur", "Desain", "Aktif", "", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for j in &jobs {
                    let id = s(j, "id");
                    let current = id == self.srv.cfg.job;
                    ui.label(if current { RichText::new(format!("{}  (dipilih)", s(j, "name"))).strong().color(BLUE) } else { RichText::new(s(j, "name")) });
                    ui.label(job_coord_system(&j["coord"]).map(|c| c.name).unwrap_or("-".into()));
                    ui.label(j["points"].as_i64().unwrap_or(0).to_string());
                    ui.label(j["design_points"].as_i64().unwrap_or(0).to_string());
                    ui.label(if j["active"].as_bool().unwrap_or(true) { "Ya" } else { "Tidak" });
                    ui.horizontal(|ui| {
                        if ui.small_button("Pilih").clicked() {
                            pick = Some(id.clone());
                        }
                        if ui.small_button("Ubah").clicked() {
                            edit = Some(j.clone());
                        }
                    });
                    if self.srv.allow_delete && ui.small_button("Hapus").clicked() {
                        delete = Some(id.clone());
                    } else if !self.srv.allow_delete {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            ui.checkbox(&mut self.srv.allow_delete, "Izinkan tombol hapus (pekerjaan beserta semua titiknya)");
        });
        if let Some(id) = pick {
            self.srv.select_job(&id);
        }
        if let Some(j) = edit {
            self.srv.job_edit_id = Some(s(&j, "id"));
            self.srv.job_name = s(&j, "name");
            self.srv.job_desc = s(&j, "description");
            self.srv.job_active = j["active"].as_bool().unwrap_or(true);
            let c = &j["coord"];
            let g = &c["geoid"];
            self.srv.job_geoid_src = match g["source"].as_str().unwrap_or("builtin") {
                "file" => 1,
                "receiver" => 2,
                "ellipsoid" => 3,
                _ => 0,
            };
            self.srv.job_geoid_file_id = s(g, "file_id");
            self.srv.job_geoid_file_name = s(g, "file_name");
            self.srv.job_geoid_mode = match g["mode"].as_str().unwrap_or("bicubic") {
                "bilinear" => 0,
                "quadratic" => 1,
                _ => 2,
            };
            self.srv.job_vertical = if c["vertical"].is_object() { Some(c["vertical"].clone()) } else { None };
            // the benchmark table comes back with the job
            let bms: Vec<String> = c["vertical"]["benchmarks"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
            let known: Vec<f64> = c["vertical"]["known"].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default();
            self.srv.bm_rows = bms.iter().enumerate().map(|(i, b)| (b.clone(), known.get(i).filter(|k| k.is_finite()).map(|k| format!("{:.4}", k)).unwrap_or_default())).collect();
            if self.srv.bm_rows.is_empty() {
                self.srv.bm_rows.push((String::new(), String::new()));
            }
            self.srv.job_horizontal = if c["horizontal"].is_object() { Some(c["horizontal"].clone()) } else { None };
            self.srv.code_rows = c["codes"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|q| (s(q, "code"), s(q, "desc"), match q["geom"].as_str().unwrap_or("point") { "line" => 1, "polygon" => 2, _ => 0 }))
                        .collect()
                })
                .unwrap_or_default();
            self.srv.cal_fix_scale = c["horizontal"]["fix_scale"].as_bool().unwrap_or(false);
            self.srv.cal_rows = c["horizontal"]["points"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|q| (s(q, "measured"), q["N"].as_f64().map(|x| format!("{:.4}", x)).unwrap_or_default(), q["E"].as_f64().map(|x| format!("{:.4}", x)).unwrap_or_default()))
                        .collect()
                })
                .unwrap_or_default();
            if self.srv.cal_rows.is_empty() {
                self.srv.cal_rows.push((String::new(), String::new(), String::new()));
            }
            if let Some(v) = self.srv.job_vertical.as_mut() {
                // residual list was saved for filled rows only; line it up with the rebuilt table
                let r: Vec<Value> = v["residuals"].as_array().cloned().unwrap_or_default().into_iter().filter(|x| !x.is_null()).collect();
                v["residuals"] = Value::Array(r);
            }
            match c["type"].as_str().unwrap_or("") {
                "tm3" => {
                    self.srv.job_cs_type = 0;
                    self.srv.job_tm3_zone = s(c, "zone");
                }
                "utm" => {
                    self.srv.job_cs_type = 1;
                    self.srv.job_utm_zone = c["zone"].as_u64().unwrap_or(48) as u32;
                    self.srv.job_utm_south = c["south"].as_bool().unwrap_or(true);
                }
                _ => {
                    self.srv.job_cs_type = 2;
                    self.srv.job_cm = c["cm"].as_f64().map(|x| x.to_string()).unwrap_or_default();
                    self.srv.job_k = c["k"].as_f64().map(|x| x.to_string()).unwrap_or("1".into());
                    self.srv.job_fe = c["fe"].as_f64().map(|x| x.to_string()).unwrap_or("500000".into());
                    self.srv.job_fn = c["fn"].as_f64().map(|x| x.to_string()).unwrap_or("0".into());
                }
            }
        }
        if let Some(id) = delete {
            self.srv.call(Tag::Done("Pekerjaan dihapus".into()), "admin_delete_job", json!({ "p_id": id }));
            if self.srv.cfg.job == id {
                self.srv.cfg.job.clear();
            }
        }
        ui.add_space(10.0);
        card(ui, |ui| {
            section(ui, if self.srv.job_edit_id.is_some() { "Ubah pekerjaan" } else { "Pekerjaan baru" });
            egui::Grid::new("jobform").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Nama");
                ui.add(egui::TextEdit::singleline(&mut self.srv.job_name).desired_width(320.0));
                ui.end_row();
                ui.label("Keterangan");
                ui.add(egui::TextEdit::singleline(&mut self.srv.job_desc).desired_width(320.0));
                ui.end_row();
                ui.label("Sistem koordinat");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.srv.job_cs_type, 0, "TM-3 BPN");
                    ui.radio_value(&mut self.srv.job_cs_type, 1, "UTM");
                    ui.radio_value(&mut self.srv.job_cs_type, 2, "TM lain");
                });
                ui.end_row();
                match self.srv.job_cs_type {
                    0 => {
                        ui.label("Zona TM-3");
                        egui::ComboBox::from_id_salt("tm3z").selected_text(self.srv.job_tm3_zone.clone()).show_ui(ui, |ui| {
                            for z in TM3_ZONES {
                                ui.selectable_value(&mut self.srv.job_tm3_zone, z.to_string(), z);
                            }
                        });
                        ui.end_row();
                    }
                    1 => {
                        ui.label("Zona UTM");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.srv.job_utm_zone).range(1..=60));
                            ui.checkbox(&mut self.srv.job_utm_south, "Belahan selatan");
                        });
                        ui.end_row();
                    }
                    _ => {
                        ui.label("Meridian tengah (°)");
                        ui.add(egui::TextEdit::singleline(&mut self.srv.job_cm).desired_width(120.0));
                        ui.end_row();
                        ui.label("Faktor skala");
                        ui.add(egui::TextEdit::singleline(&mut self.srv.job_k).desired_width(120.0));
                        ui.end_row();
                        ui.label("False easting (m)");
                        ui.add(egui::TextEdit::singleline(&mut self.srv.job_fe).desired_width(120.0));
                        ui.end_row();
                        ui.label("False northing (m)");
                        ui.add(egui::TextEdit::singleline(&mut self.srv.job_fn).desired_width(120.0));
                        ui.end_row();
                    }
                }
                ui.label("Aktif");
                ui.checkbox(&mut self.srv.job_active, "Terlihat oleh rover");
                ui.end_row();
            });
            ui.label(RichText::new("Semua rover di pekerjaan ini menghitung N/E dengan sistem koordinat ini (datum WGS84/SRGI2013 dari CORS).").color(MUTED).size(13.0));
        });
        ui.add_space(8.0);
        self.srv_job_heights(ui);
        ui.add_space(8.0);
        self.srv_job_horizontal(ui);
        ui.add_space(8.0);
        self.srv_job_codes(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary(ui, "Simpan pekerjaan").clicked() {
                if self.srv.job_name.trim().is_empty() {
                    self.toast("Nama pekerjaan kosong");
                } else {
                    let coord = self.job_coord_json();
                    let id = self.srv.job_edit_id.clone();
                    let (name, desc, active) = (self.srv.job_name.trim().to_string(), self.srv.job_desc.clone(), self.srv.job_active);
                    self.srv.call(
                        Tag::JobSaved,
                        "admin_save_job",
                        json!({ "p_id": id, "p_name": name, "p_description": desc, "p_coord": coord, "p_active": active }),
                    );
                }
            }
            if self.srv.job_edit_id.is_some() && ui.button("Batal ubah").clicked() {
                self.srv.job_edit_id = None;
                self.srv.job_name.clear();
                self.srv.job_desc.clear();
                self.srv.job_vertical = None;
                self.srv.bm_rows = vec![(String::new(), String::new())];
                self.srv.job_horizontal = None;
                self.srv.cal_rows = vec![(String::new(), String::new(), String::new())];
                self.srv.code_rows.clear();
            }
        });
    }

    /// Geoid and benchmark calibration of the job being edited (applies to every rover).
    fn srv_job_heights(&mut self, ui: &mut egui::Ui) {
        let geoid_files: Vec<Value> = self.srv.files.iter().filter(|f| is_geoid_file(&s(f, "file_name"))).cloned().collect();
        card(ui, |ui| {
            section(ui, "Tinggi & geoid (dipakai semua rover di pekerjaan ini)");
            egui::Grid::new("geoidform").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Sumber tinggi");
                ui.vertical(|ui| {
                    for (i, label) in GEOID_SOURCES.iter().enumerate() {
                        ui.radio_value(&mut self.srv.job_geoid_src, i, *label);
                    }
                });
                ui.end_row();
                if self.srv.job_geoid_src == 1 {
                    ui.label("File geoid");
                    let shown = if self.srv.job_geoid_file_name.is_empty() { "Pilih file…".to_string() } else { self.srv.job_geoid_file_name.clone() };
                    egui::ComboBox::from_id_salt("geoidfile").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                        for f in &geoid_files {
                            let name = s(f, "file_name");
                            if ui.selectable_label(self.srv.job_geoid_file_name == name, format!("{}  ({} KB)", name, f["size"].as_i64().unwrap_or(0) / 1024)).clicked() {
                                self.srv.job_geoid_file_name = name;
                                self.srv.job_geoid_file_id = s(f, "id");
                            }
                        }
                    });
                    ui.end_row();
                }
                if self.srv.job_geoid_src <= 1 {
                    ui.label("Mode interpolasi");
                    egui::ComboBox::from_id_salt("geoidmode").selected_text(GEOID_MODES[self.srv.job_geoid_mode.min(2)]).show_ui(ui, |ui| {
                        for (i, m) in GEOID_MODES.iter().enumerate() {
                            ui.selectable_value(&mut self.srv.job_geoid_mode, i, *m);
                        }
                    });
                    ui.end_row();
                }
            });
            if self.srv.job_geoid_src == 1 {
                ui.label(RichText::new(if geoid_files.is_empty() {
                    "Belum ada file geoid di pekerjaan terpilih. Unggah .ggf / .gtx / .txt lewat tab File (mis. INAGeoid2020 dari BIG, EGM2008, atau EGM96.ggf dari SurPad)."
                } else {
                    "Rover mengunduh file ini sendiri saat memilih pekerjaan."
                }).color(MUTED).size(13.0));
            }
        });
        ui.add_space(8.0);
        // benchmark calibration
        let mut remove: Option<usize> = None;
        let mut compute = false;
        let rows_measured: Vec<Option<(f64, f64, f64, String)>> = self
            .srv
            .bm_rows
            .iter()
            .map(|(name, _)| {
                let nm = name.trim();
                if nm.is_empty() {
                    return None;
                }
                self.srv.points.iter().rev().find(|p| s(p, "name") == nm).map(|p| {
                    let z = p["z_raw"].as_f64().unwrap_or(num(p, "z"));
                    let (n, e) = raw_ne(p);
                    (n, e, z, s(p, "rover"))
                })
            })
            .collect();
        let residuals: Vec<f64> = self
            .srv
            .job_vertical
            .as_ref()
            .and_then(|v| v["residuals"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|r| r.as_f64().unwrap_or(f64::NAN))
            .collect();
        card(ui, |ui| {
            section(ui, "Kalibrasi tinggi ke BM lokal (opsional)");
            ui.label(RichText::new("Rover mengukur BM dengan nama yang sama seperti di sini. Masukkan tinggi resmi BM; 1–2 BM memberi pergeseran tetap, 3 BM atau lebih juga kemiringan Utara/Timur.").color(MUTED).size(13.0));
            egui::Grid::new("bmrows").striped(true).num_columns(6).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Nama titik BM (diukur rover)", "Tinggi resmi BM (m)", "Tinggi GNSS + geoid", "Rover", "Residu", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, row) in self.srv.bm_rows.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut row.0).desired_width(160.0).hint_text("BM01"));
                    ui.add(egui::TextEdit::singleline(&mut row.1).desired_width(110.0).hint_text("12.345"));
                    match rows_measured.get(i).cloned().flatten() {
                        Some((_, _, z, rover)) => {
                            ui.monospace(f3(z));
                            ui.label(rover);
                        }
                        None => {
                            ui.label(RichText::new(if row.0.trim().is_empty() { "" } else { "belum diukur" }).color(MUTED));
                            ui.label("");
                        }
                    }
                    match residuals.get(i) {
                        Some(r) if r.is_finite() => {
                            let col = if r.abs() <= 0.03 { GREEN } else if r.abs() <= 0.06 { ORANGE } else { RED };
                            ui.label(RichText::new(format!("{:+.3}", r)).color(col).strong());
                        }
                        _ => {
                            ui.label("");
                        }
                    }
                    if ui.small_button("Hapus").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("+ Baris BM").clicked() {
                    self.srv.bm_rows.push((String::new(), String::new()));
                }
                if primary(ui, "Hitung kalibrasi").clicked() {
                    compute = true;
                }
                if self.srv.job_vertical.is_some() && ui.button("Hapus kalibrasi").clicked() {
                    self.srv.job_vertical = None;
                }
            });
            if let Some(v) = &self.srv.job_vertical {
                ui.label(RichText::new(format!(
                    "Kalibrasi: geser {:+.3} m · kemiringan Utara {:.2} ppm · Timur {:.2} ppm · {} BM · rms {:.3} m (tersimpan saat pekerjaan disimpan)",
                    num(v, "dh"), num(v, "north_ppm"), num(v, "east_ppm"), v["count"].as_i64().unwrap_or(0), num(v, "rms")
                )).strong().color(BLUE));
            }
        });
        if let Some(i) = remove {
            self.srv.bm_rows.remove(i);
            if self.srv.bm_rows.is_empty() {
                self.srv.bm_rows.push((String::new(), String::new()));
            }
            self.srv.job_vertical = None;
        }
        if compute {
            let (mut n, mut e, mut hm, mut hk, mut names) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut problems = Vec::new();
            for (i, (name, known)) in self.srv.bm_rows.iter().enumerate() {
                if name.trim().is_empty() {
                    continue;
                }
                match (rows_measured.get(i).cloned().flatten(), parse(known)) {
                    (Some((pn, pe, z, _)), Some(k)) if pn.is_finite() && pe.is_finite() && z.is_finite() => {
                        n.push(pn);
                        e.push(pe);
                        hm.push(z);
                        hk.push(k);
                        names.push(name.trim().to_string());
                    }
                    (None, _) => problems.push(format!("{} belum diukur rover", name.trim())),
                    _ => problems.push(format!("tinggi {} belum benar", name.trim())),
                }
            }
            if !problems.is_empty() {
                self.toast(problems.join("; "));
            } else if let Some(f) = vertical_fit(&n, &e, &hm, &hk) {
                // residuals are kept per filled row so the table can show them
                let mut per_row = Vec::new();
                let mut k = 0;
                for (name, _) in &self.srv.bm_rows {
                    if name.trim().is_empty() {
                        per_row.push(Value::Null);
                    } else {
                        per_row.push(json!(f.residuals[k]));
                        k += 1;
                    }
                }
                self.srv.job_vertical = Some(json!({
                    "dh": f.dh, "north_ppm": f.north_ppm, "east_ppm": f.east_ppm, "n0": f.n0, "e0": f.e0,
                    "count": names.len(), "rms": f.rms, "benchmarks": names, "known": hk, "residuals": per_row,
                }));
                self.toast(format!("Kalibrasi dari {} BM, rms {:.3} m. Simpan pekerjaan agar dipakai rover.", names.len(), f.rms));
            } else {
                self.toast("Isi minimal 1 BM yang sudah diukur");
            }
        }
    }

    /// Code library of the job: rovers pick codes from it; a line / polygon code switches the rover to that geometry.
    fn srv_job_codes(&mut self, ui: &mut egui::Ui) {
        let mut remove: Option<usize> = None;
        card(ui, |ui| {
            section(ui, "Pustaka kode (dipakai semua rover di pekerjaan ini)");
            ui.label(RichText::new("Kode jenis Garis/Poligon membuat rover otomatis menyambung titik-titiknya. Kosongkan bila rover cukup memakai daftar kode bawaannya.").color(MUTED).size(13.0));
            egui::Grid::new("coderows").striped(true).num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Kode", "Keterangan", "Jenis", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, row) in self.srv.code_rows.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut row.0).desired_width(140.0).hint_text("TEPI_JLN"));
                    ui.add(egui::TextEdit::singleline(&mut row.1).desired_width(240.0).hint_text("Tepi perkerasan jalan"));
                    egui::ComboBox::from_id_salt(("codegeom", i)).selected_text(["Titik", "Garis", "Poligon"][row.2.min(2)]).show_ui(ui, |ui| {
                        for (k, label) in ["Titik", "Garis", "Poligon"].iter().enumerate() {
                            ui.selectable_value(&mut row.2, k, *label);
                        }
                    });
                    if ui.small_button("Hapus").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("+ Baris kode").clicked() {
                    self.srv.code_rows.push((String::new(), String::new(), 0));
                }
                if self.srv.code_rows.is_empty() && ui.button("Isi contoh kode umum").clicked() {
                    for (c, d, g) in [("PATOK", "Patok / titik kontrol", 0), ("BM", "Benchmark", 0), ("AS_JLN", "As jalan", 1), ("TEPI_JLN", "Tepi perkerasan", 1),
                        ("SALURAN", "Saluran / drainase", 1), ("PAGAR", "Pagar", 1), ("BANGUNAN", "Bangunan", 2), ("BATAS", "Batas bidang", 2),
                        ("POHON", "Pohon", 0), ("TIANG", "Tiang listrik / telepon", 0), ("SPOT", "Titik tinggi (topo)", 0)] {
                        self.srv.code_rows.push((c.into(), d.into(), g));
                    }
                }
                ui.label(RichText::new("Tersimpan saat pekerjaan disimpan.").color(MUTED).size(12.5));
            });
        });
        if let Some(i) = remove {
            self.srv.code_rows.remove(i);
        }
    }

    /// Horizontal local calibration of the job (applies to every rover).
    fn srv_job_horizontal(&mut self, ui: &mut egui::Ui) {
        let measured: Vec<Option<(f64, f64, String)>> = self
            .srv
            .cal_rows
            .iter()
            .map(|(name, _, _)| {
                let nm = name.trim();
                if nm.is_empty() {
                    return None;
                }
                self.srv.points.iter().rev().find(|p| s(p, "name") == nm).map(|p| {
                    let (n, e) = raw_ne(p);
                    (n, e, s(p, "rover"))
                })
            })
            .collect();
        let res: Vec<Value> = self.srv.job_horizontal.as_ref().and_then(|h| h["residuals"].as_array().cloned()).unwrap_or_default();
        let mut remove: Option<usize> = None;
        let mut compute = false;
        let design = self.srv.design.clone();
        card(ui, |ui| {
            section(ui, "Kalibrasi lokal horizontal (opsional)");
            ui.label(RichText::new("Untuk proyek dengan koordinat lokal: rover mengukur titik ikat, lalu isi koordinat lokalnya. Kosongkan N/E bila titik ikat sudah ada sebagai titik desain dengan nama yang sama. 1 titik = geser; 2 titik atau lebih = geser + rotasi + skala.").color(MUTED).size(13.0));
            egui::Grid::new("calrows").striped(true).num_columns(7).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Titik ikat (diukur rover)", "N lokal", "E lokal", "N, E GNSS", "Rover", "Residu dN / dE", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, row) in self.srv.cal_rows.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut row.0).desired_width(140.0).hint_text("CP1"));
                    let d = design.iter().find(|d| s(d, "name") == row.0.trim());
                    ui.add(egui::TextEdit::singleline(&mut row.1).desired_width(120.0).hint_text(d.map(|d| format!("{:.3}", num(d, "n"))).unwrap_or_default()));
                    ui.add(egui::TextEdit::singleline(&mut row.2).desired_width(120.0).hint_text(d.map(|d| format!("{:.3}", num(d, "e"))).unwrap_or_default()));
                    match measured.get(i).cloned().flatten() {
                        Some((n, e, rover)) => {
                            ui.monospace(format!("{} , {}", f3(n), f3(e)));
                            ui.label(rover);
                        }
                        None => {
                            ui.label(RichText::new(if row.0.trim().is_empty() { "" } else { "belum diukur" }).color(MUTED));
                            ui.label("");
                        }
                    }
                    match res.get(i) {
                        Some(r) if r.is_array() => {
                            let (a, b) = (r[0].as_f64().unwrap_or(f64::NAN), r[1].as_f64().unwrap_or(f64::NAN));
                            let h = a.hypot(b);
                            let col = if h <= 0.03 { GREEN } else if h <= 0.06 { ORANGE } else { RED };
                            ui.label(RichText::new(format!("{:+.3} / {:+.3}", a, b)).color(col).strong());
                        }
                        _ => {
                            ui.label("");
                        }
                    }
                    if ui.small_button("Hapus").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("+ Baris titik ikat").clicked() {
                    self.srv.cal_rows.push((String::new(), String::new(), String::new()));
                }
                ui.checkbox(&mut self.srv.cal_fix_scale, "Skala tetap 1");
                if primary(ui, "Hitung kalibrasi").clicked() {
                    compute = true;
                }
                if self.srv.job_horizontal.is_some() && ui.button("Hapus kalibrasi").clicked() {
                    self.srv.job_horizontal = None;
                }
            });
            if let Some(h) = &self.srv.job_horizontal {
                ui.label(RichText::new(format!(
                    "Kalibrasi: {} titik · skala {:+.1} ppm · rotasi {:+.5}° · rms {:.3} m (tersimpan saat pekerjaan disimpan; titik lama tetap, titik baru rover memakai ini)",
                    h["count"].as_i64().unwrap_or(0), num(h, "scale_ppm"), num(h, "rot_deg"), num(h, "rms")
                )).strong().color(BLUE));
            }
        });
        if let Some(i) = remove {
            self.srv.cal_rows.remove(i);
            if self.srv.cal_rows.is_empty() {
                self.srv.cal_rows.push((String::new(), String::new(), String::new()));
            }
            self.srv.job_horizontal = None;
        }
        if compute {
            let (mut n, mut e, mut bn, mut be) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut rows_json = Vec::new();
            let mut problems = Vec::new();
            for (i, (name, kn, ke)) in self.srv.cal_rows.iter().enumerate() {
                let nm = name.trim();
                if nm.is_empty() {
                    continue;
                }
                let d = design.iter().find(|d| s(d, "name") == nm);
                let known_n = parse(kn).or(d.and_then(|d| d["n"].as_f64()));
                let known_e = parse(ke).or(d.and_then(|d| d["e"].as_f64()));
                match (measured.get(i).cloned().flatten(), known_n, known_e) {
                    (Some((mn, me, _)), Some(a), Some(b)) if mn.is_finite() && me.is_finite() => {
                        n.push(mn);
                        e.push(me);
                        bn.push(a);
                        be.push(b);
                        rows_json.push(json!({ "measured": nm, "N": a, "E": b, "n": mn, "e": me }));
                    }
                    (None, _, _) => problems.push(format!("{nm} belum diukur rover")),
                    _ => problems.push(format!("koordinat lokal {nm} belum diisi")),
                }
            }
            if !problems.is_empty() {
                self.toast(problems.join("; "));
            } else if let Some(f) = helmert_fit(&n, &e, &bn, &be, self.srv.cal_fix_scale) {
                let mut per_row = Vec::new();
                let mut k = 0;
                for (name, _, _) in &self.srv.cal_rows {
                    if name.trim().is_empty() {
                        per_row.push(Value::Null);
                    } else {
                        per_row.push(json!([f.res_n[k], f.res_e[k]]));
                        k += 1;
                    }
                }
                self.srv.job_horizontal = Some(json!({
                    "n0": f.n0, "e0": f.e0, "N0": f.big_n0, "E0": f.big_e0, "a": f.a, "b": f.b,
                    "count": n.len(), "rms": f.rms, "scale_ppm": f.scale_ppm(), "rot_deg": f.rot_deg(),
                    "fix_scale": self.srv.cal_fix_scale, "points": rows_json, "residuals": per_row,
                }));
                self.toast(format!("Kalibrasi lokal dari {} titik, rms {:.3} m. Simpan pekerjaan agar dipakai rover.", n.len(), f.rms));
            } else {
                self.toast("Isi minimal 1 titik ikat yang sudah diukur");
            }
        }
    }

    // ---------------- measured points ----------------
    fn srv_points(&mut self, ui: &mut egui::Ui) {
        let job_name = self.srv.job_name();
        let filter = self.srv.filter_rover.trim().to_lowercase();
        let rows: Vec<Value> = self
            .srv
            .points
            .iter()
            .filter(|p| filter.is_empty() || s(p, "rover").to_lowercase().contains(&filter) || s(p, "name").to_lowercase().contains(&filter))
            .cloned()
            .collect();
        ui.horizontal(|ui| {
            ui.label("Cari rover / nama");
            ui.add(egui::TextEdit::singleline(&mut self.srv.filter_rover).desired_width(180.0));
            ui.label(RichText::new(format!("{} dari {} titik", rows.len(), self.srv.points.len())).color(MUTED));
        });
        ui.horizontal(|ui| {
            if primary(ui, "Simpan CSV").clicked() {
                let path = model::exports_dir().join(format!("{}_titik_{}.csv", job_name, model::now_string().replace([':', ' '], "-")));
                let mut text = String::from("Nama,Kode,Rover,Jenis,Northing,Easting,Elevasi,Lintang,Bujur,TinggiElipsoid,TinggiAntena,Solusi,HRMS,VRMS,PDOP,Sat,Epoch,Target,dN,dE,dZ,Waktu,ZsebelumKalibrasi,UndulasiGeoid,SumberTinggi,Geometri,Fitur,NsebelumKalibrasi,EsebelumKalibrasi\n");
                for p in &rows {
                    text.push_str(&format!(
                        "{},{},{},{},{:.4},{:.4},{:.4},{:.9},{:.9},{:.4},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                        s(p, "name"), s(p, "code"), s(p, "rover"), s(p, "kind"),
                        num(p, "n"), num(p, "e"), num(p, "z"), num(p, "lat"), num(p, "lon"), num(p, "h"), num(p, "ant_height"),
                        solution_label(p["solution"].as_i64().unwrap_or(0)), f3(num(p, "hrms")), f3(num(p, "vrms")), f1(num(p, "pdop")),
                        p["sats"].as_i64().unwrap_or(0), p["epochs"].as_i64().unwrap_or(1), s(p, "target_name"),
                        f3(num(p, "dn")), f3(num(p, "de")), f3(num(p, "dz")), s(p, "measured_at"),
                        f3(num(p, "z_raw")), f3(num(p, "geoid_n")), s(p, "height_src"),
                        s(p, "geom"), s(p, "feature"), f3(raw_ne(p).0), f3(raw_ne(p).1)
                    ));
                }
                let res = std::fs::create_dir_all(model::exports_dir()).and_then(|_| std::fs::write(&path, text));
                match res {
                    Ok(_) => self.toast(format!("Tersimpan: {}", path.display())),
                    Err(e) => self.toast(format!("Gagal menyimpan: {e}")),
                }
            }
            for (label, ext) in [("Simpan DXF", "dxf"), ("Simpan KML", "kml")] {
                if ui.button(label).on_hover_text("Titik (layer = kode), garis dan poligon dari rover").clicked() {
                    let path = model::exports_dir().join(format!("{}_titik_{}.{}", job_name, model::now_string().replace([':', ' '], "-"), ext));
                    let text = if ext == "dxf" { server::export_dxf(&rows) } else { server::export_kml(&rows, &job_name) };
                    let res = std::fs::create_dir_all(model::exports_dir()).and_then(|_| std::fs::write(&path, text));
                    match res {
                        Ok(_) => self.toast(format!("Tersimpan: {}", path.display())),
                        Err(e) => self.toast(format!("Gagal menyimpan: {e}")),
                    }
                }
            }
            if ui.button("Masukkan ke proyek lokal").on_hover_text("Untuk diolah dengan menu Tools / ekspor lain").clicked() {
                let (mut added, mut skipped) = (0, 0);
                for p in &rows {
                    let mut name = s(p, "name");
                    if self.project.find(&name).is_some() {
                        name = format!("{}_{}", name, s(p, "rover").replace(' ', ""));
                        if self.project.find(&name).is_some() {
                            skipped += 1;
                            continue;
                        }
                    }
                    let q = p["solution"].as_i64().unwrap_or(0);
                    self.project.points.push(Point {
                        name,
                        code: s(p, "code"),
                        n: num(p, "n"),
                        e: num(p, "e"),
                        z: num(p, "z"),
                        lat: num(p, "lat"),
                        lon: num(p, "lon"),
                        h: num(p, "h"),
                        antenna_height: num(p, "ant_height"),
                        solution: match q { 4 => Solution::Fixed, 5 => Solution::Float, 2 => Solution::Dgps, 1 => Solution::Single, _ => Solution::None },
                        hrms: num(p, "hrms"),
                        vrms: num(p, "vrms"),
                        pdop: num(p, "pdop"),
                        sats: p["sats"].as_u64().unwrap_or(0) as u32,
                        time: s(p, "measured_at"),
                        kind: if s(p, "kind") == "stakeout" { PointKind::Stakeout } else { PointKind::Survey },
                    });
                    added += 1;
                }
                self.save();
                self.toast(format!("{added} titik masuk ke proyek {}, {skipped} dilewati", self.project.name));
            }
            if ui.button("Muat ulang semua").clicked() {
                self.srv.points.clear();
                self.srv.last_point_at = None;
                self.srv.last_points = -100.0;
            }
            if ui.button("Samakan sistem koordinat proyek lokal").on_hover_text("Proyek lokal memakai sistem koordinat pekerjaan ini").clicked() {
                let coord = self.srv.jobs.iter().find(|j| j["id"].as_str() == Some(self.srv.cfg.job.as_str())).map(|j| j["coord"].clone());
                if let Some(cs) = coord.as_ref().and_then(job_coord_system) {
                    let name = cs.name.clone();
                    self.project.coord = cs;
                    self.project.reproject();
                    self.save();
                    self.toast(format!("Proyek lokal sekarang memakai {name}"));
                }
            }
        });
        let feats = features(&rows);
        if !feats.is_empty() {
            ui.add_space(6.0);
            card(ui, |ui| {
                section(ui, "Garis & poligon dari rover");
                egui::Grid::new("srvfeats").striped(true).num_columns(5).spacing([16.0, 4.0]).show(ui, |ui| {
                    for h in ["Nama", "Jenis", "Rover", "Titik", "Panjang / keliling · luas"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (rover, name, geom, v) in &feats {
                        let poly = geom == "polygon";
                        ui.label(name.as_str());
                        ui.label(if poly { "poligon" } else { "garis" });
                        ui.label(rover.as_str());
                        ui.label(v.len().to_string());
                        ui.monospace(if poly {
                            format!("{:.3} m · {:.2} m²", poly_length(v, true), poly_area(v))
                        } else {
                            format!("{:.3} m", poly_length(v, false))
                        });
                        ui.end_row();
                    }
                });
            });
        }
        ui.add_space(6.0);
        let mut del: Option<String> = None;
        let mut open_photos: Vec<(String, String)> = Vec::new();
        card(ui, |ui| {
            egui::ScrollArea::both().max_height(520.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("srvpts").striped(true).num_columns(16).spacing([12.0, 4.0]).show(ui, |ui| {
                    for h in ["Foto", "Nama", "Kode", "Rover", "Jenis", "Garis/Poligon", "N", "E", "Z", "Solusi", "HRMS", "VRMS", "Epoch", "Target dN/dE/dZ", "Waktu", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for p in rows.iter().rev().take(1000) {
                        let q = p["solution"].as_i64().unwrap_or(0);
                        let uid = s(p, "uid");
                        let photos: Vec<(String, String)> = self
                            .srv
                            .files
                            .iter()
                            .filter(|f| !uid.is_empty() && f["point_uid"].as_str() == Some(uid.as_str()))
                            .map(|f| (s(f, "id"), s(f, "file_name")))
                            .collect();
                        if photos.is_empty() {
                            ui.label("");
                        } else if ui.small_button(format!("Foto {}", photos.len())).on_hover_text("Unduh dan buka foto titik ini").clicked() {
                            open_photos.extend(photos);
                        }
                        ui.label(s(p, "name"));
                        ui.label(s(p, "code"));
                        ui.label(s(p, "rover"));
                        ui.label(s(p, "kind"));
                        ui.label(match p["geom"].as_str().unwrap_or("point") {
                            "line" => format!("garis {}", s(p, "feature")),
                            "polygon" => format!("poligon {}", s(p, "feature")),
                            _ => String::new(),
                        });
                        ui.monospace(f3(num(p, "n")));
                        ui.monospace(f3(num(p, "e")));
                        ui.monospace(f3(num(p, "z")));
                        ui.label(RichText::new(solution_label(q)).color(sol_color(q)));
                        ui.label(f3(num(p, "hrms")));
                        ui.label(f3(num(p, "vrms")));
                        ui.label(p["epochs"].as_i64().unwrap_or(1).to_string());
                        if s(p, "kind") == "stakeout" {
                            ui.monospace(format!("{} {} / {} / {}", s(p, "target_name"), f3(num(p, "dn")), f3(num(p, "de")), f3(num(p, "dz"))));
                        } else {
                            ui.label("");
                        }
                        ui.label(s(p, "measured_at").replace('T', " ").chars().take(19).collect::<String>());
                        if self.srv.allow_delete && ui.small_button("Hapus").clicked() {
                            del = Some(s(p, "id"));
                        } else if !self.srv.allow_delete {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
            ui.checkbox(&mut self.srv.allow_delete, "Izinkan tombol hapus");
        });
        for (id, name) in open_photos {
            let path = model::exports_dir().join("foto").join(&name);
            self.srv.download_and_open(&id, path);
        }
        if let Some(id) = del {
            self.srv.points.retain(|p| p["id"].as_str() != Some(id.as_str()));
            self.srv.call(Tag::Done("Titik dihapus".into()), "admin_delete_points", json!({ "p_ids": [id] }));
        }
    }

    // ---------------- design ----------------
    fn upload_design(&mut self, pts: Vec<Value>, replace: bool) {
        if pts.is_empty() {
            self.toast("Tidak ada titik yang terbaca");
            return;
        }
        let n = pts.len();
        let job = self.srv.cfg.job.clone();
        self.srv.call(
            Tag::Done(format!("{n} titik desain terkirim")),
            "admin_put_design_points",
            json!({ "p_job": job, "p_points": pts, "p_replace": replace }),
        );
    }

    fn srv_design(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            section(ui, "Kirim titik desain ke semua rover");
            ui.label("File teks / CSV berisi baris Nama,N,E,Z,Kode (pemisah koma, titik koma, tab atau spasi). Z dan Kode boleh kosong.");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(egui::TextEdit::singleline(&mut self.srv.design_path).desired_width(420.0).hint_text(r"C:\desain\patok.csv"));
            });
            ui.checkbox(&mut self.srv.design_replace, "Ganti semua desain lama di pekerjaan ini");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary(ui, "Kirim dari file").clicked() {
                match std::fs::read_to_string(self.srv.design_path.trim().trim_matches('"')) {
                    Ok(t) => {
                        let pts = parse_design_text(&t);
                        let rep = self.srv.design_replace;
                        self.upload_design(pts, rep);
                    }
                    Err(e) => self.toast(format!("Tidak bisa membaca file: {e}")),
                }
            }
            if ui.button(format!("Kirim {} titik proyek lokal", self.project.points.len())).clicked() {
                let pts: Vec<Value> = self
                    .project
                    .points
                    .iter()
                    .map(|p| json!({ "name": p.name, "n": p.n, "e": p.e, "z": p.z, "code": p.code }))
                    .collect();
                let rep = self.srv.design_replace;
                self.upload_design(pts, rep);
            }
            if ui.button("Muat ulang").clicked() {
                self.srv.refresh_job();
            }
        });
        ui.add_space(10.0);

        card(ui, |ui| {
            section(ui, "Garis desain (as jalan, batas, saluran)");
            egui::Grid::new("lineform").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Nama garis");
                ui.add(egui::TextEdit::singleline(&mut self.srv.line_name).desired_width(240.0));
                ui.end_row();
                ui.label("Titik desain berurutan");
                ui.add(egui::TextEdit::singleline(&mut self.srv.line_points).desired_width(420.0).hint_text("D1, D2, D3"));
                ui.end_row();
            });
        });
        ui.horizontal(|ui| {
            if primary(ui, "Kirim garis").clicked() {
                let names: Vec<String> = self.srv.line_points.split([',', ';', ' ']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                let mut verts = Vec::new();
                let mut missing = Vec::new();
                for nm in &names {
                    match self.srv.design.iter().find(|d| d["name"].as_str() == Some(nm.as_str())) {
                        Some(d) => verts.push(json!([d["n"], d["e"], d["z"]])),
                        None => missing.push(nm.clone()),
                    }
                }
                if !missing.is_empty() {
                    self.toast(format!("Titik desain tidak ada: {}", missing.join(", ")));
                } else if verts.len() < 2 || self.srv.line_name.trim().is_empty() {
                    self.toast("Isi nama garis dan minimal 2 titik");
                } else {
                    let job = self.srv.cfg.job.clone();
                    let name = self.srv.line_name.trim().to_string();
                    self.srv.call(Tag::Done(format!("Garis {name} terkirim")), "admin_put_design_line", json!({ "p_job": job, "p_name": name, "p_vertices": verts }));
                }
            }
            let nf = self.project.features.iter().filter(|f| f.points.len() >= 2).count();
            if ui.button(format!("Kirim {nf} garis dari proyek lokal")).clicked() {
                let job = self.srv.cfg.job.clone();
                let mut sent = 0;
                let feats = self.project.features.clone();
                for (i, f) in feats.iter().enumerate() {
                    let mut verts: Vec<Value> = f.points.iter().filter_map(|n| self.project.find(n)).map(|p| json!([p.n, p.e, p.z])).collect();
                    if f.closed {
                        if let Some(first) = verts.first().cloned() {
                            verts.push(first);
                        }
                    }
                    if verts.len() >= 2 {
                        let name = format!("{}_{}", self.project.name, i + 1);
                        self.srv.call(Tag::Done(format!("Garis {name} terkirim")), "admin_put_design_line", json!({ "p_job": job, "p_name": name, "p_vertices": verts }));
                        sent += 1;
                    }
                }
                if sent == 0 {
                    self.toast("Proyek lokal tidak punya garis (rekam dengan mode Polyline/Polygon)");
                }
            }
        });
        ui.add_space(10.0);

        let design = self.srv.design.clone();
        let lines = self.srv.lines.clone();
        let mut del_pt: Option<String> = None;
        let mut del_line: Option<String> = None;
        let mut del_all = false;
        card(ui, |ui| {
            section(ui, &format!("{} titik desain · {} garis di server", design.len(), lines.len()));
            egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("design").striped(true).num_columns(6).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Nama", "Kode", "N", "E", "Z", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for d in &design {
                        ui.label(s(d, "name"));
                        ui.label(s(d, "code"));
                        ui.monospace(f3(num(d, "n")));
                        ui.monospace(f3(num(d, "e")));
                        ui.monospace(f3(num(d, "z")));
                        if self.srv.allow_delete && ui.small_button("Hapus").clicked() {
                            del_pt = Some(s(d, "name"));
                        } else if !self.srv.allow_delete {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
                if !lines.is_empty() {
                    ui.add_space(8.0);
                    for l in &lines {
                        ui.horizontal(|ui| {
                            let nv = l["vertices"].as_array().map(|a| a.len()).unwrap_or(0);
                            ui.label(RichText::new(format!("Garis {} · {} titik", s(l, "name"), nv)).color(BLUE));
                            if self.srv.allow_delete && ui.small_button("Hapus").clicked() {
                                del_line = Some(s(l, "id"));
                            }
                        });
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.srv.allow_delete, "Izinkan tombol hapus");
                if self.srv.allow_delete && danger(ui, "Hapus semua desain").clicked() {
                    del_all = true;
                }
            });
        });
        let job = self.srv.cfg.job.clone();
        if let Some(n) = del_pt {
            self.srv.call(Tag::Done(format!("Desain {n} dihapus")), "admin_delete_design_points", json!({ "p_job": job, "p_names": [n] }));
        }
        if let Some(id) = del_line {
            self.srv.call(Tag::Done("Garis dihapus".into()), "admin_delete_design_line", json!({ "p_id": id }));
        }
        if del_all {
            self.srv.call(Tag::Done("Semua titik desain dihapus".into()), "admin_delete_design_points", json!({ "p_job": job, "p_names": Value::Null }));
        }
    }

    // ---------------- files ----------------
    fn srv_files(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            section(ui, "Kirim file ke rover (gambar desain DXF/PDF, foto, catatan; maks 8 MB)");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(egui::TextEdit::singleline(&mut self.srv.file_path).desired_width(420.0).hint_text(r"C:\desain\siteplan.pdf"));
            });
        });
        ui.add_space(6.0);
        if primary(ui, "Unggah").clicked() {
            let path = self.srv.file_path.trim().trim_matches('"').to_string();
            match std::fs::read(&path) {
                Ok(bytes) if bytes.len() > 8 * 1024 * 1024 => self.toast("File lebih dari 8 MB"),
                Ok(bytes) => {
                    let name = std::path::Path::new(&path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or("file".into());
                    let job = self.srv.cfg.job.clone();
                    let b64 = b64_encode(&bytes);
                    self.srv.call(
                        Tag::Done(format!("{name} terunggah")),
                        "admin_put_file",
                        json!({ "p_job": job, "p_name": name, "p_mime": mime_for(&path), "p_b64": b64 }),
                    );
                }
                Err(e) => self.toast(format!("Tidak bisa membaca file: {e}")),
            }
        }
        ui.add_space(10.0);
        let files = self.srv.files.clone();
        let mut get: Option<(String, String)> = None;
        let mut del: Option<String> = None;
        card(ui, |ui| {
            section(ui, &format!("{} file di pekerjaan ini", files.len()));
            egui::Grid::new("files").striped(true).num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
                for f in &files {
                    ui.label(s(f, "file_name"));
                    ui.label(format!("{} KB", f["size"].as_i64().unwrap_or(0) / 1024));
                    ui.label(s(f, "created_at").replace('T', " ").chars().take(16).collect::<String>());
                    ui.horizontal(|ui| {
                        if ui.small_button("Unduh").clicked() {
                            get = Some((s(f, "id"), s(f, "file_name")));
                        }
                        if self.srv.allow_delete && ui.small_button("Hapus").clicked() {
                            del = Some(s(f, "id"));
                        }
                    });
                    ui.end_row();
                }
            });
            ui.checkbox(&mut self.srv.allow_delete, "Izinkan tombol hapus");
        });
        if let Some((id, name)) = get {
            let path = model::exports_dir().join(name);
            self.srv.download_file(&id, path);
        }
        if let Some(id) = del {
            self.srv.call(Tag::Done("File dihapus".into()), "admin_delete_file", json!({ "p_id": id }));
        }
    }

    // ---------------- accounts ----------------
    fn srv_accounts(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            section(ui, "Koneksi server");
            egui::Grid::new("conn").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Alamat server");
                ui.add(egui::TextEdit::singleline(&mut self.srv.cfg.url).desired_width(420.0));
                ui.end_row();
                ui.label("Token drafter");
                ui.add(egui::TextEdit::singleline(&mut self.srv.cfg.token).password(true).desired_width(320.0).hint_text("DR-…"));
                ui.end_row();
            });
            ui.label(RichText::new("Token tersimpan di komputer ini (folder data eSurveyDesk).").color(MUTED).size(13.0));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary(ui, "Hubungkan").clicked() {
                if self.srv.cfg.url.trim().is_empty() {
                    self.srv.cfg.url = server::DEFAULT_URL.into();
                }
                self.srv.connect();
            }
            ui.label(&self.srv.status);
        });
        if !self.srv.connected() {
            return;
        }
        ui.add_space(10.0);
        if let Some((name, token)) = self.srv.shown_token.clone() {
            let mut t = token.clone();
            card(ui, |ui| {
                section(ui, &format!("Token untuk {name}: salin sekarang, tidak ditampilkan lagi"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut t).desired_width(320.0).font(egui::TextStyle::Monospace));
                    if ui.button("Salin").clicked() {
                        ui.ctx().copy_text(token.clone());
                    }
                });
                ui.label(RichText::new("Masukkan di aplikasi rover: Setelan > Token rover > Cek token.").color(MUTED).size(13.0));
            });
            if ui.button("Tutup token").clicked() {
                self.srv.shown_token = None;
            }
            ui.add_space(8.0);
        }
        let accounts = self.srv.accounts.clone();
        let mut reset: Option<(String, String)> = None;
        let mut toggle: Option<(String, bool)> = None;
        card(ui, |ui| {
            section(ui, "Akun");
            egui::Grid::new("accs").striped(true).num_columns(5).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["Nama", "Peran", "Status", "Terakhir aktif", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for a in &accounts {
                    let active = a["active"].as_bool().unwrap_or(true);
                    ui.label(s(a, "name"));
                    ui.label(s(a, "role"));
                    ui.label(if active { RichText::new("Aktif").color(GREEN) } else { RichText::new("Nonaktif").color(RED) });
                    ui.label(s(a, "last_seen").replace('T', " ").chars().take(16).collect::<String>());
                    ui.horizontal(|ui| {
                        if ui.small_button("Token baru").on_hover_text("Token lama langsung tidak berlaku").clicked() {
                            reset = Some((s(a, "id"), s(a, "name")));
                        }
                        if ui.small_button(if active { "Nonaktifkan" } else { "Aktifkan" }).clicked() {
                            toggle = Some((s(a, "id"), !active));
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some((id, name)) = reset {
            self.srv.call(Tag::TokenReset(name), "admin_reset_token", json!({ "p_id": id }));
        }
        if let Some((id, on)) = toggle {
            self.srv.call(Tag::Done(if on { "Akun diaktifkan".into() } else { "Akun dinonaktifkan".into() }), "admin_set_account_active", json!({ "p_id": id, "p_active": on }));
        }
        ui.add_space(10.0);
        card(ui, |ui| {
            section(ui, "Tambah akun");
            ui.horizontal(|ui| {
                ui.label("Nama");
                ui.add(egui::TextEdit::singleline(&mut self.srv.new_account_name).desired_width(200.0).hint_text("Rover 7"));
                ui.radio_value(&mut self.srv.new_account_role, 0, "Rover");
                ui.radio_value(&mut self.srv.new_account_role, 1, "Drafter");
            });
        });
        if primary(ui, "Buat akun").clicked() {
            let name = self.srv.new_account_name.trim().to_string();
            if name.is_empty() {
                self.toast("Nama akun kosong");
            } else {
                let role = if self.srv.new_account_role == 0 { "rover" } else { "drafter" };
                self.srv.call(Tag::AccountCreated(name.clone()), "admin_create_account", json!({ "p_name": name, "p_role": role }));
                self.srv.new_account_name.clear();
            }
        }
    }
}
