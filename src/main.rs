//! Fola XML Designer - a Material 3 Expressive UI design program.
//!
//! Design UI in XML, animate it in XML, save and open `.fxd` documents,
//! and edit everything on a Figma-style canvas.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

mod animation;
mod app;
mod canvas;
mod color;
mod document;
mod element;
mod guides;
mod library;
mod m3data;
mod motion;
mod shapes;
mod theme;
mod typography;
mod ui;
mod xml;

fn main() -> eframe::Result<()> {
    // FXD_RENDERER=glow forces the classic GL renderer. Useful for
    // screenshots/CI on Xvfb (GLX without EGL) and as a fallback on
    // machines without a wgpu-capable driver.
    let renderer = match std::env::var("FXD_RENDERER").ok().as_deref() {
        Some("glow") | Some("gl") => eframe::Renderer::Glow,
        _ => eframe::Renderer::default(),
    };
    let options = eframe::NativeOptions {
        renderer,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1480.0, 940.0])
            .with_min_inner_size([1080.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Fola XML Designer",
        options,
        Box::new(|cc| Ok(Box::new(app::DesignerApp::new(cc)))),
    )
}
