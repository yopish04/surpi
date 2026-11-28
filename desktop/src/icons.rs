//! Line icons drawn in the original's two-colour style (blue outline, red detail).

use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

pub const BLUE: Color32 = Color32::from_rgb(0x2E, 0x6C, 0xF6);
pub const RED: Color32 = Color32::from_rgb(0xF0, 0x44, 0x3A);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Info,
    Globe,
    Database,
    Export,
    Import,
    Code,
    Gear,
    About,
    Plug,
    Rover,
    Base,
    Static,
    Satellite,
    Link,
    Device,
    Reset,
    Pin,
    Stake,
    LineStake,
    Polyline,
    Settings2,
    Convert,
    Inverse,
    Forward,
    Area,
    Angle,
    TwoLines,
    Offset,
    Intersect,
    Earth,
    Calc,
    Elevation,
    Localize,
}

fn p(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.left() + r.width() * x, r.top() + r.height() * y)
}

pub fn draw(painter: &Painter, r: Rect, icon: Icon) {
    let w = (r.width() / 22.0).max(1.6);
    let b = Stroke::new(w, BLUE);
    let rd = Stroke::new(w, RED);
    let line = |a: (f32, f32), c: (f32, f32), s: Stroke| {
        painter.line_segment([p(r, a.0, a.1), p(r, c.0, c.1)], s);
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, s: Stroke| {
        painter.rect_stroke(Rect::from_min_max(p(r, x0, y0), p(r, x1, y1)), 2.0, s, egui::StrokeKind::Middle);
    };
    let circle = |x: f32, y: f32, rad: f32, s: Stroke| {
        painter.circle_stroke(p(r, x, y), r.width() * rad, s);
    };
    let poly = |pts: &[(f32, f32)], closed: bool, s: Stroke| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(r, x, y)).collect();
        if closed {
            painter.add(Shape::closed_line(v, s));
        } else {
            painter.add(Shape::line(v, s));
        }
    };
    match icon {
        Icon::Folder => {
            poly(&[(0.15, 0.25), (0.42, 0.25), (0.5, 0.33), (0.85, 0.33), (0.85, 0.8), (0.15, 0.8)], true, b);
            line((0.3, 0.5), (0.7, 0.5), rd);
            line((0.3, 0.64), (0.7, 0.64), rd);
        }
        Icon::Info => {
            rect(0.22, 0.15, 0.78, 0.85, b);
            line((0.34, 0.35), (0.66, 0.35), rd);
            line((0.34, 0.5), (0.66, 0.5), rd);
            line((0.34, 0.65), (0.55, 0.65), rd);
        }
        Icon::Globe | Icon::Earth => {
            circle(0.5, 0.5, 0.32, b);
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.5), vec2(r.width() * 0.13, r.height() * 0.32), b));
            line((0.18, 0.5), (0.82, 0.5), rd);
            if icon == Icon::Earth {
                line((0.25, 0.33), (0.75, 0.33), rd);
                line((0.25, 0.67), (0.75, 0.67), rd);
            }
        }
        Icon::Database => {
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.25), vec2(r.width() * 0.28, r.height() * 0.09), b));
            line((0.22, 0.25), (0.22, 0.75), b);
            line((0.78, 0.25), (0.78, 0.75), b);
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.5), vec2(r.width() * 0.28, r.height() * 0.09), rd));
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.75), vec2(r.width() * 0.28, r.height() * 0.09), b));
        }
        Icon::Export | Icon::Import => {
            poly(&[(0.25, 0.15), (0.6, 0.15), (0.75, 0.3), (0.75, 0.85), (0.25, 0.85)], true, b);
            if icon == Icon::Export {
                line((0.5, 0.7), (0.5, 0.38), rd);
                poly(&[(0.38, 0.5), (0.5, 0.38), (0.62, 0.5)], false, rd);
            } else {
                line((0.5, 0.38), (0.5, 0.7), rd);
                poly(&[(0.38, 0.58), (0.5, 0.7), (0.62, 0.58)], false, rd);
            }
        }
        Icon::Code => {
            poly(&[(0.38, 0.28), (0.18, 0.5), (0.38, 0.72)], false, b);
            poly(&[(0.62, 0.28), (0.82, 0.5), (0.62, 0.72)], false, b);
            line((0.56, 0.22), (0.44, 0.78), rd);
        }
        Icon::Gear | Icon::Settings2 => {
            circle(0.5, 0.5, 0.26, b);
            circle(0.5, 0.5, 0.1, rd);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let c = p(r, 0.5, 0.5);
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * r.width() * 0.26, c + d * r.width() * 0.36], b);
            }
        }
        Icon::About => {
            circle(0.5, 0.5, 0.32, b);
            line((0.5, 0.45), (0.5, 0.7), rd);
            painter.circle_filled(p(r, 0.5, 0.33), w, RED);
        }
        Icon::Plug | Icon::Device => {
            rect(0.3, 0.15, 0.7, 0.85, b);
            line((0.42, 0.75), (0.58, 0.75), rd);
            if icon == Icon::Plug {
                poly(&[(0.4, 0.3), (0.5, 0.45), (0.6, 0.3)], false, rd);
            } else {
                rect(0.36, 0.24, 0.64, 0.6, rd);
            }
        }
        Icon::Rover | Icon::Base | Icon::Static => {
            line((0.5, 0.35), (0.5, 0.85), b);
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.27), vec2(r.width() * 0.2, r.height() * 0.1), b));
            if icon == Icon::Base {
                line((0.5, 0.6), (0.25, 0.88), b);
                line((0.5, 0.6), (0.75, 0.88), b);
            }
            if icon == Icon::Static {
                rect(0.62, 0.55, 0.85, 0.75, rd);
            } else {
                painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.15), vec2(r.width() * 0.3, r.height() * 0.08), rd));
            }
        }
        Icon::Satellite => {
            rect(0.4, 0.4, 0.6, 0.6, b);
            rect(0.12, 0.42, 0.34, 0.58, rd);
            rect(0.66, 0.42, 0.88, 0.58, rd);
            line((0.34, 0.5), (0.4, 0.5), b);
            line((0.6, 0.5), (0.66, 0.5), b);
            line((0.5, 0.6), (0.5, 0.75), b);
        }
        Icon::Link => {
            line((0.2, 0.8), (0.2, 0.65), b);
            line((0.4, 0.8), (0.4, 0.5), b);
            line((0.6, 0.8), (0.6, 0.35), b);
            line((0.8, 0.8), (0.8, 0.2), rd);
        }
        Icon::Reset => {
            painter.add(Shape::Path(egui::epaint::PathShape::line(
                (0..=24)
                    .map(|i| {
                        let a = 0.6 + i as f32 / 24.0 * 5.0;
                        p(r, 0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin())
                    })
                    .collect(),
                b,
            )));
            poly(&[(0.66, 0.2), (0.8, 0.33), (0.62, 0.38)], false, rd);
        }
        Icon::Pin => {
            circle(0.5, 0.35, 0.17, b);
            circle(0.5, 0.35, 0.06, b);
            line((0.5, 0.52), (0.5, 0.75), b);
            painter.add(Shape::ellipse_stroke(p(r, 0.5, 0.78), vec2(r.width() * 0.3, r.height() * 0.08), rd));
        }
        Icon::Stake => {
            poly(&[(0.5, 0.82), (0.4, 0.5), (0.6, 0.5)], true, b);
            line((0.5, 0.5), (0.5, 0.18), b);
            poly(&[(0.5, 0.18), (0.75, 0.26), (0.5, 0.34)], true, rd);
        }
        Icon::LineStake => {
            line((0.15, 0.8), (0.85, 0.2), b);
            painter.circle_filled(p(r, 0.15, 0.8), w * 1.6, BLUE);
            painter.circle_filled(p(r, 0.85, 0.2), w * 1.6, BLUE);
            line((0.35, 0.3), (0.55, 0.53), rd);
            circle(0.33, 0.28, 0.05, rd);
        }
        Icon::Polyline => {
            poly(&[(0.15, 0.75), (0.35, 0.35), (0.6, 0.6), (0.85, 0.22)], false, b);
            for (x, y) in [(0.15, 0.75), (0.35, 0.35), (0.6, 0.6), (0.85, 0.22)] {
                painter.circle_filled(p(r, x, y), w * 1.3, RED);
            }
        }
        Icon::Convert => {
            line((0.2, 0.38), (0.78, 0.38), b);
            poly(&[(0.65, 0.26), (0.78, 0.38), (0.65, 0.5)], false, b);
            line((0.8, 0.62), (0.22, 0.62), rd);
            poly(&[(0.35, 0.5), (0.22, 0.62), (0.35, 0.74)], false, rd);
        }
        Icon::Inverse | Icon::Forward => {
            line((0.22, 0.78), (0.78, 0.22), b);
            painter.circle_filled(p(r, 0.22, 0.78), w * 1.6, BLUE);
            if icon == Icon::Inverse {
                painter.circle_filled(p(r, 0.78, 0.22), w * 1.6, BLUE);
            } else {
                poly(&[(0.62, 0.22), (0.78, 0.22), (0.78, 0.38)], false, b);
            }
            line((0.22, 0.78), (0.22, 0.3), rd);
            painter.add(Shape::Path(egui::epaint::PathShape::line(
                (0..=10).map(|i| { let a = -1.5708 + i as f32 / 10.0 * 0.785; p(r, 0.22 + 0.25 * a.cos(), 0.78 + 0.25 * a.sin()) }).collect(),
                rd,
            )));
        }
        Icon::Area => {
            poly(&[(0.18, 0.7), (0.3, 0.25), (0.7, 0.18), (0.85, 0.6), (0.5, 0.82)], true, b);
            line((0.35, 0.55), (0.65, 0.55), rd);
            line((0.5, 0.4), (0.5, 0.7), rd);
        }
        Icon::Angle => {
            line((0.2, 0.8), (0.85, 0.8), b);
            line((0.2, 0.8), (0.65, 0.2), b);
            painter.add(Shape::Path(egui::epaint::PathShape::line(
                (0..=10).map(|i| { let a = -0.927 * i as f32 / 10.0; p(r, 0.2 + 0.3 * a.cos(), 0.8 + 0.3 * a.sin()) }).collect(),
                rd,
            )));
        }
        Icon::TwoLines => {
            line((0.15, 0.25), (0.85, 0.75), b);
            line((0.15, 0.75), (0.85, 0.25), b);
            circle(0.5, 0.5, 0.12, rd);
        }
        Icon::Offset => {
            line((0.15, 0.7), (0.85, 0.7), b);
            line((0.5, 0.7), (0.5, 0.3), rd);
            painter.circle_filled(p(r, 0.5, 0.28), w * 1.8, RED);
            line((0.45, 0.62), (0.55, 0.62), rd);
        }
        Icon::Intersect => {
            line((0.15, 0.3), (0.85, 0.65), b);
            line((0.3, 0.85), (0.65, 0.15), b);
            painter.circle_filled(p(r, 0.5, 0.48), w * 1.8, RED);
        }
        Icon::Calc => {
            rect(0.25, 0.15, 0.75, 0.85, b);
            rect(0.33, 0.23, 0.67, 0.38, rd);
            for (x, y) in [(0.37, 0.52), (0.5, 0.52), (0.63, 0.52), (0.37, 0.67), (0.5, 0.67), (0.63, 0.67)] {
                painter.circle_filled(p(r, x, y), w * 1.1, BLUE);
            }
        }
        Icon::Elevation => {
            poly(&[(0.12, 0.82), (0.4, 0.35), (0.55, 0.55), (0.7, 0.4), (0.88, 0.82)], true, b);
            line((0.4, 0.2), (0.4, 0.35), rd);
            poly(&[(0.33, 0.27), (0.4, 0.2), (0.47, 0.27)], false, rd);
        }
        Icon::Localize => {
            rect(0.18, 0.18, 0.82, 0.82, b);
            line((0.5, 0.25), (0.5, 0.75), rd);
            line((0.25, 0.5), (0.75, 0.5), rd);
            circle(0.5, 0.5, 0.12, b);
        }
    }
}

