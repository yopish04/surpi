//! Four rows of icon toolbars, laid out like the original's (file/edit/view/select/
//! digitise/display/inquire, string editing with Z scale and transparency, labels and
//! display, layers). The icons are drawn here with simple shapes.

use crate::app::*;
use crate::view::sample_pit;
use crate::model::Layer;
use crate::digitiser::{DigMode, Snap};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Act {
    NewLayer, OpenFile, Save, SaveImage, ResetGraphics, Undo, Redo,
    ZoomBox, ZoomIn, ZoomOut, ZoomAll, Orbit, Pan,
    ViewPlan, ViewNorth, ViewEast, View3D,
    Select, MovePoint,
    Digitise, DigSnap, DigProps, NewSegment, DigClose, DigDelLast, DigReactivate, DigFollow, DigMidpoint, DigNewString, DigNextString,
    InsertPoint, Break,
    Faces, Edges, ColourZ, Lighting,
    InqPoint, Distance, Angle, Report,
    DelPoint, DelSegment, DelString, Reverse, CloseSeg, OpenSeg, Renumber, MoveLayer,
    CreateDtm, Contour, Volume, CutFill, RemoveDtm,
    Markers, LabelString, LabelX, LabelY, LabelZ, LabelD1, LabelsOff, Grid, Background, CursorStyleAct,
    ShowAll, HideOthers, Sample, ClearMsgs, Help,
}

/// One toolbar item: an icon, or a gap between groups.
#[derive(Clone, Copy)]
enum It {
    A(Act),
    /// an icon with a drop-down arrow
    Drop(Act),
    Gap,
    ZScale,
    Transp,
}

use Act::*;
use It::*;

const ROW1: &[It] = &[
    A(NewLayer), A(OpenFile), A(Save), A(SaveImage), A(ResetGraphics), Gap,
    A(Undo), A(Redo), Gap,
    A(ZoomBox), A(ZoomIn), A(ZoomOut), A(ZoomAll), A(Orbit), A(Pan), Gap,
    A(ViewPlan), A(ViewNorth), A(ViewEast), A(View3D), Gap,
    A(Select), Gap,
    Drop(Digitise), Drop(DigSnap), Gap,
    A(DigProps), A(NewSegment), A(DigClose), A(DigDelLast), A(DigReactivate), A(DigFollow), A(DigMidpoint), A(DigNewString), A(DigNextString), Gap,
    A(InqPoint), A(Distance), A(Angle), A(Report),
];
const ROW2: &[It] = &[
    A(MoveLayer), Gap,
    ZScale, Gap, Transp, Gap,
    A(Faces), A(Edges), A(ColourZ), A(Lighting), Gap,
    A(CreateDtm), A(Contour), A(Volume), A(CutFill), A(RemoveDtm),
];
const ROW3: &[It] = &[
    A(Markers), A(LabelString), A(LabelX), A(LabelY), A(LabelZ), A(LabelD1), A(LabelsOff), Gap,
    A(Grid), A(Background), A(CursorStyleAct), Gap,
    A(ShowAll), A(HideOthers), A(Sample), A(ClearMsgs), A(Help),
];

fn tip(a: Act) -> &'static str {
    match a {
        NewLayer => "New layer",
        OpenFile => "Open the file selected in the Navigator",
        Save => "Save the active layer (Ctrl+S)",
        SaveImage => "Save a picture of the graphics window",
        ResetGraphics => "Reset graphics: remove all layers",
        Undo => "Undo (Ctrl+Z)",
        Redo => "Redo",
        ZoomBox => "Zoom window: drag a box (a click zooms in)",
        ZoomIn => "Zoom in",
        ZoomOut => "Zoom out",
        ZoomAll => "Zoom all (Home)",
        Orbit => "Orbit: drag to rotate the view",
        Pan => "Pan: drag to move the view",
        ViewPlan => "Plan view (Y up, X right)",
        ViewNorth => "Section view looking north (Z up, X right)",
        ViewEast => "Section view looking east (Z up, Y right)",
        View3D => "3D view",
        Select => "Select a point or segment",
        MovePoint => "Move point: drag a point",
        Digitise => "Digitise: new point (arrow: new point by selection, midpoint, follow segment)",
        DigSnap => "Snap mode for digitising (arrow: no snap, snap to point, snap to line)",
        DigProps => "Digitise properties: string, Z, description, snapping",
        NewSegment => "Start new segment (Enter)",
        DigClose => "Close current segment",
        DigDelLast => "Delete last point",
        DigReactivate => "Reactivate segment: add points to an existing segment",
        DigFollow => "Digitise by following a segment",
        DigMidpoint => "New midpoint between two points",
        DigNewString => "Start new string",
        DigNextString => "Start next string (string number + 1)",
        InsertPoint => "Insert a point on a line",
        Break => "Break a segment at a point",
        Faces => "DTM faces visible (active layer)",
        Edges => "DTM edges visible (active layer)",
        ColourZ => "Colour DTM by elevation (active layer)",
        Lighting => "Lighting on DTM faces",
        InqPoint => "Point properties (select a point)",
        Distance => "Distance and bearing between two points",
        Angle => "Clockwise angle between two lines (three clicks)",
        Report => "String file report",
        DelPoint => "Delete the selected point (Del)",
        DelSegment => "Delete the selected segment",
        DelString => "Delete the selected string",
        Reverse => "Reverse the segment direction",
        CloseSeg => "Close the segment",
        OpenSeg => "Open the segment",
        Renumber => "Renumber the selected segment or string",
        MoveLayer => "Move (translate) a layer",
        CreateDtm => "Create DTM from layer",
        Contour => "Contour DTM",
        Volume => "Volume to elevation",
        CutFill => "DTM cut and fill volumes",
        RemoveDtm => "Remove the DTM from the active layer",
        Markers => "Point markers",
        LabelString => "Label string numbers",
        LabelX => "Label X (easting) values",
        LabelY => "Label Y (northing) values",
        LabelZ => "Label Z (elevation) values",
        LabelD1 => "Label D1 description values",
        LabelsOff => "Hide all labels",
        Grid => "Coordinate grid",
        Background => "Black / white background",
        CursorStyleAct => "Graphics cursor: crosshair, full-screen crosshair or arrow",
        ShowAll => "Show all layers",
        HideOthers => "Hide all layers except the active one",
        Sample => "Load the sample pit",
        ClearMsgs => "Clear the message window",
        Help => "About and functions",
    }
}

