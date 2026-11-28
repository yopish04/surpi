#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod geo;
mod gnss;
mod icons;
mod model;
mod screens_device;
mod screens_project;
mod screens_survey;
mod screens_more;
mod screens_tools;
mod screens_server;
mod server;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let shot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("eSurvey Desk · Konsol Drafter")
        .with_inner_size([1100.0, 760.0])
        .with_min_inner_size([760.0, 560.0]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        use eframe::egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "eSurvey Desk",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shot.clone())))),
    )
}
