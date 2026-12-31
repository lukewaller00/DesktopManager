#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod blue_light;
mod config;
mod tray;
mod ui;
mod updater;
mod win32;

use app::DesktopManagerApp;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--quit") {
        win32::signal_running_instance_to_quit();
        return Ok(());
    }

    let open_quick_menu = std::env::args().any(|a| a == "--quick-menu");
    let start_minimized = std::env::args().any(|a| a == "--minimized") || open_quick_menu;

    let _instance_guard = match win32::SingleInstanceGuard::acquire() {
        Some(guard) => guard,
        None => {
            if !start_minimized {
                win32::show_window_from_tray(win32::find_existing_main_window());
            }
            return Ok(());
        }
    };

    win32::startup::sync_startup_path_if_enabled();
    let quit_event = win32::QuitEventGuard::create();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Desktop Manager")
        .with_inner_size([1240.0, 820.0])
        .with_min_inner_size([980.0, 660.0])
        .with_decorations(false)
        .with_icon(tray::load_eframe_icon());

    if start_minimized {
        viewport = viewport
            .with_position([-32000.0, -32000.0])
            .with_taskbar(false)
            .with_active(false);
    }

    let native_options = eframe::NativeOptions {
        viewport,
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
        Box::new(move |cc| {
            Ok(Box::new(DesktopManagerApp::new(
                cc,
                start_minimized,
                open_quick_menu,
                quit_event,
            )))
        }),
    )
}
