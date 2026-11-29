//! Core data: points, segments (strings), DTMs and layers, plus measurements.
//! Rules are documented in MECHANICS.md.

use std::path::PathBuf;

/// Two points closer than this (metres, 3D) are treated as the same point
/// when deciding whether a segment is closed. Estimated (see MECHANICS.md).
pub const CLOSE_TOL: f64 = 0.0005;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct P3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl P3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn dist2d(&self, o: &P3) -> f64 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
    pub fn dist3d(&self, o: &P3) -> f64 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2) + (self.z - o.z).powi(2)).sqrt()
    }
    pub fn sub(&self, o: &P3) -> P3 {
        P3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn cross(&self, o: &P3) -> P3 {
        P3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn dot(&self, o: &P3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn len(&self) -> f64 {
        self.dot(self).sqrt()
    }
}

#[derive(Clone, Debug)]
pub struct Point {
    pub p: P3,
    /// Description fields D1, D2 ... joined with commas, as in the file.
    pub desc: String,
}

impl Point {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { p: P3::new(x, y, z), desc: String::new() }
    }
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub string: u32,
    pub pts: Vec<Point>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Extents {
    pub min: P3,
    pub max: P3,
    pub valid: bool,
}

impl Extents {
    pub fn add(&mut self, p: &P3) {
        if !self.valid {
            self.min = *p;
            self.max = *p;
            self.valid = true;
        } else {
            self.min.x = self.min.x.min(p.x);
            self.min.y = self.min.y.min(p.y);
            self.min.z = self.min.z.min(p.z);
            self.max.x = self.max.x.max(p.x);
            self.max.y = self.max.y.max(p.y);
            self.max.z = self.max.z.max(p.z);
        }
    }
    pub fn merge(&mut self, o: &Extents) {
        if o.valid {
            self.add(&o.min);
            self.add(&o.max);
        }
    }
}

impl Segment {
    pub fn is_closed(&self) -> bool {
        self.pts.len() >= 3 && self.pts[0].p.dist3d(&self.pts[self.pts.len() - 1].p) < CLOSE_TOL
    }
    pub fn len2d(&self) -> f64 {
        self.pts.windows(2).map(|w| w[0].p.dist2d(&w[1].p)).sum()
    }
    pub fn len3d(&self) -> f64 {
        self.pts.windows(2).map(|w| w[0].p.dist3d(&w[1].p)).sum()
    }
    /// Plan area of a closed segment. Clockwise segments give a positive area,
    /// anticlockwise ones a negative area (the original reports the direction this way).
    pub fn signed_area(&self) -> f64 {
        if !self.is_closed() {
            return 0.0;
        }
        let mut s = 0.0;
        let n = self.pts.len();
        for i in 0..n - 1 {
            let a = &self.pts[i].p;
            let b = &self.pts[i + 1].p;
            s += a.x * b.y - b.x * a.y;
        }
        // Standard shoelace is positive for anticlockwise; flip so clockwise is positive.
        -s / 2.0
    }
    pub fn direction(&self) -> &'static str {
        if !self.is_closed() {
            "open"
        } else if self.signed_area() >= 0.0 {
            "clockwise"
        } else {
            "anticlockwise"
        }
    }
    pub fn extents(&self) -> Extents {
        let mut e = Extents::default();
        for p in &self.pts {
            e.add(&p.p);
        }
        e
    }
    /// Point-in-polygon test in plan for a closed segment.
    pub fn contains_xy(&self, x: f64, y: f64) -> bool {
        let n = self.pts.len();
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let pi = &self.pts[i].p;
            let pj = &self.pts[j].p;
            if (pi.y > y) != (pj.y > y) && x < (pj.x - pi.x) * (y - pi.y) / (pj.y - pi.y) + pi.x {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

#[derive(Clone, Debug)]
pub struct Dtm {
    pub verts: Vec<P3>,
    pub tris: Vec<[u32; 3]>,
}

impl Dtm {
    pub fn tri(&self, i: usize) -> [P3; 3] {
        let t = self.tris[i];
        [self.verts[t[0] as usize], self.verts[t[1] as usize], self.verts[t[2] as usize]]
    }
    pub fn plan_area(&self) -> f64 {
        (0..self.tris.len())
            .map(|i| {
                let [a, b, c] = self.tri(i);
                (((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)) / 2.0).abs()
            })
            .sum()
    }
    pub fn surface_area(&self) -> f64 {
        (0..self.tris.len())
            .map(|i| {
                let [a, b, c] = self.tri(i);
                b.sub(&a).cross(&c.sub(&a)).len() / 2.0
            })
            .sum()
    }
    /// Volume enclosed if the triangles form a closed solid (divergence theorem).
    pub fn closed_volume(&self) -> f64 {
        let mut v = 0.0;
        for i in 0..self.tris.len() {
            let [a, b, c] = self.tri(i);
            v += a.dot(&b.cross(&c)) / 6.0;
        }
        v.abs()
    }
    pub fn extents(&self) -> Extents {
        let mut e = Extents::default();
        for t in &self.tris {
            for &i in t {
                e.add(&self.verts[i as usize]);
            }
        }
        e
    }
}

#[derive(Clone, Debug, Default)]
pub struct StrHeader {
    pub location: String,
    pub date: String,
    pub purpose: String,
    pub styles: String,
}

pub struct Layer {
    pub name: String,
    pub segments: Vec<Segment>,
    pub dtm: Option<Dtm>,
    pub header: StrHeader,
    pub axis: [P3; 2],
    pub path: Option<PathBuf>,
    pub visible: bool,
    pub selectable: bool,
    pub modified: bool,
    pub show_faces: bool,
    pub show_edges: bool,
    pub colour_by_z: bool,
    pub undo: Vec<(Vec<Segment>, Option<Dtm>)>,
    pub redo: Vec<(Vec<Segment>, Option<Dtm>)>,
    /// the drawing styles this layer uses (from its file's header); None = the app's default
    pub styles: Option<std::rc::Rc<crate::styles::StyleSet>>,
    /// DTM object number, for the face colour in the styles' TRIOBJECTS
    pub dtm_object: u32,
    /// bumped on every undoable change, so drawing caches know to rebuild
    pub gen: u64,
    cache: std::cell::Cell<Option<(u64, Extents, usize)>>,
}

impl Layer {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            segments: Vec::new(),
            dtm: None,
            header: StrHeader::default(),
            axis: [P3::default(); 2],
            path: None,
            visible: true,
            selectable: true,
            modified: false,
            show_faces: true,
            show_edges: false,
            colour_by_z: false,
            undo: Vec::new(),
            redo: Vec::new(),
            styles: None,
            dtm_object: 1,
            gen: 0,
            cache: std::cell::Cell::new(None),
        }
    }
    pub fn push_undo(&mut self) {
        self.gen += 1;
        self.undo.push((self.segments.clone(), self.dtm.clone()));
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.modified = true;
    }
    pub fn pop_undo(&mut self) -> bool {
        self.gen += 1;
        if let Some((s, d)) = self.undo.pop() {
            let cur_s = std::mem::replace(&mut self.segments, s);
            let cur_d = std::mem::replace(&mut self.dtm, d);
            self.redo.push((cur_s, cur_d));
            self.modified = true;
            true
        } else {
            false
        }
    }
    pub fn pop_redo(&mut self) -> bool {
        self.gen += 1;
        if let Some((s, d)) = self.redo.pop() {
            self.undo.push((self.segments.clone(), self.dtm.clone()));
            self.segments = s;
            self.dtm = d;
            self.modified = true;
            true
        } else {
            false
        }
    }
    fn cache_key(&self) -> u64 {
        self.gen.wrapping_mul(1_000_003) ^ (self.undo.len() as u64) << 40 ^ (self.redo.len() as u64) << 50 ^ (self.segments.len() as u64) << 20 ^ self.dtm.as_ref().map(|d| d.tris.len() as u64).unwrap_or(0)
    }
    fn fill_cache(&self) -> (Extents, usize) {
        let k = self.cache_key();
        if let Some((ck, e, n)) = self.cache.get() {
            if ck == k {
                return (e, n);
            }
        }
        let e = self.extents();
        let n = self.point_count();
        self.cache.set(Some((k, e, n)));
        (e, n)
    }
    /// Extents, remembered until the layer changes.
    pub fn extents_cached(&self) -> Extents {
        self.fill_cache().0
    }
    pub fn point_count_cached(&self) -> usize {
        self.fill_cache().1
    }
    pub fn extents(&self) -> Extents {
        let mut e = Extents::default();
        for s in &self.segments {
            e.merge(&s.extents());
        }
        if let Some(d) = &self.dtm {
            e.merge(&d.extents());
        }
        e
    }
    pub fn point_count(&self) -> usize {
        self.segments.iter().map(|s| s.pts.len()).sum()
    }
    pub fn string_numbers(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.segments.iter().map(|s| s.string).collect();
        v.sort();
        v.dedup();
        v
    }
}

/// Bearing clockwise from north (the +Y axis), in decimal degrees 0..360.
pub fn bearing_deg(a: &P3, b: &P3) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut d = dx.atan2(dy).to_degrees();
    if d < 0.0 {
        d += 360.0;
    }
    d
}

/// Decimal degrees to the DDD.MMSS style the original reports angles in.
pub fn to_dddmmss(deg: f64) -> String {
    let total_sec = (deg * 3600.0).round() as i64;
    let d = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    format!("{}.{:02}{:02}", d, m, s)
}
