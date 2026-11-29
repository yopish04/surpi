//! The Navigator: a folder tree like the original's, starting from every drive on the
//! computer (and any SSI_ folder aliases set in the environment), opened down to the
//! working folder. Folders load when opened; the file filter applies to files.

use crate::app::*;
use crate::files;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct NavTree {
    /// (label, path, is a drive or alias)
    pub roots: Vec<(String, PathBuf)>,
    pub children: HashMap<PathBuf, Vec<NavEntry>>,
    pub open: HashSet<PathBuf>,
    pub scrolled: bool,
}

struct Row {
    path: PathBuf,
    name: String,
    depth: usize,
    is_dir: bool,
    is_root: bool,
}

fn read_children(p: &Path, filter: usize) -> Vec<NavEntry> {
    let mut dirs = Vec::new();
    let mut fls = Vec::new();
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                dirs.push(NavEntry { path, name, is_dir: true });
            } else {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                let ok = match filter {
                    1 => ext == "str",
                    2 => ext == "dtm",
                    _ => true,
                };
                if ok {
                    fls.push(NavEntry { path, name, is_dir: false });
                }
            }
        }
    }
    dirs.sort_by_key(|e| e.name.to_lowercase());
    fls.sort_by_key(|e| e.name.to_lowercase());
    dirs.extend(fls);
    dirs
}

