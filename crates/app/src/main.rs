//! Veer: opens the launcher, and installs a downloaded update once the
//! window has closed.

// Windows shows no console behind the window in a finished build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod branding;
mod launcher;
mod theme;
mod updates;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    let pending = updates::PendingSlot::default();
    let slot = pending.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        branding::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(launcher::Launcher::new(cc, slot)))),
    );
    // The window is gone: a downloaded update installs now.
    updates::install_pending(&pending);
    result
}
