//! Graphics-card drawing for DTM surfaces and very large string layers, so millions of
//! triangles and points stay smooth: geometry is uploaded once (when a layer changes) and
//! each frame only sends the camera. Uses OpenGL through eframe's glow backend.

use eframe::egui;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use std::sync::{Arc, Mutex};

/// Geometry for one layer, in coordinates relative to the scene origin.
#[derive(Default)]
pub struct LayerGeom {
    pub key: u64,
    /// interleaved vertices: x, y, z (f32) + r, g, b, a (u8)
    pub tri_verts: Vec<u8>,
    pub tri_idx: Vec<u32>,
    pub edge_idx: Vec<u32>,
    pub line_verts: Vec<u8>,
    pub line_idx: Vec<u32>,
    pub point_idx: Vec<u32>,
    pub faces: bool,
    pub edges: bool,
    pub edge_color: [f32; 4],
}

pub fn push_vert(buf: &mut Vec<u8>, p: [f32; 3], c: [u8; 4]) {
    buf.extend_from_slice(&p[0].to_le_bytes());
    buf.extend_from_slice(&p[1].to_le_bytes());
    buf.extend_from_slice(&p[2].to_le_bytes());
    buf.extend_from_slice(&c);
}

struct GlBuf {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    count: i32,
}

struct GlLayer {
    key: u64,
    tris: Option<GlBuf>,
    edges: Option<GlBuf>,
    lines: Option<GlBuf>,
    points: Option<GlBuf>,
    faces: bool,
    edges_on: bool,
    edge_color: [f32; 4],
}

/// Per-frame drawing settings.
#[derive(Clone, Copy)]
pub struct Frame {
    /// column-major 4x4 from scene coordinates to clip space
    pub mvp: [f32; 16],
    pub zscale: f32,
    pub lighting: bool,
    pub alpha: f32,
    pub light: [f32; 3],
}

#[derive(Default)]
pub struct GpuScene {
    program: Option<glow::Program>,
    failed: bool,
    layers: Vec<GlLayer>,
    /// new geometry waiting to be uploaded: (slot, geometry)
    pending: Vec<(usize, LayerGeom)>,
    keep: usize,
    pub error: Option<String>,
}

pub type Shared = Arc<Mutex<GpuScene>>;

impl GpuScene {
    /// The key of what is uploaded (or waiting) for a slot.
    pub fn key_of(&self, slot: usize) -> Option<u64> {
        if let Some((_, g)) = self.pending.iter().rev().find(|(s, _)| *s == slot) {
            return Some(g.key);
        }
        self.layers.get(slot).map(|l| l.key)
    }

    pub fn set(&mut self, slot: usize, g: LayerGeom) {
        self.pending.retain(|(s, _)| *s != slot);
        self.pending.push((slot, g));
    }

    /// How many slots are in use this frame (others are freed).
    pub fn keep_slots(&mut self, n: usize) {
        self.keep = n;
    }

