//! Veer: opens the launcher (or, given a level's file, the editor on that
//! level), and installs a downloaded update once the window has closed.

// Windows shows no console behind the window in a finished build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod branding;
mod editor;
mod gamepad;
mod launcher;
mod level_file;
mod library;
mod scene;
mod ui;
mod updates;

use eframe::egui;

fn main() -> eframe::Result {
    let pending = updates::PendingSlot::default();
    // `veer <level.vge>` opens the editor straight on that level.
    let level = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(level_file::EXTENSION))
        });
    let slot = pending.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size(ui::theme::size::launcher::WINDOW)
            .with_min_inner_size(ui::theme::size::launcher::MIN_WINDOW)
            .with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let result = eframe::run_native(
        branding::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(launcher::Launcher::new(cc, slot, level)))),
    );
    // The window is gone: a downloaded update installs now.
    updates::install_pending(&pending);
    result
}

/// The logo, for the window's corner and the taskbar (the system's own
/// icon if it somehow can't be read).
fn window_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(eframe::icon_data::from_png_bytes(branding::LOGO_PNG).unwrap_or_default())
}
