#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod blue_light;
mod config;
mod tray;
mod ui;
mod win32;

use app::DesktopManagerApp;

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|a| a == "--minimized");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Desktop Manager")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([980.0, 660.0])
            .with_decorations(false)
            .with_visible(!start_minimized)
            .with_icon(tray::load_eframe_icon()),
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        vsync: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "DesktopManager",
        native_options,
        Box::new(move |cc| Ok(Box::new(DesktopManagerApp::new(cc, start_minimized)))),
    )
}
