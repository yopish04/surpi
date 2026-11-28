//! Minimal replacement for the `webbrowser` crate used by egui-winit: only `open`.

use std::io;
use std::process::Command;

pub fn open(url: &str) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    let status = Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(url).spawn();
    status.map(|_| ())
}
