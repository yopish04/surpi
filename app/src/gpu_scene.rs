//! Feeding the graphics card: which layers go there (all DTM surfaces, and string layers
//! with very many points), building their geometry when they change, and the camera matrix.

use crate::app::*;
use crate::gpu::{push_vert, Frame, LayerGeom};
use crate::model::*;
use crate::view::ramp;
use eframe::egui::{self, Color32};
use std::hash::{Hash, Hasher};

/// String layers with more points than this are drawn on the graphics card (solid lines and
/// points in their style colours); smaller ones keep the full styled drawing.
pub const BIG_STRING_POINTS: usize = 100_000;

impl App {
    pub fn is_big_strings(&self, l: &Layer) -> bool {
        l.point_count_cached() > BIG_STRING_POINTS
    }

    fn gpu_key(&self, l: &Layer) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        l.gen.hash(&mut h);
        l.undo.len().hash(&mut h);
        l.redo.len().hash(&mut h);
        l.segments.len().hash(&mut h);
        l.name.hash(&mut h);
        l.path.hash(&mut h);
        l.dtm.as_ref().map(|d| (d.tris.len(), d.verts.len())).hash(&mut h);
        (l.visible, l.show_faces, l.show_edges, l.colour_by_z, l.dtm_object, self.black_bg).hash(&mut h);
        (self.styles_for(l) as *const _ as usize).hash(&mut h);
        self.gpu_origin.map(|o| (o[0].to_bits(), o[1].to_bits(), o[2].to_bits())).hash(&mut h);
        self.is_big_strings(l).hash(&mut h);
        h.finish()
    }

    fn contrast_gpu(&self, c: Color32) -> [u8; 4] {
        let lum = c.r() as u32 + c.g() as u32 + c.b() as u32;
        let c = if self.black_bg && lum < 60 {
            Color32::WHITE
        } else if !self.black_bg && lum > 700 {
            Color32::BLACK
        } else {
            c
        };
        [c.r(), c.g(), c.b(), 255]
    }

    fn build_geom(&self, l: &Layer, key: u64, o: [f64; 3]) -> LayerGeom {
        let rel = |p: &P3| [(p.x - o[0]) as f32, (p.y - o[1]) as f32, (p.z - o[2]) as f32];
        let mut g = LayerGeom { key, ..Default::default() };
        if !l.visible {
            return g;
        }
        if let Some(d) = &l.dtm {
            let face = self.styles_for(l).for_object(l.dtm_object).face;
            let e = l.extents_cached();
            let zr = (e.max.z - e.min.z).max(1e-9);
            g.tri_verts.reserve(d.verts.len() * 16);
            for v in &d.verts {
                let c = if l.colour_by_z { ramp((v.z - e.min.z) / zr) } else { face };
                push_vert(&mut g.tri_verts, rel(v), [c.r(), c.g(), c.b(), 255]);
            }
            g.tri_idx = Vec::with_capacity(d.tris.len() * 3);
            for t in &d.tris {
                g.tri_idx.extend_from_slice(t);
            }
            if l.show_edges || !l.show_faces {
                g.edge_idx = Vec::with_capacity(d.tris.len() * 6);
                for t in &d.tris {
                    g.edge_idx.extend_from_slice(&[t[0], t[1], t[1], t[2], t[2], t[0]]);
                }
            }
            g.faces = l.show_faces;
            g.edges = l.show_edges;
            g.edge_color = if self.black_bg { [0.63, 0.63, 0.63, 1.0] } else { [0.27, 0.27, 0.27, 1.0] };
        }
        if self.is_big_strings(l) {
            let set = self.styles_for(l);
            let n = l.point_count_cached();
            g.line_verts.reserve(n * 16);
            let mut base = 0u32;
            for s in &l.segments {
                let st = set.for_string(s.string);
                let c = self.contrast_gpu(st.color);
                for p in &s.pts {
                    push_vert(&mut g.line_verts, rel(&p.p), c);
                }
                let m = s.pts.len() as u32;
                if (st.line || st.polygon || st.arrow) && m >= 2 {
                    for k in 0..m - 1 {
                        g.line_idx.push(base + k);
                        g.line_idx.push(base + k + 1);
                    }
                }
                if st.markers || m == 1 || self.show_markers {
                    g.point_idx.extend(base..base + m);
                }
                base += m;
            }
        }
        g
    }

    /// Bring the graphics card's copy up to date (only changed layers are rebuilt).
    pub fn gpu_sync(&mut self) {
        let wanted: Vec<usize> = (0..self.layers.len()).filter(|&i| self.layers[i].dtm.is_some() || self.is_big_strings(&self.layers[i])).collect();
        if self.gpu_origin.is_none() {
            if let Some(&i) = wanted.first() {
                let e = self.layers[i].extents_cached();
                if e.valid {
                    self.gpu_origin = Some([(e.min.x + e.max.x) / 2.0, (e.min.y + e.max.y) / 2.0, (e.min.z + e.max.z) / 2.0]);
                }
            }
        }
        let o = self.gpu_origin.unwrap_or([0.0; 3]);
        let mut radius: f64 = 1.0;
        let mut builds = Vec::new();
        for (slot, &i) in wanted.iter().enumerate() {
            let l = &self.layers[i];
            let e = l.extents_cached();
            if e.valid && l.visible {
                for p in [e.min, e.max] {
                    let d = ((p.x - o[0]).powi(2) + (p.y - o[1]).powi(2) + (p.z - o[2]).powi(2)).sqrt();
                    radius = radius.max(d);
                }
            }
            let key = self.gpu_key(l);
            let current = self.gpu.lock().ok().and_then(|s| s.key_of(slot));
            if current != Some(key) {
                builds.push((slot, self.build_geom(l, key, o)));
            }
        }
        self.gpu_radius = radius;
        let mut err = None;
        if let Ok(mut s) = self.gpu.lock() {
            for (slot, g) in builds {
                s.set(slot, g);
            }
            s.keep_slots(wanted.len());
            err = s.error.take();
        }
        if let Some(e) = err {
            self.msg(format!("**ERROR: graphics card drawing is not available: {}", e));
        }
    }

    /// The camera as a column-major matrix from scene coordinates to clip space.
    pub fn gpu_frame(&self, rect: egui::Rect) -> Frame {
        let cam = &self.cam;
        let o = self.gpu_origin.unwrap_or([0.0; 3]);
        let (sa, ca) = cam.az.to_radians().sin_cos();
        let (se, ce) = cam.el.to_radians().sin_cos();
        let zs = cam.zscale;
        let (ox, oy, oz) = (o[0] - cam.center.x, o[1] - cam.center.y, o[2] - cam.center.z);
        let kx = cam.scale / (rect.width().max(1.0) as f64 / 2.0);
        let ky = cam.scale / (rect.height().max(1.0) as f64 / 2.0);
        let kz = 1.0 / (self.gpu_radius * zs.max(1.0) * 2.0 + 1.0 + (ox * ox + oy * oy + oz * oz).sqrt() * 2.0);
        let r0 = [kx * ca, -kx * sa, 0.0, kx * (ca * ox - sa * oy)];
        let r1 = [ky * se * sa, ky * se * ca, ky * ce * zs, ky * (se * (sa * ox + ca * oy) + ce * zs * oz)];
        let r2 = [kz * ce * sa, kz * ce * ca, -kz * se * zs, kz * (ce * (sa * ox + ca * oy) - se * zs * oz)];
        let r3 = [0.0, 0.0, 0.0, 1.0];
        let mut m = [0f32; 16];
        for c in 0..4 {
            m[c * 4] = r0[c] as f32;
            m[c * 4 + 1] = r1[c] as f32;
            m[c * 4 + 2] = r2[c] as f32;
            m[c * 4 + 3] = r3[c] as f32;
        }
        let l = [-0.35f32, 0.45, 0.82];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        Frame { mvp: m, zscale: zs as f32, lighting: self.lighting, alpha: 1.0 - self.transp / 100.0, light: [l[0] / n, l[1] / n, l[2] / n] }
    }
}
