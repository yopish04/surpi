//! Exact DTM cut and fill inside a boundary string, segment by segment, like the original's
//! "DTM cut and fill volumes" report: first DTM (before) and second DTM (after); cut where the
//! second is below the first, fill where it is above, and the common area where they are the
//! same. Each boundary segment is split into triangles, the two surfaces' triangles are
//! overlaid inside it, and on each overlap piece the difference between the two planes is
//! integrated exactly (pieces are split where the difference is zero). Runs on all cores.

use crate::model::*;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// Heights closer than this (m) count as the same surface ("common area"). Estimated.
pub const COMMON_TOL: f64 = 5e-4;

#[derive(Clone, Copy, Debug, Default)]
pub struct SegVolume {
    pub cut_vol: f64,
    pub cut_area: f64,
    pub fill_vol: f64,
    pub fill_area: f64,
    pub common_area: f64,
}

impl SegVolume {
    pub fn nett(&self) -> f64 {
        self.fill_vol - self.cut_vol
    }
    fn add(&mut self, o: &SegVolume) {
        self.cut_vol += o.cut_vol;
        self.cut_area += o.cut_area;
        self.fill_vol += o.fill_vol;
        self.fill_area += o.fill_area;
        self.common_area += o.common_area;
    }
}

type V2 = (f64, f64);

/// A surface prepared for overlay: triangles (counter-clockwise) in local coordinates,
/// their planes z = a x + b y + c, and a grid index.
struct Surf {
    tri: Vec<[V2; 3]>,
    plane: Vec<[f64; 3]>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Surf {
    fn new(d: &Dtm, o: (f64, f64)) -> Surf {
        let mut tri = Vec::with_capacity(d.tris.len());
        let mut plane = Vec::with_capacity(d.tris.len());
        for t in &d.tris {
            let p = |i: u32| {
                let v = d.verts[i as usize];
                (v.x - o.0, v.y - o.1, v.z)
            };
            let (mut a, mut b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let cr = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            if cr.abs() < 1e-12 {
                continue; // vertical or degenerate: no plan area
            }
            if cr < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            // plane through the three points
            let (ux, uy, uz) = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
            let (vx, vy, vz) = (c.0 - a.0, c.1 - a.1, c.2 - a.2);
            let nx = uy * vz - uz * vy;
            let ny = uz * vx - ux * vz;
            let nz = ux * vy - uy * vx;
            let pa = -nx / nz;
            let pb = -ny / nz;
            let pc = a.2 - pa * a.0 - pb * a.1;
            tri.push([(a.0, a.1), (b.0, b.1), (c.0, c.1)]);
            plane.push([pa, pb, pc]);
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for t in &tri {
            for p in t {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
        }
        if tri.is_empty() {
            return Surf { tri, plane, x0: 0.0, y0: 0.0, cell: 1.0, nx: 1, ny: 1, start: vec![0, 0], items: vec![] };
        }
        let area = ((x1 - x0) * (y1 - y0)).max(1e-6);
        let cell = (area / tri.len() as f64 * 2.0).sqrt().max(1e-3);
        let nx = (((x1 - x0) / cell).ceil() as usize + 1).min(8192);
        let ny = (((y1 - y0) / cell).ceil() as usize + 1).min(8192);
        let cell = ((x1 - x0) / (nx - 1).max(1) as f64).max((y1 - y0) / (ny - 1).max(1) as f64).max(1e-3);
        let span = |t: &[V2; 3]| {
            let (mut a0, mut b0, mut a1, mut b1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in t {
                a0 = a0.min(p.0);
                b0 = b0.min(p.1);
                a1 = a1.max(p.0);
                b1 = b1.max(p.1);
            }
            let cx0 = (((a0 - x0) / cell).floor().max(0.0) as usize).min(nx - 1);
            let cx1 = (((a1 - x0) / cell).floor().max(0.0) as usize).min(nx - 1);
            let cy0 = (((b0 - y0) / cell).floor().max(0.0) as usize).min(ny - 1);
            let cy1 = (((b1 - y0) / cell).floor().max(0.0) as usize).min(ny - 1);
            (cx0, cx1, cy0, cy1)
        };
        // count, then fill (compact cell lists)
        let mut count = vec![0u32; nx * ny + 1];
        for t in &tri {
            let (cx0, cx1, cy0, cy1) = span(t);
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    count[cy * nx + cx + 1] += 1;
                }
            }
        }
        for i in 1..count.len() {
            count[i] += count[i - 1];
        }
        let mut fillp = count.clone();
        let mut items = vec![0u32; *count.last().unwrap() as usize];
        for (k, t) in tri.iter().enumerate() {
            let (cx0, cx1, cy0, cy1) = span(t);
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    let c = cy * nx + cx;
                    items[fillp[c] as usize] = k as u32;
                    fillp[c] += 1;
                }
            }
        }
        Surf { tri, plane, x0, y0, cell, nx, ny, start: count, items }
    }

    /// Triangles whose cells overlap a box; each listed once (using `stamp`).
    fn query(&self, b: (f64, f64, f64, f64), stamp: &mut Vec<u32>, tick: u32, out: &mut Vec<u32>) {
        out.clear();
        if self.tri.is_empty() {
            return;
        }
        let cx0 = (((b.0 - self.x0) / self.cell).floor().max(0.0) as usize).min(self.nx - 1);
        let cx1 = (((b.2 - self.x0) / self.cell).floor().max(0.0) as usize).min(self.nx - 1);
        let cy0 = (((b.1 - self.y0) / self.cell).floor().max(0.0) as usize).min(self.ny - 1);
        let cy1 = (((b.3 - self.y0) / self.cell).floor().max(0.0) as usize).min(self.ny - 1);
        if b.2 < self.x0 || b.3 < self.y0 {
            return;
        }
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let c = cy * self.nx + cx;
                for &k in &self.items[self.start[c] as usize..self.start[c + 1] as usize] {
                    if stamp[k as usize] != tick {
                        stamp[k as usize] = tick;
                        out.push(k);
                    }
                }
            }
        }
    }

    #[inline]
    fn z(&self, k: u32, p: V2) -> f64 {
        let q = self.plane[k as usize];
        q[0] * p.0 + q[1] * p.1 + q[2]
    }
}

