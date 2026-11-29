//! DTM creation (constrained Delaunay with strings as breaklines), contours and volumes.

use crate::model::*;
use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct V {
    p: Point2<f64>,
    z: f64,
}

impl HasPosition for V {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.p
    }
}

pub struct DtmResult {
    pub dtm: Dtm,
    pub points: usize,
    pub breaklines_used: usize,
    pub breaklines_skipped: usize,
    pub removed_outside: usize,
}

/// Make a DTM from a layer's points. Segments become breaklines when `breaklines` is on.
/// Triangles whose centre lies outside the boundary string (if given) are removed:
/// clockwise boundary segments include, anticlockwise ones exclude.
pub fn create_dtm(segments: &[Segment], breaklines: bool, boundary: Option<u32>) -> Result<DtmResult, String> {
    let mut cdt: ConstrainedDelaunayTriangulation<V> = ConstrainedDelaunayTriangulation::new();
    let mut handles: Vec<Vec<spade::handles::FixedVertexHandle>> = Vec::new();
    let mut count = 0;
    for s in segments {
        // boundary points are used as data and as breaklines too
        let mut hs = Vec::new();
        for p in &s.pts {
            if !p.p.x.is_finite() || !p.p.y.is_finite() {
                continue;
            }
            match cdt.insert(V { p: Point2::new(p.p.x, p.p.y), z: p.p.z }) {
                Ok(h) => {
                    hs.push(h);
                    count += 1;
                }
                Err(_) => {}
            }
        }
        handles.push(hs);
    }
    if cdt.num_vertices() < 3 {
        return Err("At least 3 distinct points are needed to make a DTM".into());
    }
    let mut used = 0;
    let mut skipped = 0;
    if breaklines {
        for hs in &handles {
            for w in hs.windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                if cdt.can_add_constraint(w[0], w[1]) {
                    cdt.add_constraint(w[0], w[1]);
                    used += 1;
                } else {
                    skipped += 1;
                }
            }
        }
    }
    let mut verts = Vec::with_capacity(cdt.num_vertices());
    let mut index: HashMap<usize, u32> = HashMap::new();
    for v in cdt.vertices() {
        let d = v.data();
        index.insert(v.fix().index(), verts.len() as u32);
        verts.push(P3::new(d.p.x, d.p.y, d.z));
    }
    let bsegs: Vec<&Segment> = match boundary {
        Some(b) => segments.iter().filter(|s| s.string == b && s.is_closed()).collect(),
        None => Vec::new(),
    };
    let mut tris = Vec::new();
    let mut removed = 0;
    for f in cdt.inner_faces() {
        let vs = f.vertices();
        let t = [index[&vs[0].fix().index()], index[&vs[1].fix().index()], index[&vs[2].fix().index()]];
        if !bsegs.is_empty() {
            let a = verts[t[0] as usize];
            let b = verts[t[1] as usize];
            let c = verts[t[2] as usize];
            let cx = (a.x + b.x + c.x) / 3.0;
            let cy = (a.y + b.y + c.y) / 3.0;
            let mut score = 0i32;
            for s in &bsegs {
                if s.contains_xy(cx, cy) {
                    score += if s.signed_area() >= 0.0 { 1 } else { -1 };
                }
            }
            if score <= 0 {
                removed += 1;
                continue;
            }
        }
        tris.push(t);
    }
    Ok(DtmResult { dtm: Dtm { verts, tris }, points: count, breaklines_used: used, breaklines_skipped: skipped, removed_outside: removed })
}

/// Quick lookup of the DTM height at a plan position.
#[allow(dead_code)]
pub struct HeightIndex<'a> {
    dtm: &'a Dtm,
    min: P3,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

