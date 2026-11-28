//! Window chrome, the four-tab main menu and screen routing.

use crate::geo;
use crate::gnss::{Receiver, Solution, WorkMode};
use crate::icons::{self, Icon, BLUE, RED};
use crate::model::{self, Point, PointKind, Project};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Margin, RichText, Sense, Stroke};
use std::sync::Arc;

pub const TITLE_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const TITLE_TEXT: Color32 = Color32::from_rgb(0xE5, 0xE9, 0xEC);
pub const PAGE_BG: Color32 = Color32::from_rgb(0xF2, 0xF3, 0xF5);
pub const TEXT: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
pub const GRAY_LINE: Color32 = Color32::from_rgb(0xC9, 0xCA, 0xCB);
pub const GREEN: Color32 = Color32::from_rgb(0x1E, 0xA3, 0x4A);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Server,
    Project,
    Device,
    Survey,
    Tools,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Main,
    ProjectManager,
    ProjectCreate,
    ProjectInfo,
    CoordSystem,
    PointLibrary,
    PointEdit(Option<usize>),
    ExportFile,
    ImportFile,
    CodeLibrary,
    SoftwareSettings,
    About,
    Communication,
    WorkMode(WorkMode),
    GpsStatus,
    DataLinkStatus,
    DeviceInfo,
    PointSurvey,
    PointStakeout,
    LineStakeout,
    SurveySettings,
    ToolConvert,
    ToolInverse,
    ToolForward,
    ToolArea,
    ToolAngle,
    ToolTwoLines,
    ToolOffset,
    ToolIntersect,
    ToolGreatCircle,
    Localization,
    ToolExtend,
    ToolAngleIntersect,
    ToolDistIntersect,
    ToolEqual,
    ToolVertical,
    ToolBisector,
    Compare,
}

impl Screen {
    pub fn title(&self) -> &'static str {
        match self {
            Screen::Main => "",
            Screen::ProjectManager => "Project Manager",
            Screen::ProjectCreate => "New Project",
            Screen::ProjectInfo => "Project Details",
            Screen::CoordSystem => "Coordinate System",
            Screen::PointLibrary => "Survey Point Database",
            Screen::PointEdit(None) => "Add Point",
            Screen::PointEdit(Some(_)) => "Point Details",
            Screen::ExportFile => "Export File",
            Screen::ImportFile => "Data Import",
            Screen::CodeLibrary => "Code Library",
            Screen::SoftwareSettings => "Software Settings",
            Screen::About => "About Software",
            Screen::Communication => "Communication",
            Screen::WorkMode(WorkMode::Rover) => "Rover",
            Screen::WorkMode(WorkMode::Base) => "Base",
            Screen::WorkMode(WorkMode::Static) => "Static",
            Screen::GpsStatus => "GPS Status",
            Screen::DataLinkStatus => "Data Link Status",
            Screen::DeviceInfo => "Device Information",
            Screen::PointSurvey => "Point Survey",
            Screen::PointStakeout => "Point Stakeout",
            Screen::LineStakeout => "Line Stakeout",
            Screen::SurveySettings => "Survey Settings",
            Screen::ToolConvert => "Coordinates Converter",
            Screen::ToolInverse => "Coordinate inverse calculation",
            Screen::ToolForward => "Coordinate positive calculation",
            Screen::ToolArea => "Perimeter and Area",
            Screen::ToolAngle => "Angle Converter",
            Screen::ToolTwoLines => "Two lines angle",
            Screen::ToolOffset => "Point line calculation",
            Screen::ToolIntersect => "Intersection calculation",
            Screen::ToolGreatCircle => "Great-circle distance",
            Screen::Localization => "Localization",
            Screen::ToolExtend => "Extend point calculation",
            Screen::ToolAngleIntersect => "Forward intersection",
            Screen::ToolDistIntersect => "Resection",
            Screen::ToolEqual => "Equal point calculation",
            Screen::ToolVertical => "Vertical distance calculation",
            Screen::ToolBisector => "Angle bisector",
            Screen::Compare => "Compared with the original",
        }
    }
}

pub struct MenuItem {
    pub label: &'static str,
    pub icon: Icon,
    pub screen: Screen,
}