fn bbox(poly: &[V2]) -> (f64, f64, f64, f64) {
    let (mut a0, mut b0, mut a1, mut b1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in poly {
        a0 = a0.min(p.0);
        b0 = b0.min(p.1);
        a1 = a1.max(p.0);
        b1 = b1.max(p.1);
    }
    (a0, b0, a1, b1)
}

/// Keep the part of a convex polygon inside a counter-clockwise triangle.
fn clip_tri(poly: &[V2], t: &[V2; 3], out: &mut Vec<V2>, tmp: &mut Vec<V2>) {
    out.clear();
    out.extend_from_slice(poly);
    for i in 0..3 {
        let a = t[i];
        let b = t[(i + 1) % 3];
        let side = |p: V2| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        tmp.clear();
        let n = out.len();
        if n == 0 {
            return;
        }
        for j in 0..n {
            let p = out[j];
            let q = out[(j + 1) % n];
            let sp = side(p);
            let sq = side(q);
            if sp >= 0.0 {
                tmp.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                tmp.push((p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1)));
            }
        }
        std::mem::swap(out, tmp);
    }
}

fn area(poly: &[V2]) -> f64 {
    let n = poly.len();
    let mut s = 0.0;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        s += a.0 * b.1 - b.0 * a.1;
    }
    (s / 2.0).abs()
}

/// Integrate the difference d (linear on the piece) over a convex piece.
fn integrate(q: &[V2], d: &[f64], acc: &mut SegVolume) {
    if q.len() < 3 {
        return;
    }
    if d.iter().all(|v| v.abs() <= COMMON_TOL) {
        acc.common_area += area(q);
        return;
    }
    // split where d = 0 and add up each side
    for positive in [true, false] {
        let mut part: Vec<(V2, f64)> = Vec::with_capacity(q.len() + 2);
        let n = q.len();
        for j in 0..n {
            let (p, dp) = (q[j], d[j]);
            let (r, dr) = (q[(j + 1) % n], d[(j + 1) % n]);
            let ip = if positive { dp >= 0.0 } else { dp <= 0.0 };
            let ir = if positive { dr >= 0.0 } else { dr <= 0.0 };
            if ip {
                part.push((p, dp));
            }
            if ip != ir {
                let t = dp / (dp - dr);
                part.push(((p.0 + t * (r.0 - p.0), p.1 + t * (r.1 - p.1)), 0.0));
            }
        }
        if part.len() < 3 {
            continue;
        }
        let (mut a_sum, mut v_sum) = (0.0, 0.0);
        let (p0, d0) = part[0];
        for k in 1..part.len() - 1 {
            let (p1, d1) = part[k];
            let (p2, d2) = part[k + 1];
            let a = (((p1.0 - p0.0) * (p2.1 - p0.1) - (p2.0 - p0.0) * (p1.1 - p0.1)) / 2.0).abs();
            a_sum += a;
            v_sum += a * (d0 + d1 + d2) / 3.0;
        }
        if a_sum <= 0.0 {
            continue;
        }
        if positive {
            acc.fill_vol += v_sum;
            acc.fill_area += a_sum;
        } else {
            acc.cut_vol += -v_sum;
            acc.cut_area += a_sum;
        }
    }
}

