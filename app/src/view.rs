//! Camera, colours and the built-in sample data.

use crate::model::*;
use eframe::egui::{Color32, Pos2, Rect};

#[derive(Clone, Copy)]
pub struct Camera {
    pub center: P3,
    /// screen pixels per metre
    pub scale: f64,
    /// rotation about the vertical axis, degrees
    pub az: f64,
    /// viewing elevation, degrees (90 = plan, looking straight down)
    pub el: f64,
    /// vertical exaggeration ("Z scale" on the toolbar)
    pub zscale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self { center: P3::default(), scale: 1.0, az: 0.0, el: 90.0, zscale: 1.0 }
    }
}

impl Camera {
    /// Screen position and depth (larger depth = further away).
    pub fn project(&self, p: &P3, c: Pos2) -> (Pos2, f64) {
        let mut d = p.sub(&self.center);
        d.z *= self.zscale;
        let (sa, ca) = self.az.to_radians().sin_cos();
        let xr = d.x * ca - d.y * sa;
        let yr = d.x * sa + d.y * ca;
        let (se, ce) = self.el.to_radians().sin_cos();
        let up = yr * se + d.z * ce;
        let depth = yr * ce - d.z * se;
        (Pos2::new((c.x as f64 + xr * self.scale) as f32, (c.y as f64 - up * self.scale) as f32), depth)
    }

    /// The world point under a screen position, on the horizontal plane at height z.
    pub fn unproject(&self, s: Pos2, c: Pos2, z: f64) -> Option<P3> {
        let xr = (s.x - c.x) as f64 / self.scale;
        let up = -(s.y - c.y) as f64 / self.scale;
        let (se, ce) = self.el.to_radians().sin_cos();
        let (sa, ca) = self.az.to_radians().sin_cos();
        if se.abs() < 0.05 {
            // section view: use the vertical plane through the view centre
            let yr = up * se;
            let dz = up * ce / self.zscale.max(1e-9);
            let dx = xr * ca + yr * sa;
            let dy = -xr * sa + yr * ca;
            return Some(P3::new(self.center.x + dx, self.center.y + dy, self.center.z + dz));
        }
        let dz = (z - self.center.z) * self.zscale;
        let yr = (up - dz * ce) / se;
        let dx = xr * ca + yr * sa;
        let dy = -xr * sa + yr * ca;
        Some(P3::new(self.center.x + dx, self.center.y + dy, z))
    }

    pub fn fit(&mut self, e: &Extents, rect: Rect) {
        if !e.valid {
            return;
        }
        self.center = P3::new((e.min.x + e.max.x) / 2.0, (e.min.y + e.max.y) / 2.0, (e.min.z + e.max.z) / 2.0);
        let w = rect.width().max(50.0) as f64;
        let h = rect.height().max(50.0) as f64;
        // fit the projected corners of the extents box
        self.scale = 1.0;
        let o = Pos2::ZERO;
        let (mut minx, mut maxx, mut miny, mut maxy) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &x in &[e.min.x, e.max.x] {
            for &y in &[e.min.y, e.max.y] {
                for &z in &[e.min.z, e.max.z] {
                    let (p, _) = self.project(&P3::new(x, y, z), o);
                    minx = minx.min(p.x as f64);
                    maxx = maxx.max(p.x as f64);
                    miny = miny.min(p.y as f64);
                    maxy = maxy.max(p.y as f64);
                }
            }
        }
        let bw = (maxx - minx).max(1.0);
        let bh = (maxy - miny).max(1.0);
        self.scale = (w / bw).min(h / bh) * 0.9;
    }
}

/// The original's value ramp: blue, cyan, green, yellow, orange, red, magenta, purple
/// (function 0x1404d8b60). `t` runs 0..1.
pub fn ramp(t: f64) -> Color32 {
    const R: [(f32, f32, f32); 8] = [
        (0.0, 0.0, 1.0),
        (0.0, 1.0, 1.0),
        (0.0, 0.8, 0.0),
        (1.0, 1.0, 0.0),
        (1.0, 0.55, 0.0),
        (1.0, 0.0, 0.0),
        (1.0, 0.0, 1.0),
        (0.55, 0.0, 0.8),
    ];
    let t = t.clamp(0.0, 1.0) as f32 * 7.0;
    let i = (t.floor() as usize).min(6);
    let f = t - i as f32;
    let a = R[i];
    let b = R[i + 1];
    let m = |x: f32, y: f32| ((x + (y - x) * f) * 255.0) as u8;
    Color32::from_rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn shape(t: f64, a: f64, b: f64, k: f64) -> (f64, f64) {
    // rounded-rectangle outline (superellipse) with a gentle wobble
    let c = t.cos();
    let s = t.sin();
    let e = 2.0 / 3.2;
    let x = a * c.signum() * c.abs().powf(e);
    let y = b * s.signum() * s.abs().powf(e);
    let w = 1.0 + 0.035 * (3.0 * t + k * 0.7).sin() + 0.02 * (5.0 * t + 1.3).cos();
    (x * w, y * w)
}

/// A sample open pit: crest and toe strings for each bench plus a surrounding topography outline.
pub fn sample_pit() -> Layer {
    let mut layer = Layer::new("sample_pit.str");
    layer.header.location = "sample_pit".into();
    layer.header.date = crate::files::today();
    layer.header.purpose = "Sample open pit".into();
    layer.header.styles = "styles.ssi".into();
    let cx = 2100.0;
    let cy = 7020.0;
    let rot = 40f64.to_radians();
    let place = |x: f64, y: f64| (cx + x * rot.cos() - y * rot.sin(), cy + x * rot.sin() + y * rot.cos());
    let n = 96;
    let benches = 10;
    for k in 0..benches {
        let kf = k as f64;
        let z = 160.0 - 10.0 * kf;
        for (off, dz) in [(0.0, 0.0), (6.0, -10.0)] {
            if k == benches - 1 && off > 0.0 {
                // pit floor
            }
            let a = 330.0 - 11.0 * kf - off;
            let b = 200.0 - 11.0 * kf - off;
            if a < 30.0 || b < 20.0 {
                continue;
            }
            let mut pts = Vec::new();
            for i in 0..n {
                let t = i as f64 / n as f64 * std::f64::consts::TAU;
                let (x, y) = shape(t, a, b, kf);
                let (wx, wy) = place(x, y);
                pts.push(Point::new(wx, wy, z + dz));
            }
            let first = pts[0].clone();
            pts.push(first);
            layer.segments.push(Segment { string: (k + 1) as u32, pts });
        }
    }
    // surrounding topography outline and a haul road line
    let mut topo = Vec::new();
    for i in 0..n {
        let t = i as f64 / n as f64 * std::f64::consts::TAU;
        let (x, y) = shape(t, 390.0, 255.0, 0.0);
        let (wx, wy) = place(x, y);
        topo.push(Point::new(wx, wy, 165.0 + 6.0 * (2.0 * t).sin()));
    }
    let f = topo[0].clone();
    topo.push(f);
    // clockwise, so it can serve as an inclusion boundary for a DTM
    topo.reverse();
    layer.segments.push(Segment { string: 12, pts: topo });
    let mut road = Vec::new();
    for i in 0..12 {
        let t = i as f64 / 11.0;
        let (wx, wy) = place(330.0 + 160.0 * t, -40.0 + 30.0 * (t * 3.0).sin());
        road.push(Point::new(wx, wy, 160.0 + 2.0 * t));
    }
    layer.segments.push(Segment { string: 7, pts: road });
    layer.axis = [P3::new(1700.0, 7020.0, 160.0), P3::new(2500.0, 7020.0, 160.0)];
    layer
}