impl App {
    fn act_on(&self, a: Act) -> bool {
        let l = self.layers.get(self.active);
        match a {
            ZoomBox => self.tool == Tool::ZoomBox,
            Orbit => self.tool == Tool::Rotate,
            Pan => self.tool == Tool::Pan,
            Select => self.tool == Tool::Select,
            MovePoint => self.tool == Tool::MovePoint,
            Digitise => self.tool == Tool::Digitise && matches!(self.dig.mode, DigMode::Point | DigMode::Select),
            DigSnap => self.dig.snap != Snap::Off,
            DigReactivate => self.tool == Tool::Digitise && self.dig.mode == DigMode::Reactivate,
            DigFollow => self.tool == Tool::Digitise && self.dig.mode == DigMode::Follow,
            DigMidpoint => self.tool == Tool::Digitise && self.dig.mode == DigMode::Midpoint,
            InsertPoint => self.tool == Tool::InsertPoint,
            Break => self.tool == Tool::Break,
            Distance => self.tool == Tool::Measure,
            Angle => self.tool == Tool::Angle,
            ViewPlan => !self.view3d,
            ViewNorth => self.cam.el < 0.5 && self.cam.az.abs() < 0.5,
            ViewEast => self.cam.el < 0.5 && (self.cam.az + 90.0).abs() < 0.5,
            View3D => self.view3d && self.cam.el >= 0.5,
            Faces => l.map(|l| l.show_faces).unwrap_or(false),
            Edges => l.map(|l| l.show_edges).unwrap_or(false),
            ColourZ => l.map(|l| l.colour_by_z).unwrap_or(false),
            Lighting => self.lighting,
            Markers => self.show_markers,
            LabelString => self.show_numbers,
            LabelX => self.show_x,
            LabelY => self.show_y,
            LabelZ => self.show_z,
            LabelD1 => self.show_desc,
            Grid => self.show_grid,
            Background => self.black_bg,
            _ => false,
        }
    }

    fn set_tool(&mut self, t: Tool) {
        if self.tool == Tool::Digitise && t != Tool::Digitise {
            self.end_digitise();
        }
        if self.tool != t {
            self.measure.clear();
        }
        self.tool = t;
    }