pub fn menu_for(tab: Tab) -> Vec<MenuItem> {
    use Screen as S;
    let m = |label, icon, screen| MenuItem { label, icon, screen };
    match tab {
        Tab::Server => vec![],
        Tab::Project => vec![
            m("Project Manager", Icon::Folder, S::ProjectManager),
            m("Project Details", Icon::Info, S::ProjectInfo),
            m("Coordinate System", Icon::Globe, S::CoordSystem),
            m("Survey Point Database", Icon::Database, S::PointLibrary),
            m("Code Library", Icon::Code, S::CodeLibrary),
            m("Export File", Icon::Export, S::ExportFile),
            m("Data Import", Icon::Import, S::ImportFile),
            m("Software Settings", Icon::Gear, S::SoftwareSettings),
            m("About Software", Icon::About, S::About),
            m("Compared with the original", Icon::Info, S::Compare),
        ],
        Tab::Device => vec![
            m("Communication", Icon::Plug, S::Communication),
            m("Rover", Icon::Rover, S::WorkMode(WorkMode::Rover)),
            m("Base", Icon::Base, S::WorkMode(WorkMode::Base)),
            m("Static", Icon::Static, S::WorkMode(WorkMode::Static)),
            m("GPS Status", Icon::Satellite, S::GpsStatus),
            m("Data Link Status", Icon::Link, S::DataLinkStatus),
            m("Device Information", Icon::Device, S::DeviceInfo),
            m("Restart Positioning", Icon::Reset, S::Main),
        ],
        Tab::Survey => vec![
            m("Point Survey", Icon::Pin, S::PointSurvey),
            m("Point Stakeout", Icon::Stake, S::PointStakeout),
            m("Line Stakeout", Icon::LineStake, S::LineStakeout),
            m("Localization", Icon::Localize, S::Localization),
            m("Survey Settings", Icon::Settings2, S::SurveySettings),
        ],
        Tab::Tools => vec![
            m("Coordinates Converter", Icon::Convert, S::ToolConvert),
            m("Coordinate inverse calculation", Icon::Inverse, S::ToolInverse),
            m("Coordinate positive calculation", Icon::Forward, S::ToolForward),
            m("Perimeter and Area", Icon::Area, S::ToolArea),
            m("Angle Converter", Icon::Angle, S::ToolAngle),
            m("Two lines angle", Icon::TwoLines, S::ToolTwoLines),
            m("Point line calculation", Icon::Offset, S::ToolOffset),
            m("Intersection calculation", Icon::Intersect, S::ToolIntersect),
            m("Great-circle distance", Icon::Earth, S::ToolGreatCircle),
            m("Extend point calculation", Icon::Polyline, S::ToolExtend),
            m("Forward intersection", Icon::Elevation, S::ToolAngleIntersect),
            m("Resection", Icon::Calc, S::ToolDistIntersect),
            m("Equal point calculation", Icon::Polyline, S::ToolEqual),
            m("Vertical distance calculation", Icon::Offset, S::ToolVertical),
            m("Angle bisector", Icon::Angle, S::ToolBisector),
        ],
    }
}

/// A point typed in or picked from the project's points.
#[derive(Clone, Default)]
pub struct PtIn {
    pub n: String,
    pub e: String,
    pub z: String,
}