impl App {
    /// Find the drives and aliases, and open the tree down to the working folder.
    pub fn nav_init(&mut self) {
        let mut roots = Vec::new();
        #[cfg(target_os = "windows")]
        for c in b'C'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", c as char));
            if p.exists() {
                roots.push((format!("{}:\\", c as char), p));
            }
        }
        #[cfg(not(target_os = "windows"))]
        roots.push(("/".to_string(), PathBuf::from("/")));
        let mut aliases: Vec<(String, PathBuf)> = std::env::vars()
            .filter(|(k, v)| k.to_ascii_uppercase().starts_with("SSI_") && Path::new(v).is_dir())
            .map(|(k, v)| (format!("{}:\\", k.to_ascii_uppercase()), PathBuf::from(v)))
            .collect();
        aliases.sort();
        roots.extend(aliases);
        self.tree.roots = roots;
        self.nav_open_to(&self.folder.clone());
    }

    /// Open every folder above (and including) `p` so it shows in the tree.
    pub fn nav_open_to(&mut self, p: &Path) {
        for a in p.ancestors() {
            self.tree.open.insert(a.to_path_buf());
        }
        self.tree.scrolled = false;
    }

    /// Forget cached folder contents (after saving, or when the filter changes).
    pub fn refresh_nav(&mut self) {
        self.tree.children.clear();
    }

    fn nav_rows(&mut self) -> Vec<Row> {
        let mut rows = Vec::new();
        let roots = self.tree.roots.clone();
        for (label, path) in roots {
            self.nav_walk(&path, label, 0, true, &mut rows);
        }
        rows
    }

    fn nav_walk(&mut self, path: &Path, name: String, depth: usize, is_root: bool, rows: &mut Vec<Row>) {
        if rows.len() > 20000 {
            return;
        }
        rows.push(Row { path: path.to_path_buf(), name, depth, is_dir: true, is_root });
        if !self.tree.open.contains(path) {
            return;
        }
        if !self.tree.children.contains_key(path) {
            let kids = read_children(path, self.nav_filter);
            self.tree.children.insert(path.to_path_buf(), kids);
        }
        let kids: Vec<(PathBuf, String, bool)> = self.tree.children[path].iter().map(|e| (e.path.clone(), e.name.clone(), e.is_dir)).collect();
        for (p, n, d) in kids {
            if d {
                self.nav_walk(&p, n, depth + 1, false, rows);
            } else {
                rows.push(Row { path: p, name: n, depth: depth + 1, is_dir: false, is_root: false });
            }
        }
    }

    pub fn navigator(&mut self, ui: &mut egui::Ui, h: f32) {
        let w = ui.available_width();
        ui.allocate_ui(Vec2::new(w, h), |ui| {
            ui.set_min_height(h);
            ui.set_max_height(h);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new((w - 62.0).max(40.0), 18.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(222, 226, 232));
                ui.painter().text(r.left_center() + Vec2::new(4.0, 0.0), egui::Align2::LEFT_CENTER, "Navigator", egui::FontId::proportional(12.5), Color32::from_rgb(30, 30, 30));
                if ui.small_button("Refresh").on_hover_text("Read the folders again").clicked() {
                    self.refresh_nav();
                }
            });
            let old = self.nav_filter;
            egui::ComboBox::from_id_salt("navfilter")
                .width(w - 6.0)
                .selected_text(NAV_FILTERS[self.nav_filter])
                .show_ui(ui, |ui| {
                    for (i, f) in NAV_FILTERS.iter().enumerate() {
                        ui.selectable_value(&mut self.nav_filter, i, *f);
                    }
                });
            if old != self.nav_filter {
                self.refresh_nav();
            }
            let rows = self.nav_rows();
            let mut toggle: Option<PathBuf> = None;
            let mut select: Option<PathBuf> = None;
            let mut open_file: Option<PathBuf> = None;
            let mut work: Option<PathBuf> = None;
            let folder = self.folder.clone();
            let scroll_needed = !self.tree.scrolled;
            let mut did_scroll = false;
            egui::ScrollArea::both().id_salt("navtree").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in &rows {
                    let text_w = 30.0 + row.depth as f32 * 16.0 + row.name.len() as f32 * 7.0 + 10.0;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(text_w.max(ui.available_width()), 16.0), Sense::click());
                    let p = ui.painter();
                    let x0 = r.left() + 2.0 + row.depth as f32 * 16.0;
                    let cy = r.center().y;
                    // expand box
                    let boxr = Rect::from_center_size(Pos2::new(x0 + 5.0, cy), Vec2::splat(9.0));
                    let opened = self.tree.open.contains(&row.path);
                    let empty = row.is_dir && opened && self.tree.children.get(&row.path).map(|k| k.is_empty()).unwrap_or(false);
                    if row.is_dir && !empty {
                        p.rect_filled(boxr, 0.0, Color32::WHITE);
                        p.rect_stroke(boxr, 0.0, Stroke::new(1.0_f32, Color32::from_gray(150)), egui::StrokeKind::Inside);
                        p.line_segment([Pos2::new(boxr.left() + 2.0, cy), Pos2::new(boxr.right() - 2.0, cy)], Stroke::new(1.0_f32, Color32::from_gray(40)));
                        if !opened {
                            p.line_segment([Pos2::new(boxr.center().x, boxr.top() + 2.0), Pos2::new(boxr.center().x, boxr.bottom() - 2.0)], Stroke::new(1.0_f32, Color32::from_gray(40)));
                        }
                    }
                    // icon
                    let ir = Rect::from_min_size(Pos2::new(x0 + 13.0, cy - 7.0), Vec2::new(16.0, 14.0));
                    draw_nav_icon(p, ir, row);
                    // label
                    let selected = self.nav_sel.as_ref() == Some(&row.path);
                    let galley = p.layout_no_wrap(row.name.clone(), egui::FontId::proportional(12.0), Color32::BLACK);
                    let lr = Rect::from_min_size(Pos2::new(x0 + 32.0, cy - 7.5), Vec2::new(galley.size().x + 4.0, 15.0));
                    let is_work = row.path == folder;
                    let (fg, bg) = if selected {
                        (Color32::WHITE, Some(Color32::from_rgb(0, 120, 215)))
                    } else if resp.hovered() {
                        (Color32::BLACK, Some(Color32::from_rgb(229, 241, 251)))
                    } else {
                        (Color32::BLACK, None)
                    };
                    if let Some(bg) = bg {
                        p.rect_filled(lr, 0.0, bg);
                    }
                    let galley = p.layout_no_wrap(row.name.clone(), egui::FontId::proportional(12.0), fg);
                    p.galley(Pos2::new(lr.left() + 2.0, lr.top()), galley, fg);
                    if is_work {
                        p.rect_stroke(lr, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 215)), egui::StrokeKind::Inside);
                    }
                    if is_work && scroll_needed && !did_scroll {
                        resp.scroll_to_me(Some(egui::Align::Center));
                        did_scroll = true;
                    }
                    let resp = resp.on_hover_text(row.path.display().to_string());
                    if resp.double_clicked() {
                        if row.is_dir {
                            work = Some(row.path.clone());
                        } else {
                            open_file = Some(row.path.clone());
                        }
                    } else if resp.clicked() {
                        let on_box = resp.interact_pointer_pos().map(|q| q.x < x0 + 12.0).unwrap_or(false);
                        if row.is_dir && on_box {
                            toggle = Some(row.path.clone());
                        } else {
                            select = Some(row.path.clone());
                        }
                    }
                }
            });
            if did_scroll {
                self.tree.scrolled = true;
            }
            if let Some(p) = toggle {
                if !self.tree.open.remove(&p) {
                    self.tree.open.insert(p.clone());
                    self.tree.children.remove(&p);
                }
            }
            if let Some(p) = work {
                // double-clicking a folder opens it and makes it the working directory
                self.tree.open.insert(p.clone());
                self.tree.children.remove(&p);
                self.folder = p.clone();
                self.nav_sel = Some(p.clone());
                self.msg(format!("Working directory is now {}", p.display()));
            }
            if let Some(p) = select {
                self.sel = None;
                self.nav_sel = Some(p.clone());
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                self.preview = if (ext == "str" || ext == "dtm") && p.is_file() {
                    files::load_layer(&p).ok().map(|l| (p, l))
                } else {
                    None
                };
            }
            if let Some(p) = open_file {
                self.open_file(&p);
            }
        });
    }
}