    fn run_act(&mut self, a: Act, ctx: &egui::Context) {
        let a_l = self.active;
        match a {
            NewLayer => self.new_layer(),
            OpenFile => match self.nav_sel.clone() {
                Some(p) if p.is_file() => self.open_file(&p),
                _ => self.msg("Select a .str or .dtm file in the Navigator first (double-click opens it)."),
            },
            Save => self.save_active(false),
            SaveImage => self.save_image(ctx),
            ResetGraphics => {
                self.end_digitise();
                self.layers = vec![Layer::new("main graphics layer")];
                self.active = 0;
                self.sel = None;
                self.hover = None;
                self.measure.clear();
                self.msg("Graphics reset");
            }
            Undo => self.undo(),
            Redo => self.redo(),
            ZoomBox => self.set_tool(Tool::ZoomBox),
            ZoomIn => {
                let c = self.last_rect.center();
                self.zoom_at(c, c, 1.5);
            }
            ZoomOut => {
                let c = self.last_rect.center();
                self.zoom_at(c, c, 1.0 / 1.5);
            }
            ZoomAll => self.need_fit = true,
            Orbit => self.set_tool(Tool::Rotate),
            Pan => self.set_tool(Tool::Pan),
            ViewPlan => self.set_view(0.0, 90.0),
            ViewNorth => self.set_view(0.0, 0.0),
            ViewEast => self.set_view(-90.0, 0.0),
            View3D => self.set_3d(),
            Select => self.set_tool(Tool::Select),
            MovePoint => self.set_tool(Tool::MovePoint),
            Digitise => {
                let m = if self.dig.mode == DigMode::Select { DigMode::Select } else { DigMode::Point };
                self.set_tool(Tool::Digitise);
                self.dig_start(m);
            }
            DigSnap => {
                self.dig.snap = match self.dig.snap {
                    Snap::Off => Snap::Point,
                    Snap::Point => Snap::Line,
                    Snap::Line => Snap::Off,
                };
                let m = self.dig.snap.label().to_string();
                self.msg(m);
            }
            DigProps => self.dig_form("Digitise properties"),
            NewSegment => self.dig_new_segment(),
            DigClose => self.dig_close_segment(),
            DigDelLast => self.dig_delete_last(),
            DigReactivate => {
                self.set_tool(Tool::Digitise);
                self.dig_start(DigMode::Reactivate);
            }
            DigFollow => {
                self.set_tool(Tool::Digitise);
                self.dig_start(DigMode::Follow);
            }
            DigMidpoint => {
                self.set_tool(Tool::Digitise);
                self.dig_start(DigMode::Midpoint);
            }
            DigNewString => self.dig_form("Start new string"),
            DigNextString => self.dig_next_string(),
            InsertPoint => self.set_tool(Tool::InsertPoint),
            Break => self.set_tool(Tool::Break),
            Faces => {
                if let Some(l) = self.layers.get_mut(a_l) {
                    l.show_faces = !l.show_faces;
                }
            }
            Edges => {
                if let Some(l) = self.layers.get_mut(a_l) {
                    l.show_edges = !l.show_edges;
                }
            }
            ColourZ => {
                if let Some(l) = self.layers.get_mut(a_l) {
                    l.colour_by_z = !l.colour_by_z;
                }
            }
            Lighting => self.lighting = !self.lighting,
            InqPoint => self.set_tool(Tool::Select),
            Distance => self.set_tool(Tool::Measure),
            Angle => self.set_tool(Tool::Angle),
            Report => self.string_report(),
            DelPoint => self.edit_or_hint("delete point"),
            DelSegment => self.edit_or_hint("delete segment"),
            DelString => self.edit_or_hint("delete string"),
            Reverse => self.edit_or_hint("reverse"),
            CloseSeg => self.edit_or_hint("close"),
            OpenSeg => self.edit_or_hint("open"),
            Renumber => match self.sel {
                Some(s) => {
                    if let Some(seg) = self.layers.get(s.layer).and_then(|l| l.segments.get(s.seg)) {
                        self.dlg_renum = Some(RenumDlg { sel: s, to: seg.string, whole_string: false });
                    }
                }
                None => self.msg("Select a point or line first (Select tool)"),
            },
            MoveLayer => self.dlg_move = Some(MoveDlg { layer: self.active, dx: 0.0, dy: 0.0, dz: 0.0 }),
            CreateDtm => self.open_dtm_dialog(),
            Contour => self.open_contour_dialog(),
            Volume => self.open_volume_dialog(),
            CutFill => self.open_cutfill_dialog(),
            RemoveDtm => {
                if self.layers.get(a_l).map(|l| l.dtm.is_some()).unwrap_or(false) {
                    self.layers[a_l].push_undo();
                    self.layers[a_l].dtm = None;
                    self.msg("DTM removed from the active layer");
                }
            }
            Markers => self.show_markers = !self.show_markers,
            LabelString => self.show_numbers = !self.show_numbers,
            LabelX => self.show_x = !self.show_x,
            LabelY => self.show_y = !self.show_y,
            LabelZ => self.show_z = !self.show_z,
            LabelD1 => self.show_desc = !self.show_desc,
            LabelsOff => {
                self.show_numbers = false;
                self.show_x = false;
                self.show_y = false;
                self.show_z = false;
                self.show_desc = false;
            }
            Grid => self.show_grid = !self.show_grid,
            Background => self.black_bg = !self.black_bg,
            CursorStyleAct => {
                self.cursor_style = match self.cursor_style {
                    CursorStyle::Crosshair => CursorStyle::FullCrosshair,
                    CursorStyle::FullCrosshair => CursorStyle::Arrow,
                    CursorStyle::Arrow => CursorStyle::Crosshair,
                };
                let m = format!("Graphics cursor: {}", self.cursor_style.label());
                self.msg(m);
            }
            ShowAll => {
                for l in self.layers.iter_mut() {
                    l.visible = true;
                }
            }
            HideOthers => {
                for (i, l) in self.layers.iter_mut().enumerate() {
                    l.visible = i == a_l;
                }
            }
            Sample => {
                self.layers.push(sample_pit());
                self.active = self.layers.len() - 1;
                self.need_fit = true;
            }
            ClearMsgs => self.messages.clear(),
            Help => self.about = true,
        }
    }