#[allow(dead_code)]
impl<'a> HeightIndex<'a> {
    pub fn new(dtm: &'a Dtm) -> Self {
        let e = dtm.extents();
        let n = ((dtm.tris.len() as f64).sqrt().ceil() as usize).clamp(1, 1024);
        let w = (e.max.x - e.min.x).max(1e-6);
        let h = (e.max.y - e.min.y).max(1e-6);
        let cell = (w.max(h) / n as f64).max(1e-6);
        let nx = (w / cell).ceil() as usize + 1;
        let ny = (h / cell).ceil() as usize + 1;
        let mut cells = vec![Vec::new(); nx * ny];
        for (i, _) in dtm.tris.iter().enumerate() {
            let [a, b, c] = dtm.tri(i);
            let x0 = ((a.x.min(b.x).min(c.x) - e.min.x) / cell).floor().max(0.0) as usize;
            let x1 = ((a.x.max(b.x).max(c.x) - e.min.x) / cell).floor().max(0.0) as usize;
            let y0 = ((a.y.min(b.y).min(c.y) - e.min.y) / cell).floor().max(0.0) as usize;
            let y1 = ((a.y.max(b.y).max(c.y) - e.min.y) / cell).floor().max(0.0) as usize;
            for yy in y0..=y1.min(ny - 1) {
                for xx in x0..=x1.min(nx - 1) {
                    cells[yy * nx + xx].push(i as u32);
                }
            }
        }
        Self { dtm, min: e.min, cell, nx, ny, cells }
    }

    pub fn z_at(&self, x: f64, y: f64) -> Option<f64> {
        let cx = ((x - self.min.x) / self.cell).floor();
        let cy = ((y - self.min.y) / self.cell).floor();
        if cx < 0.0 || cy < 0.0 || cx as usize >= self.nx || cy as usize >= self.ny {
            return None;
        }
        for &ti in &self.cells[cy as usize * self.nx + cx as usize] {
            let [a, b, c] = self.dtm.tri(ti as usize);
            let det = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
            if det.abs() < 1e-12 {
                continue;
            }
            let l1 = ((b.y - c.y) * (x - c.x) + (c.x - b.x) * (y - c.y)) / det;
            let l2 = ((c.y - a.y) * (x - c.x) + (a.x - c.x) * (y - c.y)) / det;
            let l3 = 1.0 - l1 - l2;
            let eps = -1e-9;
            if l1 >= eps && l2 >= eps && l3 >= eps {
                return Some(l1 * a.z + l2 * b.z + l3 * c.z);
            }
        }
        None
    }
}

fn tri_area2d(a: &P3, b: &P3, c: &P3) -> f64 {
    (((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)) / 2.0).abs()
}

/// Keep the part of a triangle on one side of the plane z = z0 (above when `above`).
fn clip(tri: &[P3; 3], z0: f64, above: bool) -> Vec<P3> {
    let inside = |p: &P3| if above { p.z >= z0 } else { p.z <= z0 };
    let mut out = Vec::new();
    for i in 0..3 {
        let a = tri[i];
        let b = tri[(i + 1) % 3];
        let ia = inside(&a);
        let ib = inside(&b);
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (z0 - a.z) / (b.z - a.z);
            out.push(P3::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y), z0));
        }
    }
    out
}

/// Exact volume between a DTM and the horizontal plane z0: (above, below, plan area).
pub fn volume_to_plane(dtm: &Dtm, z0: f64) -> (f64, f64, f64) {
    let mut above = 0.0;
    let mut below = 0.0;
    let mut area = 0.0;
    for i in 0..dtm.tris.len() {
        let t = dtm.tri(i);
        area += tri_area2d(&t[0], &t[1], &t[2]);
        for (side, acc) in [(true, &mut above), (false, &mut below)] {
            let poly = clip(&t, z0, side);
            if poly.len() < 3 {
                continue;
            }
            for k in 1..poly.len() - 1 {
                let (a, b, c) = (poly[0], poly[k], poly[k + 1]);
                let mean = (a.z + b.z + c.z) / 3.0;
                *acc += tri_area2d(&a, &b, &c) * (mean - z0).abs();
            }
        }
    }
    (above, below, area)
}

#[allow(dead_code)]
pub struct CutFill {
    pub cut: f64,
    pub fill: f64,
    pub common_area: f64,
    pub cell: f64,
    pub samples: usize,
}