impl PtIn {
    pub fn get(&self) -> Option<(f64, f64, f64)> {
        let n = self.n.trim().parse().ok()?;
        let e = self.e.trim().parse().ok()?;
        let z = self.z.trim().parse().unwrap_or(0.0);
        Some((n, e, z))
    }
    pub fn set(&mut self, p: &Point) {
        self.n = format!("{:.4}", p.n);
        self.e = format!("{:.4}", p.e);
        self.z = format!("{:.4}", p.z);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SolLimit {
    FixedOnly,
    FloatUp,
    Any,
}

pub struct Settings {
    pub sol_limit: SolLimit,
    pub hrms_limit: f64,
    pub vrms_limit: f64,
    pub pdop_limit: f64,
    pub stake_tolerance: f64,
    pub dms_angles: bool,
    pub decimals: usize,
    pub show_names: bool,
    pub confirm_record: bool,
}

pub struct Forms {
    pub new_name: String,
    pub new_operator: String,
    pub new_remark: String,
    pub new_keep_coord: bool,
    pub cs: Option<geo::CoordSystem>,
    pub cs_ell_custom: bool,
    pub pt_name: String,
    pub pt_code: String,
    pub pt_n: String,
    pub pt_e: String,
    pub pt_z: String,
    pub filter: String,
    pub new_code: String,
    pub export_format: usize,
    pub export_msg: String,
    pub import_path: String,
    pub import_msg: String,
    pub conn_type: usize,
    pub maker: usize,
    pub cors_host: String,
    pub cors_port: String,
    pub cors_mount: String,
    pub cors_user: String,
    pub cors_pass: String,
    pub radio_channel: usize,
    pub static_interval: usize,
    pub static_name: String,
    pub static_recording: bool,
    pub static_started: f64,
    pub base_started: bool,
    pub gps_tab: usize,
    // survey
    pub survey_name: String,
    pub survey_code: String,
    pub survey_ant: String,
    pub survey_type: usize,
    pub current_feature: Option<usize>,
    pub stake_target: String,
    pub line_a: String,
    pub line_b: String,
    // tools
    pub conv_dir: usize,
    pub conv_b: String,
    pub conv_l: String,
    pub conv_h: String,
    pub conv_pt: PtIn,
    pub p1: PtIn,
    pub p2: PtIn,
    pub p3: PtIn,
    pub p4: PtIn,
    pub az: String,
    pub dist: String,
    pub dz: String,
    pub save_name: String,
    pub area_pts: Vec<String>,
    pub area_pick: String,
    pub angle_in: String,
    pub angle_unit: usize,
    pub station: String,
    pub offset: String,
    pub gc: [String; 4],
    pub loc_pairs: Vec<(String, String)>,
    pub loc_known: String,
    pub loc_meas: String,
    pub loc_height: bool,
    pub left_side: bool,
    pub dist2: String,
    pub angle2: String,
    pub parts: String,
}

impl Default for Forms {
    fn default() -> Self {
        Self {
            new_name: model::today_name(),
            new_operator: String::new(),
            new_remark: String::new(),
            new_keep_coord: true,
            cs: None,
            cs_ell_custom: false,
            pt_name: String::new(),
            pt_code: String::new(),
            pt_n: String::new(),
            pt_e: String::new(),
            pt_z: String::new(),
            filter: String::new(),
            new_code: String::new(),
            export_format: 0,
            export_msg: String::new(),
            import_path: String::new(),
            import_msg: String::new(),
            conn_type: 3,
            maker: 0,
            cors_host: "cors.example.net".into(),
            cors_port: "2101".into(),
            cors_mount: "RTCM3".into(),
            cors_user: String::new(),
            cors_pass: String::new(),
            radio_channel: 1,
            static_interval: 1,
            static_name: "0001".into(),
            static_recording: false,
            static_started: 0.0,
            base_started: false,
            gps_tab: 0,
            survey_name: String::new(),
            survey_code: String::new(),
            survey_ant: "1.800".into(),
            survey_type: 0,
            current_feature: None,
            stake_target: String::new(),
            line_a: String::new(),
            line_b: String::new(),
            conv_dir: 0,
            conv_b: String::new(),
            conv_l: String::new(),
            conv_h: String::new(),
            conv_pt: PtIn::default(),
            p1: PtIn::default(),
            p2: PtIn::default(),
            p3: PtIn::default(),
            p4: PtIn::default(),
            az: String::new(),
            dist: String::new(),
            dz: "0".into(),
            save_name: String::new(),
            area_pts: Vec::new(),
            area_pick: String::new(),
            angle_in: "123.4530".into(),
            angle_unit: 0,
            station: String::new(),
            offset: String::new(),
            gc: [String::new(), String::new(), String::new(), String::new()],
            loc_pairs: Vec::new(),
            loc_known: String::new(),
            loc_meas: String::new(),
            loc_height: true,
            left_side: true,
            dist2: String::new(),
            angle2: String::new(),
            parts: "4".into(),
        }
    }
}

pub struct MapView {
    pub center: Option<(f64, f64)>,
    pub px_per_m: f32,
    pub follow: bool,
}

pub struct App {
    pub tab: Tab,
    pub stack: Vec<Screen>,
    pub project: Project,
    pub recv: Receiver,
    pub settings: Settings,
    pub f: Forms,
    pub map: MapView,
    pub toast: Option<(String, f64)>,
    pub confirm_delete: Option<usize>,
    pub time: f64,
    pub screenshot: Option<ScreenshotJob>,
    pub srv: crate::server::Srv,
}

pub struct ScreenshotJob {
    pub path: std::path::PathBuf,
    pub frames: u32,
    pub requested: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<std::path::PathBuf>) -> Self {
        setup_style(&cc.egui_ctx);
        let mut recv = Receiver::new();
        // Open the last project, or start one where the demo receiver is.
        let last = std::fs::read_to_string(model::last_project_file()).ok();
        let mut project = last
            .as_deref()
            .and_then(|n| model::load_project(n.trim()))
            .unwrap_or_else(|| {
                Project::new(&model::today_name(), geo::CoordSystem::for_location(recv.lat, recv.lon))
            });
        if screenshot.is_some() {
            // a check run always shows the same fresh state and never touches saved projects
            project = Project::new("Default", geo::CoordSystem::for_location(recv.lat, recv.lon));
            recv.connect();
            for _ in 0..80 {
                recv.step(0.1);
            }
        }
        if screenshot.is_some() && std::env::var("ESD_START").is_ok() {
            // sample points so a check picture of the map has something on it
            let cs = project.coord.clone();
            let (n0, e0, z0) = cs.to_grid(recv.lat, recv.lon, recv.h);
            for (i, (dn, de)) in [(12.0, -8.0), (18.0, 6.0), (4.0, 15.0), (-6.0, 4.0)].iter().enumerate() {
                let (n, e, z) = (n0 + dn, e0 + de, z0 - 1.8 + i as f64 * 0.1);
                let (lat, lon, h) = cs.to_geo(n, e, z);
                project.points.push(Point {
                    name: format!("PT{}", i + 1), code: "BM".into(), n, e, z, lat, lon, h,
                    antenna_height: 1.8, solution: Solution::Fixed, hrms: 0.008, vrms: 0.015, pdop: 1.6,
                    sats: 24, time: model::now_string(), kind: PointKind::Survey,
                });
            }
            project.next_index = 5;
        }
        let mut f = Forms::default();
        f.survey_name = project.next_name();
        f.survey_ant = format!("{:.3}", project.antenna_height);
        let start = std::env::var("ESD_START").ok();
        let mut app = Self {
            tab: Tab::Server,
            stack: vec![Screen::Main],
            project,
            recv,
            settings: Settings {
                sol_limit: SolLimit::FixedOnly,
                hrms_limit: 0.05,
                vrms_limit: 0.08,
                pdop_limit: 6.0,
                stake_tolerance: 0.05,
                dms_angles: true,
                decimals: 3,
                show_names: true,
                confirm_record: false,
            },
            f,
            map: MapView { center: None, px_per_m: 8.0, follow: true },
            toast: None,
            confirm_delete: None,
            time: 0.0,
            screenshot: screenshot.map(|path| ScreenshotJob { path, frames: 0, requested: false }),
            srv: crate::server::Srv::new(),
        };
        if app.screenshot.is_none() && !app.srv.cfg.token.trim().is_empty() {
            app.srv.connect();
        }
        match start.as_deref() {
            Some("survey") => app.open(Screen::PointSurvey),
            Some("stakeout") => app.open(Screen::PointStakeout),
            Some("gps") => app.open(Screen::GpsStatus),
            Some("compare") => app.open(Screen::Compare),
            Some("localization") => app.open(Screen::Localization),
            Some("tools") => app.tab = Tab::Tools,
            Some("device") => app.tab = Tab::Device,
            _ => {}
        }
        app
    }

    pub fn screen(&self) -> Screen {
        self.stack.last().cloned().unwrap_or(Screen::Main)
    }

    pub fn open(&mut self, s: Screen) {
        self.prepare(&s);
        self.stack.push(s);
    }

    pub fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), self.time + 2.5));
    }

    pub fn save(&mut self) {
        if self.screenshot.is_some() {
            return;
        }
        match model::save_project(&self.project) {
            Ok(_) => {
                let _ = std::fs::write(model::last_project_file(), &self.project.name);
            }
            Err(e) => self.toast(format!("Save failed: {e}")),
        }
    }

    pub fn fmt(&self, v: f64) -> String {
        format!("{:.*}", self.settings.decimals, v)
    }

    pub fn fmt_angle(&self, deg: f64) -> String {
        if self.settings.dms_angles {
            geo::dms(deg, 2)
        } else {
            format!("{:.6}°", deg)
        }
    }

    /// Current antenna-phase-centre position reduced to the ground mark by the pole height.
    pub fn current_grid(&self) -> (f64, f64, f64) {
        let ant: f64 = self.f.survey_ant.trim().parse().unwrap_or(self.project.antenna_height);
        let (n, e, z) = self.project.coord.to_grid(self.recv.lat, self.recv.lon, self.recv.h);
        (n, e, z - ant)
    }

    fn prepare(&mut self, s: &Screen) {
        match s {
            Screen::CoordSystem => {
                self.f.cs = Some(self.project.coord.clone());
                self.f.cs_ell_custom = !geo::Ellipsoid::presets().iter().any(|e| *e == self.project.coord.target);
            }
            Screen::PointEdit(Some(i)) => {
                if let Some(p) = self.project.points.get(*i) {
                    self.f.pt_name = p.name.clone();
                    self.f.pt_code = p.code.clone();
                    self.f.pt_n = format!("{:.4}", p.n);
                    self.f.pt_e = format!("{:.4}", p.e);
                    self.f.pt_z = format!("{:.4}", p.z);
                }
            }
            Screen::PointEdit(None) => {
                self.f.pt_name = self.project.next_name();
                self.f.pt_code.clear();
                let (n, e, z) = self.current_grid();
                self.f.pt_n = format!("{:.4}", n);
                self.f.pt_e = format!("{:.4}", e);
                self.f.pt_z = format!("{:.4}", z);
            }
            Screen::ProjectCreate => {
                self.f.new_name = model::today_name();
                self.f.new_operator.clear();
                self.f.new_remark.clear();
            }
            Screen::PointSurvey | Screen::PointStakeout | Screen::LineStakeout => {
                self.map.follow = true;
                self.f.survey_name = self.project.next_name();
                if self.f.stake_target.is_empty() {
                    if let Some(p) = self.project.points.first() {
                        self.f.stake_target = p.name.clone();
                    }
                }
                if self.f.line_a.is_empty() && self.project.points.len() >= 2 {
                    self.f.line_a = self.project.points[0].name.clone();
                    self.f.line_b = self.project.points[1].name.clone();
                }
            }
            _ => {}
        }
    }

    /// Record the current position as a survey point, applying the survey settings' limits.
    pub fn record_point(&mut self, kind: PointKind) -> bool {
        let r = &self.recv;
        if !r.connected {
            self.toast("No device connected. Open Device > Communication.");
            return false;
        }
        let ok_sol = match self.settings.sol_limit {
            SolLimit::FixedOnly => r.solution == Solution::Fixed,
            SolLimit::FloatUp => r.solution.rank() >= Solution::Float.rank(),
            SolLimit::Any => r.solution.rank() >= Solution::Single.rank(),
        };
        if !ok_sol {
            let msg = format!("Solution is {}: it doesn't meet the record limit.", r.solution.label());
            self.toast(msg);
            return false;
        }
        if r.hrms > self.settings.hrms_limit || r.vrms > self.settings.vrms_limit {
            let msg = format!("HRMS/VRMS {:.3}/{:.3} exceed the limit.", r.hrms, r.vrms);
            self.toast(msg);
            return false;
        }
        if r.pdop > self.settings.pdop_limit {
            self.toast("PDOP exceeds the limit.");
            return false;
        }
        let name = if self.f.survey_name.trim().is_empty() { self.project.next_name() } else { self.f.survey_name.trim().to_string() };
        if self.project.find(&name).is_some() {
            self.toast(format!("Point name {name} already exists."));
            return false;
        }
        let ant: f64 = self.f.survey_ant.trim().parse().unwrap_or(self.project.antenna_height);
        self.project.antenna_height = ant;
        let (n, e, z) = self.current_grid();
        let p = Point {
            name: name.clone(),
            code: self.f.survey_code.trim().to_string(),
            n,
            e,
            z,
            lat: r.lat,
            lon: r.lon,
            h: r.h - ant,
            antenna_height: ant,
            solution: r.solution,
            hrms: r.hrms,
            vrms: r.vrms,
            pdop: r.pdop,
            sats: r.sats_used() as u32,
            time: model::now_string(),
            kind,
        };
        self.project.points.push(p);
        if self.f.survey_type > 0 && kind == PointKind::Survey {
            let fi = match self.f.current_feature {
                Some(i) if i < self.project_features_len() => i,
                _ => {
                    let closed = self.f.survey_type == 2;
                    self.features_mut().push(Feature { closed, points: Vec::new() });
                    self.project_features_len() - 1
                }
            };
            self.f.current_feature = Some(fi);
            self.features_mut()[fi].points.push(name.clone());
        }
        self.project.advance_name(&name);
        self.f.survey_name = self.project.next_name();
        self.save();
        self.toast(format!("Point {name} saved"));
        true
    }

    fn project_features_len(&self) -> usize {
        self.project_features().len()
    }
}

