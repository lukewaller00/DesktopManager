use egui::ViewportCommand;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ShowWindow,
    ToggleQuickMenu { x: i32, y: i32 },
}

pub fn create_procedural_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.45;

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            let in_bezel = fx >= 2.0 && fx <= s - 2.0 && fy >= 3.0 && fy <= s - 6.0;
            let in_screen = fx >= 4.0 && fx <= s - 4.0 && fy >= 5.0 && fy <= s - 8.0;
            let in_stand_neck = (fx - cx).abs() <= 2.2 && fy > s - 6.0 && fy <= s - 3.0;
            let in_stand_base = (fx - cx).abs() <= 6.5 && fy > s - 3.5 && fy <= s - 1.5;

            if in_screen {
                let dx = fx - cx;
                let dy = fy - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < s * 0.22 {
                    rgba[idx] = 245;
                    rgba[idx + 1] = 178;
                    rgba[idx + 2] = 48;
                    rgba[idx + 3] = 255;
                } else if fy > cy + 1.0 {
                    rgba[idx] = 224;
                    rgba[idx + 1] = 112;
                    rgba[idx + 2] = 36;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 32;
                    rgba[idx + 1] = 104;
                    rgba[idx + 2] = 188;
                    rgba[idx + 3] = 255;
                }
            } else if in_bezel || in_stand_neck || in_stand_base {
                rgba[idx] = 215;
                rgba[idx + 1] = 222;
                rgba[idx + 2] = 235;
                rgba[idx + 3] = 255;
            } else {
                rgba[idx + 3] = 0;
            }
        }
    }
    rgba
}

pub fn load_eframe_icon() -> egui::IconData {
    let size = 32;
    egui::IconData {
        rgba: create_procedural_icon_rgba(size),
        width: size,
        height: size,
    }
}

pub struct TrayManager {
    _tray_icon: TrayIcon,
}

impl TrayManager {
    pub fn new(
        egui_ctx: egui::Context,
        window_hidden: Arc<AtomicBool>,
        main_hwnd: isize,
        on_command: Arc<dyn Fn(TrayCommand) + Send + Sync>,
    ) -> Result<Self, String> {
        let mut last_err = String::new();
        let mut built_tray = None;
        for attempt in 0..6 {
            let icon = Icon::from_rgba(create_procedural_icon_rgba(32), 32, 32)
                .map_err(|e| format!("Failed creating tray icon: {}", e))?;
            match TrayIconBuilder::new()
                .with_tooltip("Desktop Manager — Display & Blue Light Control")
                .with_icon(icon)
                .build()
            {
                Ok(t) => {
                    built_tray = Some(t);
                    break;
                }
                Err(e) => {
                    last_err = format!("Failed building tray icon: {}", e);
                    if attempt < 5 {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                }
            }
        }
        let tray_icon = built_tray.ok_or(last_err)?;

        // Event-driven tray click handler: left-click opens full app, right-click toggles Quick Access flyout.
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| match ev {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                dispatch_cmd(
                    TrayCommand::ShowWindow,
                    &egui_ctx,
                    &window_hidden,
                    main_hwnd,
                    &on_command,
                );
            }
            TrayIconEvent::Click {
                button: MouseButton::Right,
                button_state: MouseButtonState::Up,
                position,
                ..
            } => {
                dispatch_cmd(
                    TrayCommand::ToggleQuickMenu {
                        x: position.x.round() as i32,
                        y: position.y.round() as i32,
                    },
                    &egui_ctx,
                    &window_hidden,
                    main_hwnd,
                    &on_command,
                );
            }
            _ => {}
        }));

        Ok(Self {
            _tray_icon: tray_icon,
        })
    }

    pub fn update_tooltip(&self, text: &str) {
        let _ = self._tray_icon.set_tooltip(Some(text));
    }
}

fn dispatch_cmd(
    cmd: TrayCommand,
    ctx: &egui::Context,
    window_hidden: &Arc<AtomicBool>,
    main_hwnd: isize,
    on_command: &Arc<dyn Fn(TrayCommand) + Send + Sync>,
) {
    match &cmd {
        TrayCommand::ShowWindow => {
            window_hidden.store(false, Ordering::SeqCst);
            crate::win32::show_window_from_tray(main_hwnd);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        TrayCommand::ToggleQuickMenu { .. } => {
            on_command(cmd);
            // Safe even when main window is hidden because our cloaked off-screen window keeps WS_VISIBLE = 1.
            ctx.request_repaint();
        }
    }
}
