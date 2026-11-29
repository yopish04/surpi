//! Strata Studio: a personal mine-planning workspace for string and DTM files.
//! `--screenshot <file.png>` draws about 120 frames, saves the window and exits.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod binfmt;
mod dialogs;
mod edit;
mod edit_breakjoin;
mod edit_forms;
mod edit_toolbar;
mod files;
mod gpu;
mod gpu_scene;
mod graphics;
mod model;
mod nav;
mod digitiser;
mod styles;
mod style_draw;
mod surface;
mod toolbar;
mod tools;
#[cfg(test)]
mod tests;
mod ui;
mod view;
mod volume;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let mut shot: Option<PathBuf> = None;
    let mut open = Vec::new();
    let mut demo3d = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            shot = args.next().map(PathBuf::from);
        } else if a == "--demo-3d" {
            // start with the sample pit triangulated and shown in 3D
            demo3d = true;
        } else {
            open.push(PathBuf::from(a));
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([800.0, 520.0])
        .with_title("Strata Studio");
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    // a depth buffer for drawing surfaces in 3D on the graphics card
    let mut options = eframe::NativeOptions { viewport, depth_buffer: 24, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use eframe::winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    options.persist_window = false;

    eframe::run_native(
        "Strata Studio",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shot, open, demo3d)))),
    )
}