    /// The small drop-down arrow beside an icon, with the choices of that tool.
    fn drop_arrow(&mut self, ui: &mut egui::Ui, a: Act) {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(10.0, 24.0), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r, 1.0, Color32::from_rgb(229, 241, 251));
        }
        let c = r.center();
        p.add(Shape::convex_polygon(
            vec![Pos2::new(c.x - 3.0, c.y - 1.5), Pos2::new(c.x + 3.0, c.y - 1.5), Pos2::new(c.x, c.y + 2.0)],
            Color32::from_gray(40),
            Stroke::NONE,
        ));
        let id = ui.make_persistent_id(("drop", a as u32));
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(ui, id, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(190.0);
            match a {
                Digitise => {
                    for m in [DigMode::Point, DigMode::Select, DigMode::Midpoint, DigMode::Follow, DigMode::Reactivate] {
                        let on = self.tool == Tool::Digitise && self.dig.mode == m;
                        if ui.selectable_label(on, m.label()).clicked() {
                            self.set_tool(Tool::Digitise);
                            self.dig_start(m);
                        }
                    }
                }
                DigSnap => {
                    for s in [Snap::Off, Snap::Point, Snap::Line] {
                        if ui.selectable_label(self.dig.snap == s, s.label()).clicked() {
                            self.dig.snap = s;
                        }
                    }
                }
                _ => {}
            }
        });
    }

    fn edit_or_hint(&mut self, what: &str) {
        if self.sel.is_some() {
            self.edit_selection(what);
        } else {
            self.msg("Select a point or line first (Select tool)");
        }
    }

    pub fn toolbars(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing = Vec2::new(1.0, 1.0);
        for (ri, row) in [ROW1, ROW2, ROW3].into_iter().enumerate() {
            if ri == 1 {
                self.edit_toolbar(ui);
            }
            ui.horizontal_wrapped(|ui| {
                grip(ui);
                for it in row {
                    match *it {
                        A(a) => {
                            if icon_button(ui, a, self.act_on(a)) {
                                self.run_act(a, ctx);
                            }
                        }
                        Drop(a) => {
                            if icon_button(ui, a, self.act_on(a)) {
                                self.run_act(a, ctx);
                            }
                            self.drop_arrow(ui, a);
                        }
                        Gap => {
                            ui.add_space(3.0);
                            grip(ui);
                        }
                        ZScale => {
                            ui.label(egui::RichText::new(format!("Z scale={:.1}", self.cam.zscale)).size(11.5));
                            ui.spacing_mut().slider_width = 70.0;
                            ui.add(egui::Slider::new(&mut self.cam.zscale, 0.1..=10.0).logarithmic(true).show_value(false))
                                .on_hover_text("Vertical exaggeration");
                        }
                        Transp => {
                            ui.label(egui::RichText::new(format!("Transp.={:.0}%", self.transp)).size(11.5));
                            ui.spacing_mut().slider_width = 70.0;
                            ui.add(egui::Slider::new(&mut self.transp, 0.0..=90.0).show_value(false))
                                .on_hover_text("Transparency of DTM faces");
                        }
                    }
                }
            });
        }
    }
}

/// The dotted handle at the start of each toolbar group.
fn grip(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(4.0, 24.0), Sense::hover());
    let p = ui.painter();
    let mut y = r.top() + 4.0;
    while y < r.bottom() - 3.0 {
        p.circle_filled(Pos2::new(r.center().x, y), 0.8, Color32::from_gray(140));
        y += 3.0;
    }
}

fn icon_button(ui: &mut egui::Ui, a: Act, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(25.0, 24.0), Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(r, 2.0, Color32::from_rgb(198, 222, 250));
        p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, Color32::from_rgb(60, 127, 177)), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(r, 2.0, Color32::from_rgb(229, 241, 251));
        p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, Color32::from_rgb(120, 174, 229)), egui::StrokeKind::Inside);
    }
    let ic = Ic { p, o: Pos2::new(r.center().x - 10.0, r.center().y - 10.0) };
    draw_icon(&ic, a);
    resp.on_hover_text(tip(a)).clicked()
}

// ------------------------------------------------------------------ icon drawing

const YEL: Color32 = Color32::from_rgb(242, 196, 48);
const BLU: Color32 = Color32::from_rgb(35, 90, 200);
const RED: Color32 = Color32::from_rgb(215, 30, 30);
const GRN: Color32 = Color32::from_rgb(20, 150, 40);
const DRK: Color32 = Color32::from_rgb(40, 40, 40);
const GRY: Color32 = Color32::from_rgb(130, 130, 130);
const ORG: Color32 = Color32::from_rgb(225, 140, 40);
const WHT: Color32 = Color32::WHITE;

struct Ic<'a> {
    p: &'a egui::Painter,
    o: Pos2,
}

impl Ic<'_> {
    fn q(&self, x: f32, y: f32) -> Pos2 {
        self.o + Vec2::new(x, y)
    }
    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, c: Color32) {
        self.p.line_segment([self.q(x1, y1), self.q(x2, y2)], Stroke::new(w, c));
    }
    fn path(&self, pts: &[(f32, f32)], w: f32, c: Color32) {
        self.p.add(Shape::line(pts.iter().map(|&(x, y)| self.q(x, y)).collect(), Stroke::new(w, c)));
    }
    fn poly(&self, pts: &[(f32, f32)], fill: Color32, w: f32, c: Color32) {
        self.p.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| self.q(x, y)).collect(), fill, Stroke::new(w, c)));
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32, c: Color32) {
        let r = Rect::from_min_max(self.q(x0, y0), self.q(x1, y1));
        self.p.rect_filled(r, 0.0, fill);
        self.p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, c), egui::StrokeKind::Inside);
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.q(x, y), r, c);
    }
    fn ring(&self, x: f32, y: f32, r: f32, w: f32, c: Color32) {
        self.p.circle_stroke(self.q(x, y), r, Stroke::new(w, c));
    }
    fn text(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(self.q(x, y), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(size), c);
    }
    fn red_x(&self, x: f32, y: f32, s: f32) {
        self.line(x - s, y - s, x + s, y + s, 2.2, RED);
        self.line(x - s, y + s, x + s, y - s, 2.2, RED);
    }
    fn arrow(&self, x1: f32, y1: f32, x2: f32, y2: f32, c: Color32) {
        self.p.arrow(self.q(x1, y1), Vec2::new(x2 - x1, y2 - y1), Stroke::new(1.6_f32, c));
    }
    fn magnifier(&self) {
        self.ring(8.0, 8.0, 5.5, 1.8, DRK);
        self.p.circle_filled(self.q(8.0, 8.0), 4.5, Color32::from_rgb(200, 230, 250));
        self.line(12.0, 12.0, 18.0, 18.0, 3.0, DRK);
    }
    fn axes(&self, up: &str, upc: Color32, right: &str, rc: Color32) {
        self.line(4.0, 17.0, 4.0, 3.0, 2.0, upc);
        self.line(4.0, 17.0, 17.0, 17.0, 2.0, rc);
        self.text(10.0, 6.0, up, 10.0, upc);
        self.text(15.0, 12.0, right, 10.0, rc);
    }
    fn tri_mesh(&self, fill: Color32, edge: Color32) {
        let pts = [(10.0, 2.0), (18.0, 6.5), (18.0, 14.5), (10.0, 19.0), (2.0, 14.5), (2.0, 6.5)];
        if fill != Color32::TRANSPARENT {
            self.poly(&pts, fill, 0.0, edge);
        }
        let mut all = pts.to_vec();
        all.push(pts[0]);
        self.path(&all, 1.2, edge);
        for &(x, y) in &pts {
            self.line(10.0, 10.5, x, y, 1.0, edge);
        }
    }
    fn segment_line(&self, c: Color32) {
        self.path(&[(2.0, 15.0), (7.0, 6.0), (13.0, 12.0), (18.0, 4.0)], 1.8, c);
    }
}

