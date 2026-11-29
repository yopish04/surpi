//! The Edit toolbar row, in the original's order (point/segment/string move and rotate,
//! delete, insert and copy, renumber, maths, reverse/break/join/close/smooth/expand/edit/new).
//! Icons are drawn here: the item (point, segment, string) at the bottom left and the
//! action at the top right, like the original's layout, in newly drawn shapes.

use crate::app::*;
use crate::edit::{EditFn, EDIT_TOOLBAR};
use eframe::egui::{self, Color32, Pos2, Sense, Shape, Stroke, Vec2};

const YEL: Color32 = Color32::from_rgb(252, 222, 120);
const YEL_EDGE: Color32 = Color32::from_rgb(150, 110, 20);
const BLU: Color32 = Color32::from_rgb(35, 90, 200);
const RED: Color32 = Color32::from_rgb(215, 30, 30);
const GRN: Color32 = Color32::from_rgb(20, 150, 40);
const DRK: Color32 = Color32::from_rgb(40, 40, 40);
const GRY: Color32 = Color32::from_rgb(130, 130, 130);
const ORG: Color32 = Color32::from_rgb(225, 140, 40);
const BRN: Color32 = Color32::from_rgb(140, 90, 30);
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
        let r = egui::Rect::from_min_max(self.q(x0, y0), self.q(x1, y1));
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
        self.p.arrow(self.q(x1, y1), Vec2::new(x2 - x1, y2 - y1), Stroke::new(1.5_f32, c));
    }
    fn badge(&self) {
        self.rect(8.0, 1.0, 19.0, 12.0, YEL, YEL_EDGE);
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Base {
    Point,
    Seg,
    Str,
    None,
}

fn draw_base(i: &Ic, b: Base) {
    match b {
        Base::Point => {
            i.dot(5.0, 15.0, 3.6, ORG);
            i.ring(5.0, 15.0, 3.6, 0.8, Color32::from_rgb(150, 80, 10));
        }
        Base::Seg => i.path(&[(2.0, 7.0), (2.0, 18.0), (12.0, 18.0)], 1.6, BRN),
        Base::Str => {
            i.path(&[(1.5, 6.0), (1.5, 18.5), (12.0, 18.5)], 1.3, BRN);
            i.path(&[(4.0, 6.0), (4.0, 16.0), (12.0, 16.0)], 1.3, BRN);
            i.path(&[(6.5, 6.0), (6.5, 13.5), (12.0, 13.5)], 1.3, BRN);
        }
        Base::None => {}
    }
}

fn draw_edit_icon(i: &Ic, f: EditFn) {
    use EditFn::*;
    let base = match f {
        PointMove | PointDelete | PointInsert | PointMaths | PointEdit => Base::Point,
        SegMove | SegRotate | SegDelete | SegCopy | SegCopyRotate | SegRenumber | SegMaths | SegReverse => Base::Seg,
        StrMove | StrRotate | StrDelete | StrDeleteRange | StrCopy | StrCopyRotate | StrRenumber | StrRenumberRange | StrMaths
        | StrReverse => Base::Str,
        _ => Base::None,
    };
    draw_base(i, base);
    match f {
        PointMove | SegMove | StrMove => {
            i.badge();
            i.arrow(10.0, 3.0, 17.0, 10.0, DRK);
        }
        SegRotate | StrRotate => {
            i.badge();
            i.p.add(Shape::line(
                (0..=10)
                    .map(|k| {
                        let a = 0.3 + k as f32 * 0.5;
                        i.q(13.5 + 3.5 * a.cos(), 6.5 + 3.5 * a.sin())
                    })
                    .collect(),
                Stroke::new(1.4_f32, DRK),
            ));
            i.poly(&[(16.0, 2.0), (18.5, 5.0), (15.0, 5.5)], DRK, 0.0, DRK);
        }
        PointDelete | SegDelete | StrDelete => i.red_x(14.0, 6.0, 3.5),
        StrDeleteRange => {
            i.red_x(14.0, 6.0, 3.5);
            i.text(16.0, 16.0, "R", 8.0, RED);
        }
        LayerClose => {
            i.rect(3.0, 4.0, 17.0, 16.0, Color32::from_rgb(220, 235, 255), BLU);
            i.red_x(10.0, 10.0, 4.0);
        }
        LayerCloseAll => {
            i.rect(2.0, 2.0, 13.0, 11.0, Color32::from_rgb(220, 235, 255), BLU);
            i.rect(5.0, 5.0, 16.0, 14.0, Color32::from_rgb(220, 235, 255), BLU);
            i.rect(8.0, 8.0, 19.0, 17.0, Color32::from_rgb(220, 235, 255), BLU);
            i.red_x(14.0, 13.0, 3.5);
        }
        PointInsert | SegCopy | StrCopy => {
            i.badge();
            i.line(13.5, 3.0, 13.5, 10.0, 1.6, DRK);
            i.line(10.0, 6.5, 17.0, 6.5, 1.6, DRK);
        }
        SegCopyRotate | StrCopyRotate => {
            i.rect(8.0, 1.0, 19.0, 9.0, YEL, YEL_EDGE);
            i.line(13.5, 2.0, 13.5, 8.0, 1.4, DRK);
            i.line(10.5, 5.0, 16.5, 5.0, 1.4, DRK);
            i.rect(8.0, 10.0, 19.0, 18.0, YEL, YEL_EDGE);
            i.ring(13.5, 14.0, 2.5, 1.2, DRK);
        }
        SegRenumber | StrRenumber | StrRenumberRange => {
            i.poly(&[(7.0, 4.0), (17.0, 1.0), (19.0, 7.0), (9.0, 10.0)], Color32::from_rgb(250, 240, 170), 1.0, Color32::from_rgb(120, 90, 20));
            i.text(13.0, 5.5, "12", 7.0, BLU);
            i.line(9.0, 10.0, 17.0, 14.0, 2.0, Color32::from_rgb(150, 90, 220));
            if f == StrRenumberRange {
                i.text(16.0, 16.5, "R", 7.0, RED);
            }
        }
        PointMaths | SegMaths | StrMaths | LayerMaths => {
            let (x0, y0, h) = if f == LayerMaths { (3.0, 3.0, 17.0) } else { (8.0, 1.0, 12.0) };
            i.rect(x0, y0, 19.0, h, WHT, BLU);
            i.rect(x0, y0, 19.0, y0 + 2.5, Color32::from_rgb(120, 160, 230), BLU);
            let mut y = y0 + 5.0;
            while y < h {
                i.line(x0 + 1.0, y, 18.0, y, 0.7, Color32::from_rgb(150, 170, 220));
                y += 2.5;
            }
            i.line((x0 + 19.0) / 2.0, y0 + 2.5, (x0 + 19.0) / 2.0, h, 0.7, Color32::from_rgb(150, 170, 220));
        }
        SegReverse | StrReverse => {
            i.badge();
            i.path(&[(16.0, 9.0), (16.0, 4.0), (11.5, 4.0)], 1.4, DRK);
            i.poly(&[(10.0, 4.0), (12.5, 2.0), (12.5, 6.0)], DRK, 0.0, DRK);
        }
        SegBreak => {
            i.line(3.0, 17.0, 8.0, 12.0, 1.4, BRN);
            i.line(12.0, 8.0, 17.0, 3.0, 1.4, BRN);
            i.line(8.0, 8.0, 12.0, 12.0, 1.4, RED);
            i.line(8.0, 12.0, 12.0, 8.0, 1.4, RED);
        }
        SegJoin => {
            i.line(2.0, 2.0, 9.0, 9.0, 1.4, BRN);
            i.line(11.0, 11.0, 18.0, 18.0, 1.4, BRN);
            i.line(9.0, 9.0, 11.0, 11.0, 1.6, RED);
            i.line(5.0, 2.0, 18.0, 15.0, 1.0, GRN);
        }
        SegClose => {
            i.path(&[(2.0, 18.0), (2.0, 3.0), (17.0, 18.0)], 1.4, BRN);
            let mut x = 3.0;
            while x < 17.0 {
                i.line(x, 18.0, (x + 1.5f32).min(17.0), 18.0, 1.4, RED);
                x += 3.0;
            }
        }
        Smooth => {
            i.path(&[(3.0, 10.0), (6.5, 4.0), (10.0, 10.0), (13.5, 16.0), (17.0, 10.0)], 0.8, GRY);
            i.p.add(Shape::line(
                (0..=20)
                    .map(|k| {
                        let t = k as f32 / 20.0;
                        i.q(3.0 + 14.0 * t, 10.0 - 6.0 * (t * std::f32::consts::TAU).sin())
                    })
                    .collect(),
                Stroke::new(1.6_f32, BLU),
            ));
        }
        Expand => {
            i.path(&[(7.0, 7.0), (13.0, 7.0), (10.0, 13.0), (7.0, 7.0)], 1.2, BRN);
            let pts = [(3.0, 4.0), (17.0, 4.0), (10.0, 18.0), (3.0, 4.0)];
            for w in pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                for k in 0..6 {
                    let t0 = k as f32 / 6.0;
                    let t1 = t0 + 0.09;
                    i.line(a.0 + (b.0 - a.0) * t0, a.1 + (b.1 - a.1) * t0, a.0 + (b.0 - a.0) * t1, a.1 + (b.1 - a.1) * t1, 1.4, GRN);
                }
            }
        }
        PointEdit => {
            i.poly(&[(9.0, 13.0), (16.0, 2.0), (19.0, 4.0), (12.0, 15.0)], Color32::from_rgb(160, 120, 240), 1.0, DRK);
            i.poly(&[(9.0, 13.0), (12.0, 15.0), (8.0, 17.0)], Color32::from_rgb(240, 210, 160), 1.0, DRK);
        }
        PointNew => {
            i.rect(2.0, 4.0, 15.0, 17.0, WHT, BLU);
            i.rect(2.0, 4.0, 15.0, 7.0, Color32::from_rgb(120, 160, 230), BLU);
            i.line(3.0, 10.0, 14.0, 10.0, 0.7, Color32::from_rgb(150, 170, 220));
            i.line(3.0, 13.5, 14.0, 13.5, 0.7, Color32::from_rgb(150, 170, 220));
            i.dot(15.5, 4.5, 4.0, GRN);
            i.line(15.5, 2.0, 15.5, 7.0, 1.4, WHT);
            i.line(13.0, 4.5, 18.0, 4.5, 1.4, WHT);
        }
    }
}

fn grip(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(4.0, 24.0), Sense::hover());
    let p = ui.painter();
    let mut y = r.top() + 4.0;
    while y < r.bottom() - 3.0 {
        p.circle_filled(Pos2::new(r.center().x, y), 0.8, Color32::from_gray(140));
        y += 3.0;
    }
}

impl App {
    pub fn edit_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            grip(ui);
            for (gi, group) in EDIT_TOOLBAR.iter().enumerate() {
                if gi > 0 {
                    ui.add_space(3.0);
                    grip(ui);
                }
                for &f in group.iter() {
                    let on = self.tool == Tool::Edit && self.edit.f == Some(f);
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
                    draw_edit_icon(&ic, f);
                    if resp.on_hover_text(format!("Edit > {}  ({})", f.menu(), f.name())).clicked() {
                        self.edit_start(f);
                    }
                }
            }
        });
    }
}