fn draw_nav_icon(p: &egui::Painter, r: Rect, row: &Row) {
    let q = |x: f32, y: f32| Pos2::new(r.left() + x, r.top() + y);
    if row.is_root {
        // a drive
        let b = Rect::from_min_max(q(0.0, 4.0), q(16.0, 11.0));
        p.rect_filled(b, 2.0, Color32::from_gray(225));
        p.rect_stroke(b, 2.0, Stroke::new(1.0_f32, Color32::from_gray(90)), egui::StrokeKind::Inside);
        p.line_segment([q(2.0, 9.0), q(9.0, 9.0)], Stroke::new(1.0_f32, Color32::from_gray(110)));
        p.circle_filled(q(13.0, 8.5), 1.0, Color32::from_rgb(40, 180, 60));
    } else if row.is_dir {
        let pts = vec![q(0.0, 3.0), q(6.0, 3.0), q(7.5, 5.0), q(15.0, 5.0), q(15.0, 13.0), q(0.0, 13.0)];
        p.add(Shape::convex_polygon(pts, Color32::from_rgb(244, 205, 90), Stroke::new(1.0_f32, Color32::from_rgb(180, 140, 40))));
    } else {
        let ext = row.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "str" => {
                p.add(Shape::line(vec![q(1.0, 12.0), q(4.0, 3.0), q(9.0, 9.0), q(15.0, 2.0)], Stroke::new(1.4_f32, Color32::from_rgb(120, 70, 20))));
                p.line_segment([q(1.0, 13.0), q(15.0, 13.0)], Stroke::new(1.0_f32, Color32::from_rgb(120, 70, 20)));
            }
            "dtm" => {
                p.circle_filled(q(8.0, 7.5), 6.5, Color32::from_rgb(214, 148, 52));
                p.add(Shape::closed_line(vec![q(3.0, 11.0), q(8.0, 2.5), q(13.0, 11.0)], Stroke::new(1.0_f32, Color32::from_rgb(110, 60, 10))));
                p.line_segment([q(8.0, 2.5), q(8.0, 11.0)], Stroke::new(1.0_f32, Color32::from_rgb(110, 60, 10)));
            }
            "ssi" => {
                let b = Rect::from_min_max(q(2.0, 1.0), q(14.0, 13.0));
                p.rect_filled(b, 0.0, Color32::from_rgb(255, 236, 160));
                p.rect_stroke(b, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(170, 130, 40)), egui::StrokeKind::Inside);
            }
            "mdl" => {
                let b = Rect::from_min_max(q(2.0, 2.0), q(14.0, 13.0));
                p.rect_filled(b, 1.0, Color32::from_rgb(70, 160, 80));
                p.rect_stroke(b, 1.0, Stroke::new(1.0_f32, Color32::from_rgb(20, 90, 30)), egui::StrokeKind::Inside);
            }
            _ => {
                let pts = vec![q(3.0, 1.0), q(10.0, 1.0), q(13.0, 4.0), q(13.0, 13.0), q(3.0, 13.0)];
                p.add(Shape::convex_polygon(pts, Color32::WHITE, Stroke::new(1.0_f32, Color32::from_gray(110))));
            }
        }
    }
}