fn draw_icon(i: &Ic, a: Act) {
    match a {
        NewLayer => {
            i.poly(&[(4.0, 2.0), (13.0, 2.0), (16.0, 5.0), (16.0, 18.0), (4.0, 18.0)], WHT, 1.0, DRK);
            i.dot(15.0, 4.0, 3.5, YEL);
            i.line(7.0, 9.0, 13.0, 9.0, 1.0, GRY);
            i.line(7.0, 12.0, 13.0, 12.0, 1.0, GRY);
            i.line(7.0, 15.0, 13.0, 15.0, 1.0, GRY);
        }
        OpenFile => {
            i.poly(&[(2.0, 6.0), (8.0, 6.0), (9.5, 8.0), (18.0, 8.0), (18.0, 17.0), (2.0, 17.0)], YEL, 1.0, Color32::from_rgb(160, 120, 20));
            i.arrow(10.0, 14.0, 10.0, 2.0, BLU);
        }
        Save => {
            i.rect(3.0, 3.0, 17.0, 17.0, BLU, Color32::from_rgb(20, 50, 120));
            i.rect(6.0, 3.0, 14.0, 8.0, WHT, GRY);
            i.rect(5.5, 11.0, 14.5, 17.0, Color32::from_rgb(220, 220, 230), GRY);
        }
        SaveImage => {
            i.rect(2.0, 4.0, 18.0, 16.0, Color32::from_rgb(170, 210, 245), DRK);
            i.poly(&[(3.0, 15.0), (8.0, 8.0), (12.0, 13.0), (14.0, 10.0), (17.0, 15.0)], GRN, 0.0, GRN);
            i.dot(14.0, 7.0, 1.6, YEL);
        }
        ResetGraphics => {
            i.rect(2.0, 2.0, 18.0, 18.0, RED, Color32::from_rgb(140, 0, 0));
            i.line(5.0, 5.0, 15.0, 15.0, 2.4, WHT);
            i.line(5.0, 15.0, 15.0, 5.0, 2.4, WHT);
        }
        Undo | Redo => {
            let (s, e) = if a == Undo { (16.0, 4.0) } else { (4.0, 16.0) };
            i.path(&[(s, 15.0), (s, 9.0), ((s + e) / 2.0 + if a == Undo { 1.0 } else { -1.0 }, 5.0), (e + if a == Undo { 3.0 } else { -3.0 }, 7.0)], 2.2, BLU);
            let tip = if a == Undo { (3.0, 10.0) } else { (17.0, 10.0) };
            let base = if a == Undo { 8.0 } else { 12.0 };
            i.poly(&[tip, (base, 4.0), (base, 12.0)], BLU, 0.0, BLU);
        }
        ZoomBox => {
            i.rect(2.0, 2.0, 18.0, 18.0, Color32::TRANSPARENT, Color32::TRANSPARENT);
            for k in 0..4 {
                let t = 2.0 + k as f32 * 4.5;
                i.line(t, 3.0, t + 2.5, 3.0, 1.0, DRK);
                i.line(t, 17.0, t + 2.5, 17.0, 1.0, DRK);
                i.line(3.0, t, 3.0, t + 2.5, 1.0, DRK);
                i.line(17.0, t, 17.0, t + 2.5, 1.0, DRK);
            }
            i.ring(10.0, 9.0, 3.5, 1.4, BLU);
            i.line(12.5, 11.5, 15.0, 14.0, 2.0, BLU);
        }
        ZoomIn | ZoomOut => {
            i.magnifier();
            i.line(5.5, 8.0, 10.5, 8.0, 1.6, DRK);
            if a == ZoomIn {
                i.line(8.0, 5.5, 8.0, 10.5, 1.6, DRK);
            }
        }
        ZoomAll => {
            i.rect(2.0, 2.0, 18.0, 18.0, Color32::from_rgb(235, 240, 250), GRY);
            for k in 1..4 {
                let t = 2.0 + k as f32 * 4.0;
                i.line(t, 2.0, t, 18.0, 0.8, GRY);
                i.line(2.0, t, 18.0, t, 0.8, GRY);
            }
            i.arrow(10.0, 10.0, 3.5, 3.5, BLU);
            i.arrow(10.0, 10.0, 16.5, 16.5, BLU);
        }
        Orbit => {
            i.ring(10.0, 10.0, 7.0, 2.0, RED);
            i.poly(&[(15.0, 1.5), (19.0, 6.0), (13.0, 7.0)], RED, 0.0, RED);
            i.dot(10.0, 10.0, 2.0, ORG);
        }
        Pan => {
            i.arrow(10.0, 10.0, 10.0, 2.0, DRK);
            i.arrow(10.0, 10.0, 10.0, 18.0, DRK);
            i.arrow(10.0, 10.0, 2.0, 10.0, DRK);
            i.arrow(10.0, 10.0, 18.0, 10.0, DRK);
        }
        ViewPlan => i.axes("Y", GRN, "X", RED),
        ViewNorth => i.axes("Z", BLU, "X", RED),
        ViewEast => i.axes("Z", BLU, "Y", GRN),
        View3D => {
            i.line(8.0, 12.0, 8.0, 2.0, 2.0, BLU);
            i.line(8.0, 12.0, 18.0, 15.0, 2.0, RED);
            i.line(8.0, 12.0, 2.0, 18.0, 2.0, GRN);
            i.text(14.0, 6.0, "3D", 9.0, DRK);
        }
        Select => {
            i.poly(&[(5.0, 2.0), (5.0, 16.0), (8.5, 12.5), (11.0, 18.0), (13.0, 17.0), (10.5, 11.5), (15.0, 11.5)], WHT, 1.2, DRK);
        }
        MovePoint => {
            i.arrow(10.0, 10.0, 10.0, 2.5, BLU);
            i.arrow(10.0, 10.0, 10.0, 17.5, BLU);
            i.arrow(10.0, 10.0, 2.5, 10.0, BLU);
            i.arrow(10.0, 10.0, 17.5, 10.0, BLU);
            i.dot(10.0, 10.0, 3.0, ORG);
        }
        Digitise => {
            i.segment_line(BLU);
            i.dot(18.0, 4.0, 2.5, ORG);
            i.dot(2.0, 15.0, 2.0, ORG);
            i.dot(7.0, 6.0, 2.0, ORG);
            i.dot(13.0, 12.0, 2.0, ORG);
        }
        NewSegment => {
            i.path(&[(2.0, 15.0), (8.0, 7.0), (13.0, 11.0)], 1.8, BLU);
            i.line(15.0, 4.0, 15.0, 17.0, 2.2, RED);
            i.dot(13.0, 11.0, 2.0, ORG);
        }
        InsertPoint => {
            i.path(&[(2.0, 15.0), (10.0, 8.0), (18.0, 15.0)], 1.8, BLU);
            i.dot(10.0, 8.0, 2.5, ORG);
            i.line(14.0, 2.0, 14.0, 7.0, 1.8, GRN);
            i.line(11.5, 4.5, 16.5, 4.5, 1.8, GRN);
        }
        Break => {
            i.path(&[(2.0, 15.0), (8.0, 9.0)], 1.8, BLU);
            i.path(&[(12.0, 9.0), (18.0, 15.0)], 1.8, BLU);
            i.line(10.0, 3.0, 10.0, 17.0, 1.2, RED);
            i.dot(8.0, 9.0, 1.8, ORG);
            i.dot(12.0, 9.0, 1.8, ORG);
        }
        DigSnap => {
            i.line(2.0, 17.0, 18.0, 3.0, 2.2, BLU);
            i.line(7.0, 6.0, 13.0, 12.0, 1.8, RED);
            i.line(7.0, 12.0, 13.0, 6.0, 1.8, RED);
        }
        DigProps => {
            i.poly(&[(4.0, 2.0), (16.0, 2.0), (16.0, 18.0), (4.0, 18.0)], Color32::from_rgb(235, 240, 255), 1.0, BLU);
            for k in 0..4 {
                let y = 6.0 + k as f32 * 3.0;
                i.line(6.5, y, 13.5, y, 1.2, BLU);
            }
        }
        DigClose => {
            i.path(&[(3.0, 16.0), (5.0, 4.0), (16.0, 6.0)], 1.6, DRK);
            i.line(16.0, 6.0, 3.0, 16.0, 2.0, RED);
            i.dot(3.0, 16.0, 2.0, ORG);
        }
        DigDelLast => {
            i.path(&[(2.0, 16.0), (8.0, 8.0), (13.0, 11.0)], 1.6, DRK);
            i.dot(8.0, 8.0, 1.8, ORG);
            i.red_x(16.0, 6.0, 3.0);
        }
        DigReactivate => {
            i.path(&[(2.0, 16.0), (7.0, 7.0), (13.0, 12.0)], 1.6, DRK);
            i.ring(13.0, 12.0, 4.0, 1.4, RED);
            i.dot(13.0, 12.0, 1.6, ORG);
        }
        DigFollow => {
            i.path(&[(2.0, 12.0), (6.0, 6.0), (11.0, 9.0), (18.0, 4.0)], 1.4, GRY);
            i.path(&[(2.0, 15.0), (6.0, 9.0), (11.0, 12.0), (18.0, 7.0)], 2.0, GRN);
        }
        DigMidpoint => {
            i.line(2.0, 16.0, 18.0, 4.0, 1.2, GRY);
            i.dot(2.5, 15.5, 2.0, DRK);
            i.dot(17.5, 4.5, 2.0, DRK);
            i.dot(10.0, 10.0, 2.6, ORG);
        }
        DigNewString => {
            i.path(&[(2.0, 15.0), (7.0, 7.0), (12.0, 11.0)], 1.6, GRN);
            i.dot(12.0, 11.0, 1.8, ORG);
            i.text(15.5, 5.0, "S", 10.0, BLU);
        }
        DigNextString => {
            i.path(&[(2.0, 16.0), (6.0, 10.0), (10.0, 13.0)], 1.4, DRK);
            i.poly(&[(6.0, 7.0), (11.0, 7.0), (11.0, 4.0), (17.0, 9.0), (11.0, 14.0), (11.0, 11.0), (6.0, 11.0)], GRN, 0.8, Color32::from_rgb(10, 90, 20));
            i.text(16.5, 3.5, "+1", 8.0, DRK);
        }
        Faces => i.tri_mesh(Color32::from_rgb(60, 130, 230), Color32::from_rgb(20, 60, 160)),
        Edges => i.tri_mesh(Color32::TRANSPARENT, Color32::from_rgb(200, 120, 30)),
        ColourZ => {
            for (k, c) in [(0, Color32::BLUE), (1, Color32::from_rgb(0, 200, 200)), (2, GRN), (3, YEL), (4, ORG), (5, RED)] {
                let y = 16.0 - k as f32 * 2.7;
                i.rect(3.0, y - 2.7, 17.0, y, c, c);
            }
        }
        Lighting => {
            i.dot(10.0, 10.0, 4.5, YEL);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::TAU / 8.0;
                i.line(10.0 + 6.0 * t.cos(), 10.0 + 6.0 * t.sin(), 10.0 + 9.0 * t.cos(), 10.0 + 9.0 * t.sin(), 1.4, ORG);
            }
        }
        InqPoint => {
            i.dot(7.0, 13.0, 4.0, YEL);
            i.ring(7.0, 13.0, 4.0, 1.0, Color32::from_rgb(160, 120, 20));
            i.text(14.0, 6.0, "?", 13.0, BLU);
        }
        Distance => {
            i.line(3.0, 15.0, 17.0, 5.0, 1.4, DRK);
            i.dot(3.0, 15.0, 2.2, RED);
            i.dot(17.0, 5.0, 2.2, RED);
            i.text(7.0, 6.0, "d", 10.0, BLU);
        }
        Angle => {
            i.path(&[(17.0, 4.0), (3.0, 16.0), (18.0, 16.0)], 1.6, DRK);
            i.p.add(Shape::line(
                (0..=8).map(|k| {
                    let t = -(k as f32) / 8.0 * 0.70;
                    i.q(3.0 + 9.0 * t.cos(), 16.0 + 9.0 * t.sin())
                }).collect(),
                Stroke::new(1.4_f32, RED),
            ));
        }
        Report => {
            i.poly(&[(4.0, 2.0), (16.0, 2.0), (16.0, 18.0), (4.0, 18.0)], WHT, 1.0, DRK);
            for k in 0..4 {
                let y = 6.0 + k as f32 * 3.0;
                i.line(6.5, y, 13.5, y, 1.2, BLU);
            }
        }
        DelPoint => {
            i.dot(8.0, 12.0, 3.0, ORG);
            i.red_x(13.0, 7.0, 4.0);
        }
        DelSegment => {
            i.segment_line(BLU);
            i.red_x(12.0, 11.0, 4.5);
        }
        DelString => {
            i.path(&[(2.0, 7.0), (8.0, 3.0), (18.0, 6.0)], 1.5, BLU);
            i.path(&[(2.0, 14.0), (8.0, 10.0), (18.0, 13.0)], 1.5, BLU);
            i.red_x(10.0, 12.0, 5.5);
        }
        Reverse => {
            i.arrow(3.0, 7.0, 17.0, 7.0, BLU);
            i.arrow(17.0, 13.0, 3.0, 13.0, RED);
        }
        CloseSeg => {
            i.poly(&[(3.0, 15.0), (6.0, 4.0), (16.0, 3.0), (17.0, 15.0)], Color32::from_rgb(220, 235, 255), 1.8, BLU);
        }
        OpenSeg => {
            i.path(&[(3.0, 15.0), (6.0, 4.0), (16.0, 3.0), (17.0, 15.0)], 1.8, BLU);
            i.line(5.0, 17.0, 15.0, 17.0, 1.0, RED);
        }
        Renumber => {
            i.text(7.0, 7.0, "1", 11.0, BLU);
            i.arrow(5.0, 13.0, 13.0, 13.0, DRK);
            i.text(15.0, 15.0, "2", 11.0, RED);
        }
        MoveLayer => {
            i.rect(2.0, 6.0, 12.0, 16.0, Color32::from_rgb(220, 235, 255), BLU);
            i.rect(7.0, 2.0, 17.0, 12.0, Color32::from_rgb(255, 240, 200), ORG);
            i.arrow(10.0, 15.0, 18.0, 15.0, DRK);
        }
        CreateDtm => {
            i.poly(&[(2.0, 16.0), (8.0, 4.0), (12.0, 10.0)], Color32::from_rgb(214, 148, 52), 1.0, DRK);
            i.poly(&[(8.0, 4.0), (16.0, 3.0), (12.0, 10.0)], Color32::from_rgb(235, 175, 80), 1.0, DRK);
            i.poly(&[(12.0, 10.0), (16.0, 3.0), (18.0, 16.0)], Color32::from_rgb(190, 120, 40), 1.0, DRK);
            i.poly(&[(2.0, 16.0), (12.0, 10.0), (18.0, 16.0)], Color32::from_rgb(170, 105, 35), 1.0, DRK);
        }
        Contour => {
            i.ring(10.0, 10.0, 8.0, 1.3, GRN);
            i.ring(10.0, 10.0, 5.5, 1.3, ORG);
            i.ring(10.0, 10.0, 3.0, 1.3, RED);
        }
        Volume => {
            i.poly(&[(3.0, 7.0), (10.0, 3.0), (17.0, 7.0), (10.0, 11.0)], Color32::from_rgb(120, 180, 240), 1.0, DRK);
            i.poly(&[(3.0, 7.0), (10.0, 11.0), (10.0, 18.0), (3.0, 14.0)], Color32::from_rgb(70, 130, 210), 1.0, DRK);
            i.poly(&[(10.0, 11.0), (17.0, 7.0), (17.0, 14.0), (10.0, 18.0)], Color32::from_rgb(40, 90, 170), 1.0, DRK);
        }
        CutFill => {
            i.path(&[(1.0, 8.0), (6.0, 5.0), (11.0, 9.0), (19.0, 6.0)], 1.8, GRN);
            i.path(&[(1.0, 13.0), (6.0, 15.0), (12.0, 11.0), (19.0, 14.0)], 1.8, RED);
            i.text(10.0, 11.0, "±", 9.0, DRK);
        }
        RemoveDtm => {
            i.tri_mesh(Color32::from_rgb(214, 148, 52), DRK);
            i.red_x(14.0, 14.0, 4.0);
        }
        Markers => {
            i.segment_line(BLU);
            for (x, y) in [(2.0, 15.0), (7.0, 6.0), (13.0, 12.0), (18.0, 4.0)] {
                i.rect(x - 2.0, y - 2.0, x + 2.0, y + 2.0, RED, RED);
            }
        }
        LabelString => i.text(10.0, 10.0, "+12", 11.0, BLU),
        LabelX => i.text(10.0, 10.0, "X+", 12.0, RED),
        LabelY => i.text(10.0, 10.0, "Y+", 12.0, GRN),
        LabelZ => i.text(10.0, 10.0, "Z+", 12.0, BLU),
        LabelD1 => i.text(10.0, 10.0, "D1", 12.0, DRK),
        LabelsOff => {
            i.text(10.0, 10.0, "abc", 10.0, GRY);
            i.line(2.0, 17.0, 18.0, 3.0, 1.8, RED);
        }
        Grid => {
            for k in 0..5 {
                let t = 2.0 + k as f32 * 4.0;
                i.line(t, 2.0, t, 18.0, 1.0, GRY);
                i.line(2.0, t, 18.0, t, 1.0, GRY);
            }
            i.text(10.0, 10.0, "#", 8.0, Color32::from_rgb(200, 0, 200));
        }
        Background => {
            i.poly(&[(2.0, 2.0), (18.0, 2.0), (2.0, 18.0)], Color32::BLACK, 1.0, DRK);
            i.poly(&[(18.0, 2.0), (18.0, 18.0), (2.0, 18.0)], WHT, 1.0, DRK);
        }
        CursorStyleAct => {
            i.line(10.0, 2.0, 10.0, 18.0, 1.4, DRK);
            i.line(2.0, 10.0, 18.0, 10.0, 1.4, DRK);
            i.ring(10.0, 10.0, 4.0, 1.2, RED);
        }
        ShowAll => {
            i.poly(&[(2.0, 10.0), (6.0, 5.5), (14.0, 5.5), (18.0, 10.0), (14.0, 14.5), (6.0, 14.5)], WHT, 1.4, DRK);
            i.dot(10.0, 10.0, 3.0, BLU);
        }
        HideOthers => {
            i.poly(&[(2.0, 10.0), (6.0, 5.5), (14.0, 5.5), (18.0, 10.0), (14.0, 14.5), (6.0, 14.5)], WHT, 1.4, GRY);
            i.dot(10.0, 10.0, 3.0, GRY);
            i.line(3.0, 17.0, 17.0, 3.0, 1.8, RED);
        }
        Sample => {
            i.ring(10.0, 10.0, 8.0, 1.3, RED);
            i.ring(10.0, 10.0, 6.0, 1.3, GRN);
            i.ring(10.0, 10.0, 4.0, 1.3, BLU);
            i.ring(10.0, 10.0, 2.0, 1.3, YEL);
        }
        ClearMsgs => {
            i.rect(2.0, 4.0, 18.0, 16.0, WHT, DRK);
            for k in 0..3 {
                let y = 7.5 + k as f32 * 3.0;
                i.line(4.0, y, 14.0, y, 1.0, GRY);
            }
            i.poly(&[(11.0, 17.0), (16.0, 10.0), (19.0, 12.0), (14.0, 19.0)], Color32::from_rgb(240, 120, 160), 1.0, DRK);
        }
        Help => {
            i.dot(10.0, 10.0, 8.0, BLU);
            i.text(10.0, 10.0, "?", 13.0, WHT);
        }
    }
}