/// Cut and fill between an original surface and a design surface by sampling a grid of
/// cells (estimated method). Cut = design below original; fill = design above original.
/// Grid-sampled cut and fill (kept for checks; the dialog uses the exact method in volume.rs).
#[allow(dead_code)]
pub fn cut_fill(original: &Dtm, design: &Dtm, cell: f64) -> CutFill {
    let a = HeightIndex::new(original);
    let b = HeightIndex::new(design);
    let ea = original.extents();
    let eb = design.extents();
    let x0 = ea.min.x.max(eb.min.x);
    let x1 = ea.max.x.min(eb.max.x);
    let y0 = ea.min.y.max(eb.min.y);
    let y1 = ea.max.y.min(eb.max.y);
    let mut r = CutFill { cut: 0.0, fill: 0.0, common_area: 0.0, cell, samples: 0 };
    if x1 <= x0 || y1 <= y0 || cell <= 0.0 {
        return r;
    }
    let ca = cell * cell;
    let mut y = y0 + cell / 2.0;
    while y < y1 {
        let mut x = x0 + cell / 2.0;
        while x < x1 {
            if let (Some(za), Some(zb)) = (a.z_at(x, y), b.z_at(x, y)) {
                let d = zb - za;
                if d < 0.0 {
                    r.cut += -d * ca;
                } else {
                    r.fill += d * ca;
                }
                r.common_area += ca;
                r.samples += 1;
            }
            x += cell;
        }
        y += cell;
    }
    r
}

/// Contour lines through a DTM at every `interval` between zmin and zmax.
pub fn contours(dtm: &Dtm, interval: f64, zmin: f64, zmax: f64) -> Vec<(f64, Vec<P3>)> {
    let mut out = Vec::new();
    if interval <= 0.0 {
        return out;
    }
    let mut level = (zmin / interval).ceil() * interval;
    let mut guard = 0;
    while level <= zmax + 1e-9 && guard < 5000 {
        guard += 1;
        // each crossing is identified by the DTM edge it lies on
        let mut pts: HashMap<(u32, u32), P3> = HashMap::new();
        let mut links: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
        for t in &dtm.tris {
            let v = [dtm.verts[t[0] as usize], dtm.verts[t[1] as usize], dtm.verts[t[2] as usize]];
            let d: Vec<f64> = v.iter().map(|p| { let x = p.z - level; if x == 0.0 { 1e-9 } else { x } }).collect();
            let mut cross = Vec::new();
            for (i, j) in [(0usize, 1usize), (1, 2), (2, 0)] {
                if (d[i] > 0.0) != (d[j] > 0.0) {
                    let s = d[i] / (d[i] - d[j]);
                    let p = P3::new(v[i].x + s * (v[j].x - v[i].x), v[i].y + s * (v[j].y - v[i].y), level);
                    let k = if t[i] < t[j] { (t[i], t[j]) } else { (t[j], t[i]) };
                    pts.insert(k, p);
                    cross.push(k);
                }
            }
            if cross.len() == 2 {
                links.entry(cross[0]).or_default().push(cross[1]);
                links.entry(cross[1]).or_default().push(cross[0]);
            }
        }
        // chain the pieces: open lines first (ends have one link), then loops
        let mut visited: std::collections::HashSet<((u32, u32), (u32, u32))> = std::collections::HashSet::new();
        let mut starts: Vec<(u32, u32)> = links.iter().filter(|(_, l)| l.len() == 1).map(|(k, _)| *k).collect();
        starts.sort();
        let mut rest: Vec<(u32, u32)> = links.keys().copied().collect();
        rest.sort();
        starts.extend(rest);
        let ekey = |a: (u32, u32), b: (u32, u32)| if a < b { (a, b) } else { (b, a) };
        for s in starts {
            let mut line = vec![pts[&s]];
            let mut cur = s;
            loop {
                let next = links[&cur].iter().copied().find(|n| !visited.contains(&ekey(cur, *n)));
                match next {
                    Some(n) => {
                        visited.insert(ekey(cur, n));
                        line.push(pts[&n]);
                        cur = n;
                        if n == s {
                            break;
                        }
                    }
                    None => break,
                }
            }
            if line.len() >= 2 {
                out.push((level, line));
            }
        }
        level += interval;
    }
    out
}