pub use crate::model::Feature;

impl App {
    pub fn project_features(&self) -> &Vec<Feature> {
        &self.project.features
    }
    pub fn features_mut(&mut self) -> &mut Vec<Feature> {
        &mut self.project.features
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = Color32::WHITE;
    style.visuals.window_fill = Color32::WHITE;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = Color32::from_rgb(0xCF, 0xDE, 0xFD);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, BLUE);
    style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xEC, 0xEE, 0xF1);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xDD, 0xE6, 0xFB);
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size.y = 28.0;
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(14.0));
    ctx.set_style(style);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.time = self.srv.clock.elapsed().as_secs_f64();
        for msg in self.srv.tick(self.time) {
            self.toast(msg);
        }

        let screen = self.screen();
        if screen == Screen::Main {
            self.main_title_bar(ctx);
            self.tab_bar(ctx);
            if self.tab == Tab::Server {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(PAGE_BG).inner_margin(Margin::same(14)))
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.ui_server(ui));
                    });
            } else {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin::same(12)))
                    .show(ctx, |ui| self.menu_grid(ui));
            }
        } else {
            self.sub_title_bar(ctx, &screen);
            self.show_screen(ctx, &screen);
        }
        self.draw_toast(ctx);
        self.screenshot_tick(ctx);
        // the server is polled every few seconds; no need to redraw at full frame rate
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