/// Small top-bar glyph: satellite.
pub fn title_satellite(painter: &Painter, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new(1.6_f32, col);
    painter.rect_stroke(Rect::from_center_size(c, vec2(s * 0.3, s * 0.3)), 1.0, st, egui::StrokeKind::Middle);
    painter.rect_stroke(Rect::from_center_size(c - vec2(s * 0.33, 0.0), vec2(s * 0.24, s * 0.16)), 0.0, st, egui::StrokeKind::Middle);
    painter.rect_stroke(Rect::from_center_size(c + vec2(s * 0.33, 0.0), vec2(s * 0.24, s * 0.16)), 0.0, st, egui::StrokeKind::Middle);
}

/// Small top-bar glyph: receiver (filled when connected).
pub fn title_device(painter: &Painter, c: Pos2, s: f32, connected: bool) {
    let col = if connected { Color32::from_rgb(0x4C, 0xD9, 0x64) } else { Color32::from_rgb(0xE5, 0xE9, 0xEC) };
    let st = Stroke::new(1.6_f32, col);
    painter.line_segment([c + vec2(0.0, -s * 0.15), c + vec2(0.0, s * 0.42)], st);
    painter.add(Shape::ellipse_stroke(c + vec2(0.0, -s * 0.22), vec2(s * 0.26, s * 0.12), st));
    if !connected {
        painter.line_segment([c + vec2(-s * 0.35, -s * 0.4), c + vec2(s * 0.35, s * 0.4)], Stroke::new(1.6_f32, RED));
    }
}
