//! App state and the actions behind menus, toolbar and the function chooser.
//! The panels, graphics and dialogs are drawn in ui.rs.

use crate::files;
use crate::model::*;
use crate::view::*;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::path::PathBuf;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tool {
    Select,
    Digitise,
    Measure,
    Pan,
    Rotate,
    ZoomBox,
    MovePoint,
    InsertPoint,
    Break,
    Angle,
    /// an Edit toolbar function is running (see edit.rs)
    Edit,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Digitise => "Digitise",
            Tool::Measure => "Measure",
            Tool::Pan => "Pan",
            Tool::Rotate => "Rotate",
            Tool::ZoomBox => "Zoom window",
            Tool::MovePoint => "Move point",
            Tool::InsertPoint => "Insert point",
            Tool::Break => "Break segment",
            Tool::Angle => "Angle",
            Tool::Edit => "Edit",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sel {
    pub layer: usize,
    pub seg: usize,
    pub pt: usize,
}

pub struct NavEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

pub struct DtmDlg {
    pub layer: usize,
    pub breaklines: bool,
    pub boundary: u32,
}
pub struct ContourDlg {
    pub layer: usize,
    pub interval: f64,
    pub zmin: f64,
    pub zmax: f64,
}
pub struct VolDlg {
    pub layer: usize,
    pub z: f64,
    pub result: String,
}
pub struct CutFillDlg {
    /// first DTM (before) and second DTM (after)
    pub a: usize,
    pub b: usize,
    /// boundary layer (None = everywhere both surfaces exist) and string number
    pub bdy: Option<usize>,
    pub bdy_string: u32,
    pub density: f64,
    pub results: Vec<crate::volume::SegVolume>,
    pub seconds: f64,
}pub struct SaveDlg {
    pub layer: usize,
    pub name: String,
}
pub struct RenumDlg {
    pub sel: Sel,
    pub to: u32,
    pub whole_string: bool,
}
pub struct MoveDlg {
    pub layer: usize,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}
pub struct Report {
    pub title: String,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub struct App {
    pub layers: Vec<Layer>,
    pub active: usize,
    pub cam: Camera,
    pub need_fit: bool,
    /// zoom to this layer only (a newly opened file), as the original rescales to it
    pub fit_only: Option<usize>,
    pub view3d: bool,
    pub tool: Tool,
    pub sel: Option<Sel>,
    pub digit_string: u32,
    pub digit_z: f64,
    pub digitising: Option<(usize, usize)>,
    pub measure: Vec<P3>,
    pub messages: Vec<String>,
    pub chooser: String,
    pub cursor: Option<P3>,
    pub hover: Option<Sel>,
    pub folder: PathBuf,
    pub nav_filter: usize,
    pub tree: crate::nav::NavTree,
    pub dig: crate::digitiser::DigState,
    pub edit: crate::edit::EditState,
    /// default drawing styles: the program's styles.ssi when found, else the built-in copy
    pub styles_default: std::rc::Rc<crate::styles::StyleSet>,
    /// a styles file chosen for all layers (Display menu)
    pub styles_override: Option<std::rc::Rc<crate::styles::StyleSet>>,
    pub style_cache: std::collections::HashMap<PathBuf, std::rc::Rc<crate::styles::StyleSet>>,
    pub legend: bool,
    /// what the graphics card draws (surfaces and very large string layers)
    pub gpu: crate::gpu::Shared,
    pub gpu_origin: Option<[f64; 3]>,
    pub gpu_radius: f64,
    /// pointer and view when the point under the pointer was last looked up
    pub hover_sig: Option<(Pos2, [f64; 6])>,
    pub nav_sel: Option<PathBuf>,
    pub preview: Option<(PathBuf, Layer)>,
    pub black_bg: bool,
    pub cursor_style: CursorStyle,
    /// A long job (DTM, contours, volumes) waiting one frame so the busy cursor shows first.
    pub armed: Option<&'static str>,
    pub armed_wait: u8,
    pub show_markers: bool,
    pub show_x: bool,
    pub show_y: bool,
    pub show_z: bool,
    pub show_grid: bool,
    pub lighting: bool,
    /// DTM face transparency, percent ("Transp." on the toolbar)
    pub transp: f32,
    pub pending_image: Option<PathBuf>,
    pub moving: Option<Sel>,
    pub box_start: Option<Pos2>,
    pub show_numbers: bool,
    pub show_desc: bool,
    pub renaming: Option<(usize, String)>,
    pub dlg_dtm: Option<DtmDlg>,
    pub dlg_contour: Option<ContourDlg>,
    pub dlg_vol: Option<VolDlg>,
    pub dlg_cf: Option<CutFillDlg>,
    pub dlg_save: Option<SaveDlg>,
    pub dlg_renum: Option<RenumDlg>,
    pub dlg_move: Option<MoveDlg>,
    pub report: Option<Report>,
    pub about: bool,
    pub shot: Option<PathBuf>,
    pub frames: u32,
    pub shot_sent: bool,
    pub last_rect: Rect,
}

/// How the pointer looks over the graphics area. The original's default setting is
/// "graphics cursor" = crosshair, with "pointer cursor" = arrow elsewhere (function 0x141266780).
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum CursorStyle {
    Crosshair,
    FullCrosshair,
    Arrow,
}

impl CursorStyle {
    pub fn label(&self) -> &'static str {
        match self {
            CursorStyle::Crosshair => "Crosshair (default)",
            CursorStyle::FullCrosshair => "Full-screen crosshair",
            CursorStyle::Arrow => "Arrow",
        }
    }
}

pub const NAV_FILTERS: [&str; 3] = ["All Files (*.*)", "String files (*.str)", "DTM files (*.dtm)"];

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>, open: Vec<PathBuf>, demo3d: bool) -> Self {
        let mut v = egui::Visuals::light();
        v.panel_fill = Color32::from_rgb(240, 240, 240);
        v.window_fill = Color32::from_rgb(248, 248, 248);
        cc.egui_ctx.set_visuals(v);
        let folder = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut app = Self {
            layers: vec![Layer::new("main graphics layer"), sample_pit()],
            active: 1,
            cam: Camera::default(),
            need_fit: true,
            fit_only: None,
            view3d: false,
            tool: Tool::Select,
            sel: None,
            digit_string: 1,
            digit_z: 0.0,
            digitising: None,
            measure: Vec::new(),
            messages: Vec::new(),
            chooser: String::new(),
            cursor: None,
            hover: None,
            folder,
            nav_filter: 0,
            tree: Default::default(),
            dig: Default::default(),
            edit: Default::default(),
            styles_default: std::rc::Rc::new(
                crate::styles::program_style_dirs()
                    .iter()
                    .find_map(|d| crate::styles::StyleSet::load(&d.join("styles.ssi")))
                    .unwrap_or_else(crate::styles::StyleSet::builtin),
            ),
            styles_override: None,
            style_cache: Default::default(),
            legend: false,
            gpu: Default::default(),
            gpu_origin: None,
            gpu_radius: 1.0,
            hover_sig: None,
            nav_sel: None,
            preview: None,
            black_bg: true,
            cursor_style: CursorStyle::Crosshair,
            armed: None,
            armed_wait: 0,
            show_markers: false,
            show_x: false,
            show_y: false,
            show_z: false,
            show_grid: false,
            lighting: true,
            transp: 0.0,
            pending_image: None,
            moving: None,
            box_start: None,
            show_numbers: false,
            show_desc: false,
            renaming: None,
            dlg_dtm: None,
            dlg_contour: None,
            dlg_vol: None,
            dlg_cf: None,
            dlg_save: None,
            dlg_renum: None,
            dlg_move: None,
            report: None,
            about: false,
            shot,
            frames: 0,
            shot_sent: false,
            last_rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
        };
        app.nav_init();
        app.msg("Strata Studio ready. Type a function name in the function chooser below, or use the menus.");
        app.msg("Processing sample_pit.str");
        app.msg("Drawing commencing - Please wait");
        let e = app.layers[1].extents();
        app.digit_z = e.max.z;
        for p in open {
            app.open_file(&p);
        }
        if demo3d {
            if let Ok(r) = crate::surface::create_dtm(&app.layers[1].segments, true, Some(12)) {
                app.layers[1].dtm = Some(r.dtm);
                app.layers[1].colour_by_z = true;
            }
            app.set_3d();
        }
        app
    }

    /// True when the long job `what` should run now. A button press arms it; one frame
    /// passes first so the busy (hourglass) cursor is already showing while it works.
    pub fn take_armed(&mut self, what: &'static str) -> bool {
        if self.armed != Some(what) {
            return false;
        }
        if self.armed_wait > 0 {
            self.armed_wait -= 1;
            return false;
        }
        self.armed = None;
        true
    }

    pub fn msg(&mut self, s: impl Into<String>) {
        let s = s.into();
        for l in s.lines() {
            self.messages.push(l.to_string());
        }
        if self.messages.len() > 2000 {
            let n = self.messages.len() - 2000;
            self.messages.drain(0..n);
        }
    }

    pub fn open_file(&mut self, p: &PathBuf) {
        match files::load_layer(p) {
            Ok(l) => {
                let name = l.name.clone();
                let segs = l.segments.len();
                let pts = l.point_count();
                let tris = l.dtm.as_ref().map(|d| d.tris.len()).unwrap_or(0);
                self.msg(format!("Processing {}", name));
                self.msg(format!(
                    "{} segments, {} points{}",
                    segs,
                    pts,
                    if tris > 0 { format!(", {} triangles", tris) } else { String::new() }
                ));
                self.msg("Drawing commencing - Please wait");
                // the built-in sample is only a placeholder: it goes when real data is opened
                if let Some(si) = self.layers.iter().position(|x| x.path.is_none() && !x.modified && x.name == "sample_pit.str") {
                    self.layers.remove(si);
                    if self.active >= si && self.active > 0 {
                        self.active -= 1;
                    }
                }
                if let Some(i) = self.layers.iter().position(|x| x.path.as_ref() == Some(p)) {
                    self.layers[i] = l;
                    self.active = i;
                } else {
                    self.layers.push(l);
                    self.active = self.layers.len() - 1;
                }
                let li = self.active;
                self.attach_styles(li);
                self.sel = None;
                self.need_fit = true;
                self.fit_only = Some(li);
            }
            Err(e) => self.msg(format!("**ERROR: {}", e)),
        }
    }

    pub fn extents(&self) -> Extents {
        let mut e = Extents::default();
        for l in self.layers.iter().filter(|l| l.visible) {
            e.merge(&l.extents());
        }
        e
    }

    pub fn set_plan(&mut self) {
        self.cam.el = 90.0;
        self.cam.az = 0.0;
        self.view3d = false;
        self.need_fit = true;
    }

    pub fn set_3d(&mut self) {
        self.cam.el = 35.0;
        self.cam.az = -30.0;
        self.view3d = true;
        self.need_fit = true;
    }

    pub fn end_digitise(&mut self) {
        if let Some((li, si)) = self.digitising.take() {
            if let Some(l) = self.layers.get_mut(li) {
                if si < l.segments.len() {
                    let n = l.segments[si].pts.len();
                    // only forget which segment is current; the digitiser carries on
                    // from the string's last segment until a new segment is started
                    if n == 0 {
                        l.segments.remove(si);
                    }
                }
            }
        }
    }

    pub fn undo(&mut self) {
        self.end_digitise();
        let a = self.active;
        if let Some(l) = self.layers.get_mut(a) {
            if l.pop_undo() {
                self.sel = None;
                let n = self.layers[a].name.clone();
                self.msg(format!("Undo in layer {}", n));
            } else {
                self.msg("Nothing to undo in the active layer");
            }
        }
    }

    pub fn save_active(&mut self, ask: bool) {
        let a = self.active;
        if a >= self.layers.len() {
            return;
        }
        let has_path = self.layers[a].path.is_some();
        if ask || !has_path {
            let name = self.layers[a]
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| self.layers[a].name.trim_end_matches(".str").trim_end_matches(".dtm").replace(' ', "_"));
            self.dlg_save = Some(SaveDlg { layer: a, name });
        } else {
            let p = self.layers[a].path.clone().unwrap();
            self.do_save(a, p);
        }
    }

    pub fn do_save(&mut self, li: usize, p: PathBuf) {
        let r = files::save_layer(&mut self.layers[li], &p);
        match r {
            Ok(paths) => {
                for p in paths {
                    self.msg(format!("Saved {}", p.display()));
                }
                self.refresh_nav();
            }
            Err(e) => self.msg(format!("**ERROR: {}", e)),
        }
    }

    pub fn string_report(&mut self) {
        let a = self.active;
        let l = &self.layers[a];
        let header: Vec<String> = [
            "String", "Seg", "Points", "Ymin", "Ymax", "Xmin", "Xmax", "Zmin", "Zmax", "2D length", "3D length", "Area", "Direction",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mut rows = Vec::new();
        let (mut t2, mut t3, mut ta) = (0.0, 0.0, 0.0);
        let mut segno: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        let mut order: Vec<usize> = (0..l.segments.len()).collect();
        order.sort_by_key(|&i| l.segments[i].string);
        for i in order {
            let s = &l.segments[i];
            let e = s.extents();
            let n = segno.entry(s.string).or_insert(0);
            *n += 1;
            let (l2, l3, ar) = (s.len2d(), s.len3d(), s.signed_area());
            t2 += l2;
            t3 += l3;
            ta += ar;
            rows.push(vec![
                s.string.to_string(),
                n.to_string(),
                s.pts.len().to_string(),
                format!("{:.3}", e.min.y),
                format!("{:.3}", e.max.y),
                format!("{:.3}", e.min.x),
                format!("{:.3}", e.max.x),
                format!("{:.3}", e.min.z),
                format!("{:.3}", e.max.z),
                format!("{:.3}", l2),
                format!("{:.3}", l3),
                format!("{:.3}", ar),
                s.direction().to_string(),
            ]);
        }
        let mut total = vec![String::new(); 13];
        total[0] = "Total".into();
        total[2] = l.point_count().to_string();
        total[9] = format!("{:.3}", t2);
        total[10] = format!("{:.3}", t3);
        total[11] = format!("{:.3}", ta);
        rows.push(total);
        let mut title = format!("String file report - {}", l.name);
        if let Some(d) = &l.dtm {
            let e = d.extents();
            title.push_str(&format!(
                "\nDTM: {} triangles, plan area {:.3}, surface area {:.3}, Z {:.3} to {:.3}, enclosed volume (if a closed solid) {:.3}",
                d.tris.len(),
                d.plan_area(),
                d.surface_area(),
                e.min.z,
                e.max.z,
                d.closed_volume()
            ));
        }
        let m = format!("Report: {} segments, total 2D length {:.3}, 3D length {:.3}, area {:.3}", rows.len() - 1, t2, t3, ta);
        self.report = Some(Report { title, header, rows });
        self.msg(m);
    }

    pub fn open_dtm_dialog(&mut self) {
        let layer = if self.layers.get(self.active).map(|l| !l.segments.is_empty()).unwrap_or(false) {
            self.active
        } else {
            self.layers.iter().position(|l| !l.segments.is_empty()).unwrap_or(0)
        };
        self.dlg_dtm = Some(DtmDlg { layer, breaklines: true, boundary: 0 });
    }

    pub fn first_dtm_layer(&self) -> Option<usize> {
        if self.layers.get(self.active).map(|l| l.dtm.is_some()).unwrap_or(false) {
            return Some(self.active);
        }
        self.layers.iter().position(|l| l.dtm.is_some())
    }

    pub fn open_contour_dialog(&mut self) {
        match self.first_dtm_layer() {
            Some(i) => {
                let e = self.layers[i].dtm.as_ref().unwrap().extents();
                self.dlg_contour = Some(ContourDlg { layer: i, interval: 10.0, zmin: e.min.z, zmax: e.max.z });
            }
            None => self.msg("No DTM is loaded. Create a DTM first (Surfaces > Create DTM from layer)."),
        }
    }

    pub fn open_volume_dialog(&mut self) {
        match self.first_dtm_layer() {
            Some(i) => {
                let e = self.layers[i].dtm.as_ref().unwrap().extents();
                self.dlg_vol = Some(VolDlg { layer: i, z: e.min.z.floor(), result: String::new() });
            }
            None => self.msg("No DTM is loaded. Create a DTM first (Surfaces > Create DTM from layer)."),
        }
    }

    pub fn open_cutfill_dialog(&mut self) {
        let d: Vec<usize> = (0..self.layers.len()).filter(|&i| self.layers[i].dtm.is_some()).collect();
        if d.len() < 2 {
            self.msg("Cut and fill needs two DTM layers (the first, earlier surface and the second, later surface).");
            return;
        }
        // a boundary: the active layer if it has closed strings and no DTM, else any such layer
        let has_bdy = |l: &Layer| l.dtm.is_none() && l.segments.iter().any(|s| s.is_closed());
        let bdy = if self.layers.get(self.active).map(has_bdy).unwrap_or(false) {
            Some(self.active)
        } else {
            (0..self.layers.len()).rev().find(|&i| has_bdy(&self.layers[i]))
        };
        let bdy_string = bdy.and_then(|i| self.layers[i].segments.iter().find(|s| s.is_closed()).map(|s| s.string)).unwrap_or(1);
        self.dlg_cf = Some(CutFillDlg { a: d[0], b: d[1], bdy, bdy_string, density: 1.0, results: Vec::new(), seconds: 0.0 });
    }
    pub fn command(&mut self, cmd: &str) {
        let c = cmd.trim().to_ascii_uppercase();
        if c.is_empty() {
            return;
        }
        self.msg(format!("> {}", c));
        if let Some(f) = crate::edit::edit_from_name(&c) {
            self.edit_start(f);
            return;
        }
        match c.as_str() {
            "ZOOM ALL" | "ZA" | "ZOOM" => self.need_fit = true,
            "PLAN" | "PLAN VIEW" => self.set_plan(),
            "3D" | "ROTATE" | "3D VIEW" => self.set_3d(),
            "CREATE DTM" | "DTM" | "CREATE DTM FROM LAYER" => self.open_dtm_dialog(),
            "CONTOUR" | "CONTOUR DTM" | "CONTOURS" => self.open_contour_dialog(),
            "VOLUME" | "DTM VOLUME" | "VOLUME TO ELEVATION" => self.open_volume_dialog(),
            "CUT FILL" | "CUT AND FILL" | "CUTFILL" | "DTM CUT AND FILL VOLUMES" => self.open_cutfill_dialog(),
            "REPORT" | "STRING REPORT" | "STRING FILE REPORT" => self.string_report(),
            "NEW LAYER" => self.new_layer(),
            "SAVE" | "SAVE LAYER" => self.save_active(false),
            "SAVE AS" => self.save_active(true),
            "UNDO" => self.undo(),
            "SELECT" => self.tool = Tool::Select,
            "DIGITISE" | "DIGITIZE" => self.dig_start(crate::digitiser::DigMode::Point),
            "NEW STRING" => self.dig_form("Start new string"),
            "NEW SEGMENT" | "DIGITISER END SEGMENT" => self.dig_new_segment(),
            "DIGITISER DIGITISE" | "NEW POINT" => self.dig_start(crate::digitiser::DigMode::Point),
            "DIGITISER SELECT" => self.dig_start(crate::digitiser::DigMode::Select),
            "DIGITISER MIDPOINT" | "NEW MIDPOINT" => self.dig_start(crate::digitiser::DigMode::Midpoint),
            "DIGITISER FOLLOW SEGMENT" => self.dig_start(crate::digitiser::DigMode::Follow),
            "DIGITISER SELECT SEGMENT" | "REACTIVATE SEGMENT" => self.dig_start(crate::digitiser::DigMode::Reactivate),
            "DIGITISER NEXT STRING" | "NEXT STRING" => self.dig_next_string(),
            "DIGITISER NEW STRING" => self.dig_form("Start new string"),
            "DIGITISER CLOSE SEGMENT" => self.dig_close_segment(),
            "DIGITISER DELETE LAST POINT" => self.dig_delete_last(),
            "DIGITISER PROPERTIES" => self.dig_form("Digitise properties"),
            "MEASURE" | "DISTANCE" | "BEARING" => {
                self.tool = Tool::Measure;
                self.measure.clear();
            }
            "PAN" => self.tool = Tool::Pan,
            "CLEAR" | "CLEAR MESSAGES" => self.messages.clear(),
            "HELP" | "?" => {
                self.msg("Functions: ZOOM ALL, PLAN, 3D, CREATE DTM, CONTOUR, VOLUME, CUT AND FILL, REPORT, NEW LAYER,");
                self.msg("SAVE, SAVE AS, UNDO, SELECT, DIGITISE, NEW SEGMENT, MEASURE, PAN, CLEAR");
            }
            _ => self.msg(format!("Function \"{}\" not found. Type HELP for a list.", c)),
        }
    }

    pub fn new_layer(&mut self) {
        let mut n = 1;
        while self.layers.iter().any(|l| l.name == format!("layer{}", n)) {
            n += 1;
        }
        self.layers.push(Layer::new(&format!("layer{}", n)));
        self.active = self.layers.len() - 1;
        self.msg(format!("New layer \"layer{}\" created and made active", n));
    }

    pub fn delete_layer(&mut self, i: usize) {
        if self.layers.len() <= 1 {
            self.layers[0] = Layer::new("main graphics layer");
        } else {
            let n = self.layers.remove(i).name;
            self.msg(format!("Layer {} deleted", n));
        }
        if self.active >= self.layers.len() {
            self.active = self.layers.len() - 1;
        }
        self.sel = None;
        self.hover = None;
        self.digitising = None;
    }

    pub fn edit_selection(&mut self, what: &str) {
        let Some(s) = self.sel else { return };
        if s.layer >= self.layers.len() || s.seg >= self.layers[s.layer].segments.len() {
            self.sel = None;
            return;
        }
        self.end_digitise();
        let l = &mut self.layers[s.layer];
        if s.seg >= l.segments.len() {
            self.sel = None;
            return;
        }
        l.push_undo();
        let sn = l.segments[s.seg].string;
        let m = match what {
            "delete point" => {
                let seg = &mut l.segments[s.seg];
                if s.pt < seg.pts.len() {
                    seg.pts.remove(s.pt);
                }
                if seg.pts.is_empty() {
                    l.segments.remove(s.seg);
                }
                format!("Point deleted from string {}", sn)
            }
            "delete segment" => {
                l.segments.remove(s.seg);
                format!("Segment of string {} deleted", sn)
            }
            "delete string" => {
                let before = l.segments.len();
                l.segments.retain(|x| x.string != sn);
                format!("String {} deleted ({} segments)", sn, before - l.segments.len())
            }
            "reverse" => {
                l.segments[s.seg].pts.reverse();
                format!("String {} segment reversed, now {}", sn, l.segments[s.seg].direction())
            }
            "close" => {
                let seg = &mut l.segments[s.seg];
                if !seg.is_closed() && seg.pts.len() >= 3 {
                    let f = seg.pts[0].clone();
                    seg.pts.push(f);
                }
                format!("String {} segment closed ({})", sn, l.segments[s.seg].direction())
            }
            "open" => {
                let seg = &mut l.segments[s.seg];
                if seg.is_closed() {
                    seg.pts.pop();
                }
                format!("String {} segment opened", sn)
            }
            _ => String::new(),
        };
        self.sel = None;
        self.hover = None;
        self.msg(m);
    }

    pub fn keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (home, undo, save, del, esc, enter) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Home),
                i.modifiers.command && i.key_pressed(egui::Key::Z),
                i.modifiers.command && i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if home {
            self.need_fit = true;
        }
        if undo {
            self.undo();
        }
        if save {
            self.save_active(false);
        }
        if del && self.sel.is_some() {
            self.edit_selection("delete point");
        }
        if enter && self.tool == Tool::Digitise {
            // Enter = Start new segment
            self.dig_new_segment();
        }
        if esc && self.tool == Tool::Edit {
            self.edit_cancel();
        } else if esc {
            if self.tool == Tool::Digitise {
                // leave the digitiser; the digitiser string carries on next time
                self.end_digitise();
                self.dig.picks.clear();
                self.tool = Tool::Select;
                self.msg("Digitising ended");
            } else {
                self.sel = None;
                self.measure.clear();
            }
        }
    }

    /// `--screenshot`: draw about 120 frames, save the window as a PNG, then close.
    /// The "Save graphics image" button saves a picture the same way without closing.
    pub fn screenshot(&mut self, ctx: &egui::Context) {
        if self.shot.is_some() {
            ctx.request_repaint();
            self.frames += 1;
            if self.frames >= 120 && !self.shot_sent {
                self.shot_sent = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            if self.frames > 900 {
                // never hang a check
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let events = ctx.input(|i| i.raw.events.clone());
        for e in events {
            if let egui::Event::Screenshot { image, .. } = e {
                let (path, close) = match (self.pending_image.take(), self.shot.clone()) {
                    (Some(p), _) => (p, false),
                    (None, Some(p)) if self.shot_sent => (p, true),
                    _ => continue,
                };
                let [w, h] = image.size;
                let mut bytes = Vec::with_capacity(w * h * 4);
                for p in &image.pixels {
                    bytes.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                }
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let ok = match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                    Some(img) => img.save(&path).map_err(|e| e.to_string()),
                    None => Err("the picture buffer has the wrong size".to_string()),
                };
                if close {
                    if let Err(e) = ok {
                        eprintln!("could not save screenshot: {e}");
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    match ok {
                        Ok(()) => self.msg(format!("Graphics image saved to {}", path.display())),
                        Err(e) => self.msg(format!("**ERROR: could not save the image: {}", e)),
                    }
                    self.refresh_nav();
                }
            }
        }
    }

    pub fn save_image(&mut self, ctx: &egui::Context) {
        let mut n = 1;
        while self.folder.join(format!("graphics_{}.png", n)).exists() {
            n += 1;
        }
        self.pending_image = Some(self.folder.join(format!("graphics_{}.png", n)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
    }

    pub fn redo(&mut self) {
        self.end_digitise();
        let a = self.active;
        if let Some(l) = self.layers.get_mut(a) {
            if l.pop_redo() {
                self.sel = None;
                let n = self.layers[a].name.clone();
                self.msg(format!("Redo in layer {}", n));
            } else {
                self.msg("Nothing to redo in the active layer");
            }
        }
    }

    pub fn set_view(&mut self, az: f64, el: f64) {
        self.cam.az = az;
        self.cam.el = el;
        self.view3d = el < 89.99 || az.abs() > 1e-9;
        self.need_fit = true;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.screenshot(ctx);
        self.keys(ctx);
        self.dig_sync_string();
        self.draw(ctx);
    }
}