impl App {
    fn handle_walk_keys(&mut self, ctx: &egui::Context, dt: f64) {
        let s = self.screen();
        if !matches!(s, Screen::PointSurvey | Screen::PointStakeout | Screen::LineStakeout) {
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let speed = if ctx.input(|i| i.modifiers.shift) { 0.25 } else { 1.5 };
        let (mut dn, mut de) = (0.0, 0.0);
        ctx.input(|i| {
            if i.key_down(egui::Key::ArrowUp) { dn += 1.0; }
            if i.key_down(egui::Key::ArrowDown) { dn -= 1.0; }
            if i.key_down(egui::Key::ArrowRight) { de += 1.0; }
            if i.key_down(egui::Key::ArrowLeft) { de -= 1.0; }
        });
        self.recv.walk_n += dn * speed * dt;
        self.recv.walk_e += de * speed * dt;
    }

    fn main_title_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("title")
            .exact_height(56.0)
            .frame(egui::Frame::new().fill(TITLE_BG).inner_margin(Margin::symmetric(8, 0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    // drawer button
                    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    let st = Stroke::new(2.0_f32, TITLE_TEXT);
                    for k in 0..3 {
                        let y = r.center().y - 7.0 + k as f32 * 7.0;
                        ui.painter().line_segment([pos2(r.left() + 10.0, y), pos2(r.right() - 10.0, y)], st);
                    }
                    if resp.clicked() {
                        self.open(Screen::About);
                    }
                    ui.label(RichText::new(&self.project.name).color(TITLE_TEXT).size(16.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.status_cluster(ui);
                    });
                });
            });
        // shadow under the title bar
        egui::TopBottomPanel::top("shadow")
            .exact_height(2.0)
            .frame(egui::Frame::new().fill(GRAY_LINE))
            .show_separator_line(false)
            .show(ctx, |_| {});
    }

    /// Server status shown in every title bar: connection, rovers online, rovers Fixed.
    pub fn status_cluster(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(vec2(320.0, 48.0), Sense::click());
        let p = ui.painter();
        let font = FontId::proportional(13.0);
        let (top, bot) = (rect.center().y - 9.0, rect.center().y + 9.0);
        let online: Vec<&serde_json::Value> = self
            .srv
            .rovers
            .iter()
            .filter(|r| r["seconds_ago"].as_i64().unwrap_or(9999) < 15)
            .collect();
        let fixed = online.iter().filter(|r| r["solution"].as_i64() == Some(4)).count();
        let ok = self.srv.connected();
        let dot = if ok { Color32::from_rgb(0x4C, 0xD9, 0x64) } else { Color32::from_rgb(0xFF, 0x7A, 0x45) };
        p.circle_filled(pos2(rect.left() + 12.0, rect.center().y), 6.0, dot);
        let x = rect.left() + 26.0;
        let line1 = if ok { format!("Server · {}", self.srv.me_name) } else { "Server belum terhubung".to_string() };
        p.text(pos2(x, top), Align2::LEFT_CENTER, line1, font.clone(), TITLE_TEXT);
        let rovers = self.srv.accounts.iter().filter(|a| a["role"].as_str() == Some("rover")).count();
        let line2 = if ok {
            format!("Rover online {}/{} · Fixed {}", online.len(), rovers.max(online.len()), fixed)
        } else {
            "Buka tab Server > Akun & Koneksi".to_string()
        };
        p.text(pos2(x, bot), Align2::LEFT_CENTER, line2, font, TITLE_TEXT);
        if resp.clicked() {
            self.stack.truncate(1);
            self.tab = Tab::Server;
        }
    }

    fn sub_title_bar(&mut self, ctx: &egui::Context, screen: &Screen) {
        egui::TopBottomPanel::top("subtitle")
            .exact_height(56.0)
            .frame(egui::Frame::new().fill(TITLE_BG).inner_margin(Margin::symmetric(4, 0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
                    let st = Stroke::new(2.5_f32, Color32::WHITE);
                    let c = r.center();
                    ui.painter().line_segment([c + vec2(5.0, -10.0), c + vec2(-5.0, 0.0)], st);
                    ui.painter().line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 10.0)], st);
                    if resp.clicked() {
                        self.back();
                    }
                    let (div, _) = ui.allocate_exact_size(vec2(1.0, 32.0), Sense::hover());
                    ui.painter().rect_filled(div, 0.0, Color32::from_rgb(0x2B, 0x2B, 0x2B));
                    ui.add_space(8.0);
                    ui.label(RichText::new(screen.title()).color(Color32::WHITE).size(20.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.status_cluster(ui);
                    });
                });
            });
        egui::TopBottomPanel::top("subshadow")
            .exact_height(2.0)
            .frame(egui::Frame::new().fill(GRAY_LINE))
            .show_separator_line(false)
            .show(ctx, |_| {});
    }

    fn tab_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("tabs")
            .exact_height(64.0)
            .frame(egui::Frame::new().fill(TITLE_BG))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let tabs = [(Tab::Server, "Server"), (Tab::Project, "Project"), (Tab::Tools, "Tools")];
                let w = full.width() / tabs.len() as f32;
                for (i, (tab, label)) in tabs.iter().enumerate() {
                    let r = egui::Rect::from_min_size(pos2(full.left() + w * i as f32, full.top()), vec2(w, full.height()));
                    let resp = ui.interact(r, ui.id().with(("tab", i)), Sense::click());
                    let sel = self.tab == *tab;
                    let col = if sel { Color32::from_rgb(0x4F, 0x8A, 0xFF) } else { Color32::WHITE };
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0x3E, 0x3E, 0x3E));
                    }
                    tab_glyph(ui.painter(), pos2(r.center().x, r.top() + 22.0), *tab, col);
                    ui.painter().text(pos2(r.center().x, r.bottom() - 15.0), Align2::CENTER_CENTER, *label, FontId::proportional(14.0), col);
                    if resp.clicked() {
                        self.tab = *tab;
                    }
                }
            });
    }

    fn menu_grid(&mut self, ui: &mut egui::Ui) {
        let items = menu_for(self.tab);
        let cell_w = 150.0;
        let cols = ((ui.available_width() / cell_w).floor() as usize).clamp(2, 8);
        let cw = ui.available_width() / cols as f32;
        let mut clicked: Option<usize> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for row in items.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (j, it) in row.1.iter().enumerate() {
                        let idx = row.0 * cols + j;
                        let (r, resp) = ui.allocate_exact_size(vec2(cw, 132.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r.shrink(4.0), 6.0, Color32::from_rgb(0xF0, 0xF4, 0xFE));
                        }
                        let icon_r = egui::Rect::from_center_size(pos2(r.center().x, r.top() + 46.0), vec2(64.0, 64.0));
                        icons::draw(ui.painter(), icon_r, it.icon);
                        let galley = ui.painter().layout(
                            it.label.to_string(),
                            FontId::proportional(15.0),
                            TEXT,
                            cw - 16.0,
                        );
                        let gpos = pos2(r.center().x - galley.size().x / 2.0, r.top() + 86.0);
                        ui.painter().galley(gpos, galley, TEXT);
                        if resp.clicked() {
                            clicked = Some(idx);
                        }
                    }
                });
            }
        });
        if let Some(i) = clicked {
            let it = &items[i];
            if it.label == "Restart Positioning" {
                if self.recv.connected {
                    self.recv.reset_position();
                    self.toast("Positioning restarted");
                } else {
                    self.toast("No device connected.");
                }
            } else {
                let s = it.screen.clone();
                self.open(s);
            }
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        if let Some((msg, until)) = self.toast.clone() {
            if self.time > until {
                self.toast = None;
                return;
            }
            egui::Area::new(egui::Id::new("toast"))
                .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -90.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(40, 40, 40, 230))
                        .corner_radius(16.0)
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).color(Color32::WHITE));
                        });
                });
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let mut done: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.raw.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    done = Some(image.clone());
                }
            }
        });
        let Some(job) = self.screenshot.as_mut() else { return };
        if let Some(img) = done {
            let [w, h] = img.size;
            let mut buf = Vec::with_capacity(w * h * 4);
            for c in &img.pixels {
                buf.extend_from_slice(&[c.r(), c.g(), c.b(), c.a()]);
            }
            if let Some(parent) = job.path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match image::save_buffer(&job.path, &buf, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(_) => eprintln!("saved screenshot to {}", job.path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        job.frames += 1;
        if job.frames >= 120 && !job.requested {
            job.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if job.frames > 600 {
            eprintln!("screenshot never arrived");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn show_screen(&mut self, ctx: &egui::Context, screen: &Screen) {
        match screen {
            Screen::PointSurvey | Screen::PointStakeout | Screen::LineStakeout => {
                self.survey_screen(ctx, screen);
                return;
            }
            _ => {}
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAGE_BG).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    match screen {
                        Screen::ProjectManager => self.ui_project_manager(ui),
                        Screen::ProjectCreate => self.ui_project_create(ui),
                        Screen::ProjectInfo => self.ui_project_info(ui),
                        Screen::CoordSystem => self.ui_coord_system(ui),
                        Screen::PointLibrary => self.ui_point_library(ui),
                        Screen::PointEdit(i) => self.ui_point_edit(ui, *i),
                        Screen::ExportFile => self.ui_export(ui),
                        Screen::ImportFile => self.ui_import(ui),
                        Screen::CodeLibrary => self.ui_code_library(ui),
                        Screen::SoftwareSettings => self.ui_software_settings(ui),
                        Screen::About => self.ui_about(ui),
                        Screen::Communication => self.ui_communication(ui),
                        Screen::WorkMode(m) => self.ui_work_mode(ui, *m),
                        Screen::GpsStatus => self.ui_gps_status(ui),
                        Screen::DataLinkStatus => self.ui_datalink(ui),
                        Screen::DeviceInfo => self.ui_device_info(ui),
                        Screen::SurveySettings => self.ui_survey_settings(ui),
                        Screen::ToolConvert => self.ui_tool_convert(ui),
                        Screen::ToolInverse => self.ui_tool_inverse(ui),
                        Screen::ToolForward => self.ui_tool_forward(ui),
                        Screen::ToolArea => self.ui_tool_area(ui),
                        Screen::ToolAngle => self.ui_tool_angle(ui),
                        Screen::ToolTwoLines => self.ui_tool_two_lines(ui),
                        Screen::ToolOffset => self.ui_tool_offset(ui),
                        Screen::ToolIntersect => self.ui_tool_intersect(ui),
                        Screen::ToolGreatCircle => self.ui_tool_great_circle(ui),
                        Screen::Localization => self.ui_localization(ui),
                        Screen::ToolExtend => self.ui_tool_extend(ui),
                        Screen::ToolAngleIntersect => self.ui_tool_angle_intersect(ui),
                        Screen::ToolDistIntersect => self.ui_tool_dist_intersect(ui),
                        Screen::ToolEqual => self.ui_tool_equal(ui),
                        Screen::ToolVertical => self.ui_tool_vertical(ui),
                        Screen::ToolBisector => self.ui_tool_bisector(ui),
                        Screen::Compare => self.ui_compare(ui),
                        _ => {}
                    }
                });
            });
    }
}