    unsafe fn program(&mut self, gl: &glow::Context) -> Option<glow::Program> {
        if self.program.is_some() || self.failed {
            return self.program;
        }
        let v = gl.version();
        let header = if v.is_embedded { "#version 300 es\nprecision highp float;\n" } else { "#version 330 core\n" };
        let vs = r#"
            in vec3 a_pos;
            in vec4 a_col;
            uniform mat4 u_mvp;
            uniform float u_zs;
            uniform float u_psize;
            out vec4 v_col;
            out vec3 v_w;
            void main() {
                gl_Position = u_mvp * vec4(a_pos, 1.0);
                v_col = a_col;
                v_w = vec3(a_pos.xy, a_pos.z * u_zs);
                gl_PointSize = u_psize;
            }"#;
        let fs = r#"
            in vec4 v_col;
            in vec3 v_w;
            uniform int u_mode;
            uniform vec4 u_color;
            uniform vec3 u_light;
            uniform float u_alpha;
            out vec4 o_col;
            void main() {
                vec4 c = (u_mode == 2) ? u_color : v_col;
                if (u_mode == 0) {
                    vec3 n = normalize(cross(dFdx(v_w), dFdy(v_w)));
                    float s = 0.38 + 0.62 * abs(dot(n, u_light));
                    c.rgb *= s;
                }
                o_col = vec4(c.rgb, c.a * u_alpha);
            }"#;
        let program = match gl.create_program() {
            Ok(p) => p,
            Err(e) => {
                self.failed = true;
                self.error = Some(e);
                return None;
            }
        };
        let mut shaders = Vec::new();
        for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let sh = gl.create_shader(ty).ok()?;
            gl.shader_source(sh, &format!("{}{}", header, src));
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) {
                self.failed = true;
                self.error = Some(gl.get_shader_info_log(sh));
                return None;
            }
            gl.attach_shader(program, sh);
            shaders.push(sh);
        }
        gl.bind_attrib_location(program, 0, "a_pos");
        gl.bind_attrib_location(program, 1, "a_col");
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            self.failed = true;
            self.error = Some(gl.get_program_info_log(program));
            return None;
        }
        for sh in shaders {
            gl.detach_shader(program, sh);
            gl.delete_shader(sh);
        }
        self.program = Some(program);
        self.program
    }

    unsafe fn make(gl: &glow::Context, verts: &[u8], idx: &[u32]) -> Option<GlBuf> {
        if verts.is_empty() || idx.is_empty() {
            return None;
        }
        let vao = gl.create_vertex_array().ok()?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer().ok()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, verts, glow::STATIC_DRAW);
        let ebo = gl.create_buffer().ok()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        let bytes: Vec<u8> = idx.iter().flat_map(|i| i.to_le_bytes()).collect();
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, 16, 12);
        gl.enable_vertex_attrib_array(1);
        gl.bind_vertex_array(None);
        Some(GlBuf { vao, vbo, ebo, count: idx.len() as i32 })
    }

    unsafe fn free(gl: &glow::Context, b: Option<GlBuf>) {
        if let Some(b) = b {
            gl.delete_vertex_array(b.vao);
            gl.delete_buffer(b.vbo);
            gl.delete_buffer(b.ebo);
        }
    }

    unsafe fn free_layer(gl: &glow::Context, l: GlLayer) {
        Self::free(gl, l.tris);
        Self::free(gl, l.edges);
        Self::free(gl, l.lines);
        Self::free(gl, l.points);
    }

    unsafe fn upload(&mut self, gl: &glow::Context) {
        let pending = std::mem::take(&mut self.pending);
        for (slot, g) in pending {
            while self.layers.len() <= slot {
                self.layers.push(GlLayer { key: u64::MAX, tris: None, edges: None, lines: None, points: None, faces: false, edges_on: false, edge_color: [0.0; 4] });
            }
            let old = std::mem::replace(
                &mut self.layers[slot],
                GlLayer {
                    key: g.key,
                    tris: Self::make(gl, &g.tri_verts, &g.tri_idx),
                    edges: Self::make(gl, &g.tri_verts, &g.edge_idx),
                    lines: Self::make(gl, &g.line_verts, &g.line_idx),
                    points: Self::make(gl, &g.line_verts, &g.point_idx),
                    faces: g.faces,
                    edges_on: g.edges,
                    edge_color: g.edge_color,
                },
            );
            Self::free_layer(gl, old);
        }
        while self.layers.len() > self.keep {
            if let Some(l) = self.layers.pop() {
                Self::free_layer(gl, l);
            }
        }
    }

    pub unsafe fn paint(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, f: &Frame) {
        self.upload(gl);
        let Some(program) = self.program(gl) else { return };
        let vp = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(true);
        gl.clear_depth_f32(1.0);
        gl.clear(glow::DEPTH_BUFFER_BIT);
        gl.disable(glow::CULL_FACE);
        if !gl.version().is_embedded {
            gl.enable(glow::PROGRAM_POINT_SIZE);
        }
        gl.use_program(Some(program));
        let loc = |n: &str| gl.get_uniform_location(program, n);
        gl.uniform_matrix_4_f32_slice(loc("u_mvp").as_ref(), false, &f.mvp);
        gl.uniform_1_f32(loc("u_zs").as_ref(), f.zscale);
        gl.uniform_3_f32(loc("u_light").as_ref(), f.light[0], f.light[1], f.light[2]);
        gl.uniform_1_f32(loc("u_psize").as_ref(), 3.0);
        let mode = loc("u_mode");
        let color = loc("u_color");
        let alpha = loc("u_alpha");
        gl.enable(glow::BLEND);
        gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        // opaque things first: lines and points, then faces (see-through faces last)
        gl.uniform_1_f32(alpha.as_ref(), 1.0);
        for l in &self.layers {
            if let Some(b) = &l.lines {
                gl.uniform_1_i32(mode.as_ref(), 1);
                gl.bind_vertex_array(Some(b.vao));
                gl.draw_elements(glow::LINES, b.count, glow::UNSIGNED_INT, 0);
            }
            if let Some(b) = &l.points {
                gl.uniform_1_i32(mode.as_ref(), 1);
                gl.bind_vertex_array(Some(b.vao));
                gl.draw_elements(glow::POINTS, b.count, glow::UNSIGNED_INT, 0);
            }
            if l.edges_on || !l.faces {
                if let Some(b) = &l.edges {
                    gl.uniform_1_i32(mode.as_ref(), 2);
                    gl.uniform_4_f32(color.as_ref(), l.edge_color[0], l.edge_color[1], l.edge_color[2], l.edge_color[3]);
                    gl.bind_vertex_array(Some(b.vao));
                    gl.draw_elements(glow::LINES, b.count, glow::UNSIGNED_INT, 0);
                }
            }
        }
        let a = f.alpha.clamp(0.05, 1.0);
        if a < 0.999 {
            gl.depth_mask(false);
        }
        gl.uniform_1_f32(alpha.as_ref(), a);
        // pull faces back slightly so lines on the surface stay visible
        gl.enable(glow::POLYGON_OFFSET_FILL);
        gl.polygon_offset(1.0, 1.0);
        for l in &self.layers {
            if !l.faces {
                continue;
            }
            if let Some(b) = &l.tris {
                gl.uniform_1_i32(mode.as_ref(), if f.lighting { 0 } else { 1 });
                gl.bind_vertex_array(Some(b.vao));
                gl.draw_elements(glow::TRIANGLES, b.count, glow::UNSIGNED_INT, 0);
            }
        }
        gl.disable(glow::POLYGON_OFFSET_FILL);
        gl.depth_mask(true);
        gl.bind_vertex_array(None);
        gl.use_program(None);
        gl.disable(glow::DEPTH_TEST);
        // egui draws with premultiplied alpha
        gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
    }
}

/// Add the drawing of the scene to the painter.
pub fn paint_callback(scene: Shared, rect: egui::Rect, frame: Frame) -> egui::PaintCallback {
    egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            if let Ok(mut s) = scene.lock() {
                unsafe { s.paint(painter.gl(), &info, &frame) };
            }
        })),
    }
}