/// Triangles covering a boundary segment's inside (constrained Delaunay, then kept by
/// a point-in-polygon test of each triangle's centre).
fn polygon_triangles(seg: &Segment, o: (f64, f64)) -> Vec<[V2; 3]> {
    let mut ring: Vec<V2> = Vec::new();
    for p in &seg.pts {
        let q = (p.p.x - o.0, p.p.y - o.1);
        if ring.last().map(|l: &V2| (l.0 - q.0).abs() < 1e-9 && (l.1 - q.1).abs() < 1e-9).unwrap_or(false) {
            continue;
        }
        ring.push(q);
    }
    if ring.len() >= 2 {
        let (f, l) = (ring[0], ring[ring.len() - 1]);
        if (f.0 - l.0).abs() < 1e-9 && (f.1 - l.1).abs() < 1e-9 {
            ring.pop();
        }
    }
    if ring.len() < 3 {
        return Vec::new();
    }
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    let mut hs = Vec::with_capacity(ring.len());
    for p in &ring {
        if let Ok(h) = cdt.insert(Point2::new(p.0, p.1)) {
            hs.push(h);
        }
    }
    for i in 0..hs.len() {
        let (a, b) = (hs[i], hs[(i + 1) % hs.len()]);
        if a != b && cdt.can_add_constraint(a, b) {
            cdt.add_constraint(a, b);
        }
    }
    let inside = |x: f64, y: f64| {
        let n = ring.len();
        let mut c = false;
        let mut j = n - 1;
        for i in 0..n {
            let (pi, pj) = (ring[i], ring[j]);
            if (pi.1 > y) != (pj.1 > y) && x < (pj.0 - pi.0) * (y - pi.1) / (pj.1 - pi.1) + pi.0 {
                c = !c;
            }
            j = i;
        }
        c
    };
    let mut out = Vec::new();
    for f in cdt.inner_faces() {
        let v = f.vertices();
        let p: Vec<V2> = v.iter().map(|h| (h.position().x, h.position().y)).collect();
        let (cx, cy) = ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0);
        if !inside(cx, cy) {
            continue;
        }
        let mut t = [p[0], p[1], p[2]];
        let cr = (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1);
        if cr.abs() < 1e-12 {
            continue;
        }
        if cr < 0.0 {
            t.swap(1, 2);
        }
        out.push(t);
    }
    out
}

/// Cut and fill for each segment of the boundary (in file order).
pub fn cut_fill_boundary(first: &Dtm, second: &Dtm, boundary: &[&Segment]) -> Vec<SegVolume> {
    // a local origin keeps the arithmetic precise with large survey coordinates
    let mut o = (0.0, 0.0);
    let mut n = 0.0;
    for s in boundary {
        for p in &s.pts {
            o.0 += p.p.x;
            o.1 += p.p.y;
            n += 1.0;
        }
    }
    if n > 0.0 {
        o = (o.0 / n, o.1 / n);
    }
    let (s1, s2) = std::thread::scope(|sc| {
        let h = sc.spawn(|| Surf::new(first, o));
        let s2 = Surf::new(second, o);
        (h.join().unwrap(), s2)
    });
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let mut results = Vec::new();
    for seg in boundary {
        let tris = polygon_triangles(seg, o);
        let chunk = (tris.len() / threads).max(1);
        let parts: Vec<SegVolume> = std::thread::scope(|sc| {
            let hs: Vec<_> = tris
                .chunks(chunk)
                .map(|ch| {
                    let (s1, s2) = (&s1, &s2);
                    sc.spawn(move || {
                        let mut acc = SegVolume::default();
                        let mut st1 = vec![0u32; s1.tri.len()];
                        let mut st2 = vec![0u32; s2.tri.len()];
                        let (mut tick1, mut tick2) = (0u32, 0u32);
                        let (mut c1, mut c2) = (Vec::new(), Vec::new());
                        let (mut p, mut q, mut tmp) = (Vec::new(), Vec::new(), Vec::new());
                        let mut d = Vec::new();
                        for bt in ch {
                            tick1 += 1;
                            s1.query(bbox(bt), &mut st1, tick1, &mut c1);
                            for &k1 in &c1 {
                                clip_tri(bt, &s1.tri[k1 as usize], &mut p, &mut tmp);
                                if p.len() < 3 || area(&p) < 1e-12 {
                                    continue;
                                }
                                tick2 += 1;
                                s2.query(bbox(&p), &mut st2, tick2, &mut c2);
                                for &k2 in &c2 {
                                    clip_tri(&p, &s2.tri[k2 as usize], &mut q, &mut tmp);
                                    if q.len() < 3 {
                                        continue;
                                    }
                                    d.clear();
                                    for v in &q {
                                        d.push(s2.z(k2, *v) - s1.z(k1, *v));
                                    }
                                    integrate(&q, &d, &mut acc);
                                }
                            }
                        }
                        acc
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut total = SegVolume::default();
        for p in &parts {
            total.add(p);
        }
        results.push(total);
    }
    results
}
