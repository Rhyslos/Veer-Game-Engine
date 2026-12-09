//! Veer: opens the launcher, a small window of its own; or, started with
//! a level's file, a project or `--test-scene` (as the launcher starts a
//! copy of it), the editor on it. A downloaded update installs once the
//! window has closed.

// Windows shows no console behind the window in a finished build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod branding;
mod code;
mod command_line;
mod editor;
mod editor_window;
mod files;
mod gamepad;
mod launcher;
mod level_file;
mod library;
mod project;
#[cfg(test)]
mod scale_tests;
mod scene;
mod ui;
mod updates;

use eframe::egui;

fn main() -> eframe::Result {
    let started = match command_line::read(std::env::args_os().skip(1)) {
        command_line::Asked::Window(started) => started,
        command_line::Asked::CheckProject(path, smoke) => {
            std::process::exit(command_line::check_project(&path, smoke))
        }
        command_line::Asked::Play(asked) => std::process::exit(command_line::play_project(&asked)),
        command_line::Asked::Help => {
            print!("{}", command_line::usage());
            return Ok(());
        }
        command_line::Asked::Wrong(why) => {
            eprintln!("{why} Try --help.");
            std::process::exit(2)
        }
    };
    let pending = match started.update {
        Some(installer) => updates::handed_on(installer),
        None => updates::PendingSlot::default(),
    };
    let result = match started.opening {
        Some(opening) => editor(opening),
        None => launcher(pending.clone()),
    };
    // The window is gone: a downloaded update installs now.
    updates::install_pending(&pending);
    result
}

/// The launcher's small window, in the middle of the screen.
fn launcher(pending: updates::PendingSlot) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size(ui::theme::size::launcher::WINDOW)
            .with_min_inner_size(ui::theme::size::launcher::MIN_WINDOW)
            .with_icon(window_icon()),
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        branding::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(launcher::Launcher::new(cc, pending)))),
    )
}

/// The editor's window on `opening`, its size and place kept apart from
/// the launcher's.
fn editor(opening: editor_window::Opening) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size(ui::theme::size::EDITOR_WINDOW)
            .with_min_inner_size(ui::theme::size::launcher::MIN_WINDOW)
            .with_maximized(true)
            .with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        branding::EDITOR_APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(editor_window::EditorWindow::new(cc, opening)))),
    )
}

/// The logo, for the window's corner and the taskbar (the system's own
/// icon if it somehow can't be read).
fn window_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(eframe::icon_data::from_png_bytes(branding::LOGO_PNG).unwrap_or_default())
}
