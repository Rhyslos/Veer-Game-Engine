//! The launcher: the window Veer opens on. For now it shows which build
//! this is and keeps Veer up to date; projects come with the editor.

use crate::updates::{State, Updates};
use crate::{branding, theme, widgets};
use eframe::egui::{self, Ui};

/// The settings key the skipped build is kept under.
const SKIPPED_BUILD_KEY: &str = "skipped_build";

/// The launcher window.
pub(crate) struct Launcher {
    updates: Updates,
}

impl Launcher {
    /// Opens the launcher, starting a quiet check for updates.
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        pending: crate::updates::PendingSlot,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let skipped = cc
            .storage
            .and_then(|s| eframe::get_value::<Option<u64>>(s, SKIPPED_BUILD_KEY))
            .flatten();
        let mut updates = Updates::new(crate::updates::this_copy(), skipped, pending);
        updates.check(&cc.egui_ctx, false);
        Self { updates }
    }
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.updates.frame();
        if let Some(skipped) = self.updates.take_unsaved_skip()
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, SKIPPED_BUILD_KEY, &skipped);
            storage.flush();
        }
        egui::Panel::left("side")
            .exact_size(260.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(24))
            .show(ui, side);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::APP)
                    .inner_margin(theme::PAGE_PAD as i8),
            )
            .show(ui, |ui| self.page(ui));
    }
}

/// The side panel: the program's name and its one page.
fn side(ui: &mut Ui) {
    widgets::strong(ui, branding::NAME, 22.0);
    ui.add_space(28.0);
    let row = egui::Frame::new()
        .fill(theme::CARD)
        .corner_radius(egui::CornerRadius::same(theme::BUTTON_RADIUS))
        .inner_margin(egui::Margin::symmetric(12, 8));
    row.show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::strong(ui, "Updates", 15.0);
    });
}

impl Launcher {
    fn page(&mut self, ui: &mut Ui) {
        ui.set_max_width(720.0);
        widgets::page_head(
            ui,
            "Updates",
            &format!(
                "New builds of {} come from GitHub. Your projects are kept through every update.",
                branding::NAME
            ),
        );
        ui.add_space(24.0);
        self.offer(ui);
        widgets::card(ui, |ui| self.rows(ui));
    }

    /// The card offering a newer build, when there is one.
    fn offer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (title, sentence) = match &self.updates.state {
            State::Available(r) if self.updates.copy.may_update().is_ok() => (
                format!("Build {} is out", r.build),
                "Download it now; it installs when you close Veer, or straight away with Restart to update.".to_string(),
            ),
            State::Available(r) => (
                format!("Build {} is out", r.build),
                "This copy wasn't installed with the installer, so it can't update itself. Get the new build from the releases page.".to_string(),
            ),
            State::Downloading(b) => (format!("Build {b}"), "Downloading…".to_string()),
            State::Ready { build, .. } => (
                format!("Build {build} is ready"),
                "Downloaded and checked. It installs when you close Veer, or now with Restart to update.".to_string(),
            ),
            _ => return,
        };
        widgets::card(ui, |ui| {
            widgets::strong(ui, &title, 18.0);
            ui.add_space(4.0);
            widgets::words(ui, &sentence, 14.0, theme::TEXT_WEAK);
            ui.add_space(14.0);
            ui.horizontal(|ui| match &self.updates.state {
                State::Available(_) if self.updates.copy.may_update().is_ok() => {
                    if widgets::primary(ui, "Update now").clicked() {
                        self.updates.update_now(&ctx);
                    }
                    if widgets::plain(ui, "Skip this version").clicked() {
                        self.updates.skip();
                    }
                }
                State::Available(_) => {
                    if widgets::plain(ui, "Open the releases page").clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(crate::updates::releases_page()));
                    }
                }
                State::Ready { .. } if widgets::primary(ui, "Restart to update").clicked() => {
                    self.updates.restart_to_update(&ctx);
                }
                _ => {}
            });
        });
        ui.add_space(16.0);
    }

    /// This copy and the newest build, with Check now.
    fn rows(&mut self, ui: &mut Ui) {
        let this = match self.updates.copy.build {
            Some(build) => format!("Build {build}"),
            None => "Built from the code".to_string(),
        };
        let (newest, colour) = match &self.updates.state {
            State::NotChecked => ("Not checked yet.".to_string(), theme::TEXT_WEAK),
            State::Checking => ("Checking…".to_string(), theme::TEXT_WEAK),
            State::UpToDate(b) => (format!("Build {b}: you have it."), theme::SUCCESS),
            State::Available(r) => (
                format!("Build {}: newer than this copy.", r.build),
                theme::TEXT,
            ),
            State::Skipped(b) => (
                format!("Build {b}: skipped. Check now offers it again."),
                theme::TEXT_WEAK,
            ),
            State::Downloading(b) | State::Ready { build: b, .. } => {
                (format!("Build {b}"), theme::TEXT)
            }
            State::FromSource => (
                "Copies built from the code don't update themselves; installed copies do."
                    .to_string(),
                theme::TEXT_WEAK,
            ),
            State::Failed(why) => (format!("Couldn't check: {why}"), theme::ERROR),
        };
        egui::Grid::new("builds")
            .num_columns(2)
            .spacing([32.0, 12.0])
            .show(ui, |ui| {
                row(ui, "This copy", &this, theme::TEXT);
                row(ui, "Newest build", &newest, colour);
            });
        ui.add_space(16.0);
        let busy = matches!(self.updates.state, State::Checking | State::Downloading(_));
        if ui
            .add_enabled_ui(!busy, |ui| widgets::plain(ui, "Check now"))
            .inner
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.updates.check(&ctx, true);
        }
    }
}

/// A label and its value, as one row of a two-column grid.
fn row(ui: &mut Ui, label: &str, value: &str, colour: egui::Color32) {
    widgets::words(ui, label, 14.0, theme::TEXT_WEAK);
    widgets::words(ui, value, 14.0, colour);
    ui.end_row();
}