fn tab_glyph(p: &egui::Painter, c: egui::Pos2, tab: Tab, col: Color32) {
    let st = Stroke::new(2.0_f32, col);
    match tab {
        Tab::Server => {
            for k in 0..3 {
                let r = egui::Rect::from_center_size(c + vec2(0.0, -8.0 + k as f32 * 8.0), vec2(22.0, 6.0));
                p.rect_stroke(r, 1.5, st, egui::StrokeKind::Middle);
                p.circle_filled(r.right_center() - vec2(4.0, 0.0), 1.2, col);
            }
        }
        Tab::Project => {
            let pts = vec![c + vec2(-11.0, -1.0), c + vec2(0.0, -11.0), c + vec2(11.0, -1.0)];
            p.add(egui::Shape::line(pts, st));
            p.rect_stroke(egui::Rect::from_min_max(c + vec2(-8.0, -2.0), c + vec2(8.0, 11.0)), 0.0, st, egui::StrokeKind::Middle);
        }
        Tab::Device => {
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, 12.0)], st);
            p.add(egui::Shape::ellipse_stroke(c + vec2(0.0, -7.0), vec2(9.0, 4.0), st));
            p.line_segment([c + vec2(-6.0, 12.0), c + vec2(6.0, 12.0)], st);
        }
        Tab::Survey => {
            p.circle_stroke(c + vec2(0.0, -4.0), 7.0, st);
            p.line_segment([c + vec2(0.0, 3.0), c + vec2(0.0, 12.0)], st);
            p.circle_filled(c + vec2(0.0, -4.0), 2.5, col);
        }
        Tab::Tools => {
            p.rect_stroke(egui::Rect::from_center_size(c, vec2(20.0, 22.0)), 2.0, st, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(-5.0, -4.0), c + vec2(5.0, -4.0)], st);
            p.line_segment([c + vec2(0.0, -9.0), c + vec2(0.0, 1.0)], st);
            p.line_segment([c + vec2(-5.0, 6.0), c + vec2(5.0, 6.0)], st);
        }
    }
}

// ---------- small shared widgets ----------

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xE2, 0xE4, 0xE8)))
        .corner_radius(6.0)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).color(Color32::from_rgb(0x70, 0x74, 0x7A)).size(13.0));
    ui.add_space(2.0);
}

pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE).size(15.0)).fill(BLUE).min_size(vec2(110.0, 34.0)))
}

pub fn danger(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(RED).min_size(vec2(90.0, 34.0)))
}

pub fn field(ui: &mut egui::Ui, label: &str, value: &mut String) -> egui::Response {
    ui.label(label);
    let r = ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
    ui.end_row();
    r
}

pub fn value_row(ui: &mut egui::Ui, label: &str, value: impl Into<String>) {
    ui.label(RichText::new(label).color(Color32::from_rgb(0x70, 0x74, 0x7A)));
    ui.label(RichText::new(value.into()).strong());
    ui.end_row();
}

pub fn parse(s: &str) -> Option<f64> {
    s.trim().parse().ok()
}
