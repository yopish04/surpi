//! Device tab screens.

use crate::app::{card, danger, primary, section, value_row, App, GREEN};
use crate::geo;
use crate::gnss::{Constellation, DataLink, WorkMode};
use crate::icons::{BLUE, RED};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke};

const MAKERS: [&str; 6] = ["Demo Receiver", "Generic NMEA", "Brand A", "Brand B", "Brand C", "Brand D"];
const CONN_TYPES: [&str; 4] = ["Bluetooth", "WiFi", "Serial Port", "Demo"];

fn sys_color(s: Constellation) -> Color32 {
    match s {
        Constellation::Gps => Color32::from_rgb(0x2E, 0x6C, 0xF6),
        Constellation::Glonass => Color32::from_rgb(0xE5, 0x39, 0x35),
        Constellation::Bds => Color32::from_rgb(0xF5, 0xA6, 0x23),
        Constellation::Galileo => Color32::from_rgb(0x2E, 0xA0, 0x4A),
    }
}

impl App {
    pub fn ui_communication(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            egui::Grid::new("comm").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
                ui.label("Device type");
                ui.label("GNSS RTK");
                ui.end_row();
                ui.label("Manufacturer");
                egui::ComboBox::from_id_salt("maker").selected_text(MAKERS[self.f.maker]).width(200.0).show_ui(ui, |ui| {
                    for (i, m) in MAKERS.iter().enumerate() {
                        ui.selectable_value(&mut self.f.maker, i, *m);
                    }
                });
                ui.end_row();
                ui.label("Connection type");
                ui.horizontal(|ui| {
                    for (i, c) in CONN_TYPES.iter().enumerate() {
                        ui.radio_value(&mut self.f.conn_type, i, *c);
                    }
                });
                ui.end_row();
            });
        });
        ui.add_space(10.0);
        if self.f.conn_type != 3 {
            card(ui, |ui| {
                ui.label(RichText::new(format!("{} connections need a real receiver and aren't available in this desktop version. Choose Demo to work with the built-in simulated receiver.", CONN_TYPES[self.f.conn_type])).color(RED));
            });
            return;
        }
        ui.horizontal(|ui| {
            if !self.recv.connected {
                if primary(ui, "Connect").clicked() {
                    self.recv.connect();
                    self.toast("Demo receiver connected");
                }
            } else if danger(ui, "Disconnect").clicked() {
                self.recv.disconnect();
                self.toast("Disconnected");
            }
            let (txt, col) = if self.recv.connected { ("Connected", GREEN) } else { ("Not connected", Color32::GRAY) };
            ui.label(RichText::new(txt).color(col).strong());
        });
    }

    pub fn ui_work_mode(&mut self, ui: &mut egui::Ui, mode: WorkMode) {
        if !self.recv.connected {
            card(ui, |ui| {
                ui.label(RichText::new("No device connected. Connect the Demo receiver in Communication first.").color(RED));
            });
            return;
        }
        card(ui, |ui| {
            egui::Grid::new("wm").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Current work mode");
                ui.label(RichText::new(self.recv.mode.label()).strong());
                ui.end_row();
                ui.label("Elevation mask (°)");
                ui.add(egui::Slider::new(&mut self.recv.elevation_mask, 0.0..=30.0).step_by(1.0));
                ui.end_row();
            });
        });
        ui.add_space(8.0);
        match mode {
            WorkMode::Rover | WorkMode::Base => {
                card(ui, |ui| {
                    section(ui, "Data link");
                    for l in [DataLink::PhoneNetwork, DataLink::DeviceNetwork, DataLink::InternalRadio, DataLink::External] {
                        ui.radio_value(&mut self.recv.link, l, l.label());
                    }
                    ui.add_space(6.0);
                    match self.recv.link {
                        DataLink::PhoneNetwork | DataLink::DeviceNetwork => {
                            egui::Grid::new("cors").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                                crate::app::field(ui, "Address", &mut self.f.cors_host);
                                crate::app::field(ui, "Port", &mut self.f.cors_port);
                                crate::app::field(ui, "Mountpoint", &mut self.f.cors_mount);
                                crate::app::field(ui, "User", &mut self.f.cors_user);
                                ui.label("Password");
                                ui.add(egui::TextEdit::singleline(&mut self.f.cors_pass).password(true).desired_width(220.0));
                                ui.end_row();
                            });
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                ui.label("Channel");
                                ui.add(egui::DragValue::new(&mut self.f.radio_channel).range(1..=16));
                                ui.label(RichText::new(format!("{:.4} MHz", 463.125 + (self.f.radio_channel as f64 - 1.0) * 0.5)).color(Color32::GRAY));
                            });
                        }
                    }
                });
                ui.add_space(10.0);
                let label = if mode == WorkMode::Rover { "Set as Rover" } else { "Start Base" };
                if primary(ui, label).clicked() {
                    self.recv.mode = mode;
                    self.recv.reset_position();
                    self.f.base_started = mode == WorkMode::Base;
                    self.toast(format!("{} mode set", mode.label()));
                }
                if mode == WorkMode::Base && self.recv.mode == WorkMode::Base {
                    ui.add_space(6.0);
                    card(ui, |ui| {
                        section(ui, "Base coordinates (from a single-point average)");
                        ui.label(format!("B {}   L {}   H {:.3}", geo::lat_str(self.recv.lat), geo::lon_str(self.recv.lon), self.recv.h));
                    });
                }
            }
            WorkMode::Static => {
                card(ui, |ui| {
                    egui::Grid::new("st").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                        crate::app::field(ui, "Point Name", &mut self.f.static_name);
                        ui.label("Sampling interval");
                        egui::ComboBox::from_id_salt("intv").selected_text(format!("{} s", self.f.static_interval)).show_ui(ui, |ui| {
                            for s in [1usize, 2, 5, 10, 15, 30, 60] {
                                ui.selectable_value(&mut self.f.static_interval, s, format!("{s} s"));
                            }
                        });
                        ui.end_row();
                        ui.label("Antenna Height");
                        ui.add(egui::TextEdit::singleline(&mut self.f.survey_ant).desired_width(100.0));
                        ui.end_row();
                    });
                });
                ui.add_space(10.0);
                if !self.f.static_recording {
                    if primary(ui, "Start Recording").clicked() {
                        self.recv.mode = WorkMode::Static;
                        self.f.static_recording = true;
                        self.f.static_started = self.time;
                    }
                } else {
                    let secs = self.time - self.f.static_started;
                    let epochs = (secs / self.f.static_interval as f64).floor() as u64;
                    ui.label(RichText::new(format!("Recording {}  ·  {:02}:{:02}  ·  {} epochs", self.f.static_name, (secs / 60.0) as u64, (secs % 60.0) as u64, epochs)).color(GREEN).strong());
                    if danger(ui, "Stop").clicked() {
                        self.f.static_recording = false;
                        self.toast(format!("Static file {} closed ({} epochs)", self.f.static_name, epochs));
                    }
                }
            }
        }
    }

    pub fn ui_gps_status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (i, t) in ["Position", "Sky Plot", "Signal", "Satellites"].iter().enumerate() {
                ui.selectable_value(&mut self.f.gps_tab, i, RichText::new(*t).size(16.0));
            }
        });
        ui.add_space(8.0);
        if !self.recv.connected {
            card(ui, |ui| {
                ui.label(RichText::new("No device connected.").color(RED));
            });
            return;
        }
        match self.f.gps_tab {
            0 => self.gps_position(ui),
            1 => self.gps_sky(ui),
            2 => self.gps_snr(ui),
            _ => self.gps_list(ui),
        }
    }

    fn gps_position(&mut self, ui: &mut egui::Ui) {
        let r = &self.recv;
        let (n, e, z) = self.project.coord.to_grid(r.lat, r.lon, r.h);
        let (x, y, zz) = geo::blh_to_xyz(&self.project.coord.source, r.lat, r.lon, r.h);
        card(ui, |ui| {
            egui::Grid::new("pos").num_columns(4).spacing([28.0, 8.0]).show(ui, |ui| {
                value_row_pair(ui, "Latitude", geo::lat_str(r.lat), "Northing", format!("{:.4}", n));
                value_row_pair(ui, "Longitude", geo::lon_str(r.lon), "Easting", format!("{:.4}", e));
                value_row_pair(ui, "Ellipsoid Height", format!("{:.4}", r.h), "Elevation", format!("{:.4}", z));
                value_row_pair(ui, "Solution", r.solution.label().to_string(), "Age", format!("{:.0} s", r.age));
                value_row_pair(ui, "HRMS", format!("{:.3}", r.hrms), "VRMS", format!("{:.3}", r.vrms));
                value_row_pair(ui, "PDOP", format!("{:.2}", r.pdop), "HDOP / VDOP", format!("{:.2} / {:.2}", r.hdop, r.vdop));
                value_row_pair(ui, "Satellites used", r.sats_used().to_string(), "Satellites visible", r.sats_visible().to_string());
                value_row_pair(ui, "X (ECEF)", format!("{:.4}", x), "Y (ECEF)", format!("{:.4}", y));
                value_row_pair(ui, "Z (ECEF)", format!("{:.4}", zz), "Work mode", r.mode.label().to_string());
            });
        });
    }

    fn gps_sky(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            let size = ui.available_width().min(460.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
            let p = ui.painter_at(rect);
            let c = rect.center();
            let rad = size / 2.0 - 24.0;
            let grid = Stroke::new(1.0_f32, Color32::from_rgb(0xC8, 0xCC, 0xD2));
            for k in [1.0, 2.0 / 3.0, 1.0 / 3.0] {
                p.circle_stroke(c, rad * k, grid);
            }
            p.line_segment([c - vec2(rad, 0.0), c + vec2(rad, 0.0)], grid);
            p.line_segment([c - vec2(0.0, rad), c + vec2(0.0, rad)], grid);
            for (t, d) in [("N", vec2(0.0, -1.0)), ("E", vec2(1.0, 0.0)), ("S", vec2(0.0, 1.0)), ("W", vec2(-1.0, 0.0))] {
                p.text(c + d * (rad + 12.0), Align2::CENTER_CENTER, t, FontId::proportional(14.0), Color32::DARK_GRAY);
            }
            for s in &self.recv.sats {
                let rr = rad * (1.0 - (s.elevation / 90.0) as f32);
                let a = (s.azimuth as f32).to_radians();
                let pos = c + vec2(a.sin(), -a.cos()) * rr;
                let col = if s.used { sys_color(s.sys) } else { Color32::GRAY };
                p.circle_filled(pos, 11.0, col);
                p.text(pos, Align2::CENTER_CENTER, format!("{}{:02}", s.sys.tag(), s.prn), FontId::proportional(9.5), Color32::WHITE);
            }
        });
        legend(ui);
    }

    fn gps_snr(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            let h = 260.0;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
            let p = ui.painter_at(rect);
            let n = self.recv.sats.len().max(1);
            let bw = (rect.width() - 30.0) / n as f32;
            let base = rect.bottom() - 26.0;
            let top = rect.top() + 10.0;
            let scale = (base - top) / 60.0;
            for db in [20.0, 40.0, 60.0] {
                let y = base - db * scale;
                p.line_segment([pos2(rect.left() + 26.0, y), pos2(rect.right(), y)], Stroke::new(1.0_f32, Color32::from_rgb(0xE0, 0xE3, 0xE8)));
                p.text(pos2(rect.left() + 2.0, y), Align2::LEFT_CENTER, format!("{db:.0}"), FontId::proportional(10.0), Color32::GRAY);
            }
            for (i, s) in self.recv.sats.iter().enumerate() {
                let x0 = rect.left() + 28.0 + i as f32 * bw;
                let col = if s.used { sys_color(s.sys) } else { Color32::GRAY };
                let w = (bw * 0.38).max(2.0);
                p.rect_filled(egui::Rect::from_min_max(pos2(x0, base - s.snr1 as f32 * scale), pos2(x0 + w, base)), 0.0, col);
                p.rect_filled(egui::Rect::from_min_max(pos2(x0 + w + 1.0, base - s.snr2 as f32 * scale), pos2(x0 + 2.0 * w + 1.0, base)), 0.0, col.gamma_multiply(0.55));
                p.text(pos2(x0 + w, base + 10.0), Align2::CENTER_CENTER, format!("{}{}", s.sys.tag(), s.prn), FontId::proportional(9.0), Color32::DARK_GRAY);
            }
        });
        ui.label(RichText::new("Dark bar: L1/B1 signal (dB-Hz)   Light bar: L2/B2").color(Color32::GRAY));
        legend(ui);
    }

    fn gps_list(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            egui::Grid::new("satlist").striped(true).num_columns(7).spacing([22.0, 5.0]).show(ui, |ui| {
                for h in ["PRN", "System", "Elevation", "Azimuth", "L1", "L2", "Used"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for s in &self.recv.sats {
                    ui.label(format!("{}{:02}", s.sys.tag(), s.prn));
                    ui.label(RichText::new(s.sys.name()).color(sys_color(s.sys)));
                    ui.label(format!("{:.0}°", s.elevation));
                    ui.label(format!("{:.0}°", s.azimuth));
                    ui.label(format!("{:.0}", s.snr1));
                    ui.label(format!("{:.0}", s.snr2));
                    ui.label(if s.used { "Yes" } else { "No" });
                    ui.end_row();
                }
            });
        });
    }

    pub fn ui_datalink(&mut self, ui: &mut egui::Ui) {
        let r = &self.recv;
        card(ui, |ui| {
            egui::Grid::new("dl").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                value_row(ui, "Connection", if r.connected { "Demo (connected)" } else { "Not connected" });
                value_row(ui, "Work mode", r.mode.label());
                value_row(ui, "Data link", r.link.label());
                match r.link {
                    DataLink::PhoneNetwork | DataLink::DeviceNetwork => {
                        value_row(ui, "Server", format!("{}:{}", self.f.cors_host, self.f.cors_port));
                        value_row(ui, "Mountpoint", self.f.cors_mount.clone());
                    }
                    _ => value_row(ui, "Radio channel", self.f.radio_channel.to_string()),
                }
                value_row(ui, "Differential age", if r.age > 0.0 { format!("{:.0} s", r.age) } else { "--".into() });
                value_row(ui, "Status", if r.connected && r.age > 0.0 { "Receiving corrections" } else { "No corrections" });
            });
        });
    }

    pub fn ui_device_info(&mut self, ui: &mut egui::Ui) {
        let r = &self.recv;
        card(ui, |ui| {
            egui::Grid::new("di").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                value_row(ui, "Manufacturer", MAKERS[self.f.maker]);
                value_row(ui, "Model", "Demo GNSS receiver");
                value_row(ui, "Serial number", r.serial.clone());
                value_row(ui, "Firmware", r.firmware.clone());
                value_row(ui, "Constellations", "GPS, GLONASS, BDS, Galileo");
                value_row(ui, "Work mode", r.mode.label());
                value_row(ui, "Battery", if r.connected { "100%" } else { "--" });
                value_row(ui, "Registration", "Permanent");
            });
        });
        let _ = BLUE;
    }
}

fn value_row_pair(ui: &mut egui::Ui, a: &str, av: String, b: &str, bv: String) {
    ui.label(RichText::new(a).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
    ui.label(RichText::new(av).strong());
    ui.label(RichText::new(b).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
    ui.label(RichText::new(bv).strong());
    ui.end_row();
}

fn legend(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for s in [Constellation::Gps, Constellation::Glonass, Constellation::Bds, Constellation::Galileo] {
            let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 6.0, sys_color(s));
            ui.label(s.name());
            ui.add_space(8.0);
        }
        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 6.0, Color32::GRAY);
        ui.label("Not used");
    });
}
