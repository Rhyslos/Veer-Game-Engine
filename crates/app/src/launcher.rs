//! The launcher: the window Veer opens on, laid out as the earlier engine's
//! launcher (the design's File page). A column down the left with the logo
//! and the pages (Project settings while a project is open), and the page
//! in front beside it. The editor opens in the
//! same window; its File tab comes back here.

use crate::branding;
use crate::editor::{Asked, Editor, Leaving};
use crate::ui::frame::Sizes;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, colour, size, text};
use crate::ui::widgets;
use crate::updates::{State, Updates};
use eframe::egui::{self, Align, Layout, Ui, pos2, vec2};

#[path = "launcher_projects.rs"]
mod projects;

/// The settings key the skipped build is kept under.
const SKIPPED_BUILD_KEY: &str = "skipped_build";
/// Where the editor's slot sizes are kept between runs.
const SIZES_KEY: &str = "frame_sizes";

/// What to open in the editor.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Opening {
    /// The editor as it was, or on the test scene the first time.
    TestScene,
    /// A level's file.
    Level(std::path::PathBuf),
    /// A project, by its folder or its project file.
    Project(std::path::PathBuf),
}

/// The launcher's pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Projects,
    Updates,
    /// The open project's settings.
    Settings,
}

/// The launcher window, and the editor it opens in the same window.
pub(crate) struct Launcher {
    updates: Updates,
    page: Page,
    /// The logo, for the column's top. Kept here:
    /// the picture is freed when this goes.
    logo: Option<egui::TextureHandle>,
    /// The editor, once opened: kept while the launcher shows, so going
    /// back to it is instant.
    editor: Option<Editor>,
    /// Whether the editor fills the window now.
    in_editor: bool,
    /// Why the editor couldn't open, if it couldn't.
    problem: Option<String>,
    /// What was named when Veer was started, opened in the editor on the
    /// first frame.
    to_open: Option<Opening>,
    /// The Projects page: recent projects and making new ones.
    projects: projects::ProjectsPage,
    /// The editor's slot sizes as last kept, to keep them again when
    /// they change.
    saved_sizes: Option<Sizes>,
}

impl Launcher {
    /// Opens the launcher, starting a quiet check for updates.
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        pending: crate::updates::PendingSlot,
        to_open: Option<Opening>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let skipped = cc
            .storage
            .and_then(|s| eframe::get_value::<Option<u64>>(s, SKIPPED_BUILD_KEY))
            .flatten();
        let recent = cc
            .storage
            .and_then(|s| eframe::get_value::<crate::project::Recent>(s, projects::RECENT_KEY))
            .unwrap_or_default();
        let folder = cc
            .storage
            .and_then(|s| eframe::get_value::<std::path::PathBuf>(s, projects::FOLDER_KEY));
        let mut updates = Updates::new(crate::updates::this_copy(), skipped, pending);
        updates.check(&cc.egui_ctx, false);
        Self {
            updates,
            page: Page::Projects,
            logo: load_logo(&cc.egui_ctx),
            editor: None,
            in_editor: false,
            problem: None,
            to_open,
            projects: projects::ProjectsPage::new(recent, folder),
            saved_sizes: None,
        }
    }
}

/// The logo as a picture the window can draw.
fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(branding::LOGO_PNG).ok()?;
    let size = [icon.width as usize, icon.height as usize];
    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    Some(ctx.load_texture("logo", picture, egui::TextureOptions::LINEAR))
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
        if let Some(opening) = self.to_open.take() {
            self.open(opening, frame);
        }
        // Closing the window with changes not saved asks first.
        if ui.ctx().input(|i| i.viewport().close_requested())
            && let Some(editor) = &mut self.editor
            && editor.any_unsaved()
            && !editor.quit_agreed()
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.in_editor = true;
            editor.leave(Leaving::Quit);
        }
        if self.projects.changed
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, projects::RECENT_KEY, &self.projects.recent);
            eframe::set_value(storage, projects::FOLDER_KEY, &self.projects.folder);
            storage.flush();
            self.projects.changed = false;
        }
        // The slots' sizes are kept once a drag of an edge has let go.
        if let Some(editor) = &self.editor
            && Some(editor.sizes()) != self.saved_sizes
            && !ui.ctx().input(|i| i.pointer.any_down())
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, SIZES_KEY, &editor.sizes());
            storage.flush();
            self.saved_sizes = Some(editor.sizes());
        }
        if self.in_editor
            && let (Some(editor), Some(gpu)) = (&mut self.editor, frame.wgpu_render_state())
        {
            match editor.ui(ui, gpu) {
                Asked::Nothing => {}
                Asked::Launcher => self.in_editor = false,
                Asked::ProjectSettings => {
                    self.in_editor = false;
                    self.page = Page::Settings;
                }
            }
            self.project_outcome();
            return;
        }
        let mut open = false;
        self.side(ui, &mut open);
        let [pad_y, pad_x] = size::launcher::PAGE_PAD;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colour::APP)
                    .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8)),
            )
            .show(ui, |ui| match self.page {
                Page::Projects => {
                    if let Some(opening) = self.projects_page(ui) {
                        self.to_open = Some(opening);
                    }
                }
                Page::Updates => self.updates_page(ui),
                Page::Settings => match &mut self.editor {
                    Some(editor) if editor.has_project() => editor.project_settings(ui),
                    _ => self.page = Page::Projects,
                },
            });
        if open {
            self.open_editor(frame);
        }
    }
}

impl Launcher {
    /// The column down the left: the logo and name, Back to the editor
    /// while it's open, and the pages.
    fn side(&mut self, ui: &mut Ui, open: &mut bool) {
        let [pad_y, pad_x] = size::launcher::SIDE_PAD;
        egui::Panel::left("launcher side")
            .exact_size(size::launcher::SIDE_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colour::RIBBON)
                    .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8)),
            )
            .show(ui, |ui| {
                let whole = ui.max_rect().expand2(vec2(pad_x, pad_y));
                ui.painter().vline(
                    whole.right() - size::LINE / 2.0,
                    whole.y_range(),
                    egui::Stroke::new(size::LINE, colour::LINE),
                );
                self.brand(ui);
                ui.add_space(size::launcher::BRAND_GAP);
                ui.spacing_mut().item_spacing = vec2(0.0, size::MENU_GAP);
                if self.editor.is_some()
                    && widgets::menu_item(ui, Icon::ChevronLeft, "Back to the editor", false)
                        .clicked()
                {
                    *open = true;
                }
                let project = self.editor.as_ref().is_some_and(Editor::has_project);
                let pages = [
                    (Icon::FourSquares, "Projects", Page::Projects),
                    (Icon::Gear, "Project settings", Page::Settings),
                    (Icon::Import, "Updates", Page::Updates),
                ];
                for (icon, label, page) in pages {
                    if page == Page::Settings && !project {
                        continue;
                    }
                    if widgets::menu_item(ui, icon, label, self.page == page).clicked() {
                        self.page = page;
                    }
                }
            });
    }

    /// The logo, the program's name, and which build this is.
    fn brand(&self, ui: &mut Ui) {
        let side = size::launcher::LOGO;
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), side), egui::Sense::hover());
        let corner = pos2(row.left() + size::GAP, row.top());
        widgets::logo_tile(
            ui,
            corner,
            side,
            self.logo.as_ref().map(egui::TextureHandle::id),
        );
        let left = corner.x + side + size::launcher::LOGO_GAP;
        let name =
            egui::Rect::from_min_max(pos2(left, row.top()), pos2(row.right(), row.center().y));
        widgets::words(
            ui,
            name,
            egui::Align2::LEFT_BOTTOM,
            branding::NAME,
            text::card_name(),
            colour::TEXT_EMPHASIS,
        );
        let build = match self.updates.copy.build {
            Some(build) => format!("build {build}"),
            None => "built from the code".to_string(),
        };
        let below = egui::Rect::from_min_max(pos2(left, row.center().y), row.max);
        widgets::words(
            ui,
            below,
            egui::Align2::LEFT_TOP,
            &build,
            text::small(),
            colour::TEXT_META,
        );
    }

    /// Opens `opening` in the editor; a project opened is remembered first
    /// among the recent ones, one that can't be is said on the page.
    fn open(&mut self, opening: Opening, frame: &eframe::Frame) {
        let fresh = self.editor.is_none();
        self.open_editor(frame);
        let Some(editor) = &mut self.editor else {
            return;
        };
        match opening {
            Opening::TestScene if fresh => {}
            Opening::TestScene => editor.leave(Leaving::TestScene),
            // Started on a level: it's the only tab, not one beside the
            // test scene.
            Opening::Level(level) if fresh => editor.open_alone(level),
            Opening::Level(level) => editor.leave(Leaving::Level(level)),
            Opening::Project(path) => editor.leave(Leaving::Project(path)),
        }
        self.project_outcome();
    }

    /// How opening a project went (now, or once the question about unsaved
    /// changes is answered): one opened is remembered first among the
    /// recent ones, one that can't be is said on the page.
    fn project_outcome(&mut self) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        match editor.take_project_opened() {
            Some(Ok(root)) => {
                self.projects.recent.opened(&root);
                self.projects.changed = true;
            }
            Some(Err(why)) => {
                self.problem = Some(format!("That project can't be opened: {why}."));
                self.in_editor = false;
            }
            None => {}
        }
    }

    /// Opens the editor in this window, the first time making it on the
    /// window's GPU.
    fn open_editor(&mut self, frame: &eframe::Frame) {
        if self.editor.is_none() {
            let made = match frame.wgpu_render_state() {
                Some(gpu) => Editor::new(gpu),
                None => Err("the window has no GPU to draw with".to_string()),
            };
            match made {
                Ok(mut editor) => {
                    if let Some(sizes) = frame
                        .storage()
                        .and_then(|s| eframe::get_value::<Sizes>(s, SIZES_KEY))
                    {
                        editor.set_sizes(sizes);
                    }
                    self.saved_sizes = Some(editor.sizes());
                    self.editor = Some(editor);
                }
                Err(why) => {
                    self.problem = Some(format!("The editor couldn't open: {why}."));
                    return;
                }
            }
        }
        self.problem = None;
        self.in_editor = true;
    }

    /// Updates: a newer build's offer, this copy and the newest build.
    fn updates_page(&mut self, ui: &mut Ui) {
        let busy = matches!(self.updates.state, State::Checking | State::Downloading(_));
        let mut check = false;
        widgets::page_head(
            ui,
            "Updates",
            &format!(
                "New builds of {} come from GitHub. Your projects are kept through every update.",
                branding::NAME
            ),
            |ui| {
                check = ui
                    .add_enabled_ui(!busy, |ui| widgets::plain(ui, "Check now"))
                    .inner
                    .clicked();
            },
        );
        if check {
            let ctx = ui.ctx().clone();
            self.updates.check(&ctx, true);
        }
        ui.add_space(size::PAGE_BLOCK_GAP);
        ui.set_max_width(640.0);
        self.offer(ui);
        widgets::card(ui, |ui| self.rows(ui));
    }

    /// The card offering a newer build, when there is one.
    fn offer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let may_update = self.updates.copy.may_update().is_ok();
        let (title, sentence) = match &self.updates.state {
            State::Available(r) if may_update => (
                format!("Build {} is out", r.build),
                "Download it now. It installs when you close Veer, or straight away with Restart to update.",
            ),
            State::Available(r) => (
                format!("Build {} is out", r.build),
                "This copy wasn't installed with the installer, so it can't update itself. Get the new build from the releases page.",
            ),
            State::Downloading(b) => (format!("Build {b}"), "Downloading…"),
            State::Ready { build, .. } => (
                format!("Build {build} is ready"),
                "Downloaded and checked. It installs when you close Veer, or now with Restart to update.",
            ),
            _ => return,
        };
        widgets::card(ui, |ui| {
            widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS);
            ui.add_space(4.0);
            widgets::sentence(ui, sentence);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                match &self.updates.state {
                    State::Available(_) if may_update => {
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
                }
            });
        });
        ui.add_space(size::PAGE_BLOCK_GAP / 2.0);
    }

    /// This copy and the newest build.
    fn rows(&mut self, ui: &mut Ui) {
        let this = match self.updates.copy.build {
            Some(build) => format!("Build {build}"),
            None => "Built from the code".to_string(),
        };
        let (newest, ink) = match &self.updates.state {
            State::NotChecked => ("Not checked yet.".to_string(), colour::TEXT_META),
            State::Checking => ("Checking…".to_string(), colour::TEXT_META),
            State::UpToDate(b) => (format!("Build {b}: you have it."), colour::SUCCESS_TEXT),
            State::Available(r) => (
                format!("Build {}: newer than this copy.", r.build),
                colour::TEXT_BODY,
            ),
            State::Skipped(b) => (
                format!("Build {b}: skipped. Check now offers it again."),
                colour::TEXT_META,
            ),
            State::Downloading(b) | State::Ready { build: b, .. } => {
                (format!("Build {b}"), colour::TEXT_BODY)
            }
            State::FromSource => (
                "Copies built from the code don't update themselves; installed copies do."
                    .to_string(),
                colour::TEXT_META,
            ),
            State::Failed(why) => (format!("Couldn't check: {why}"), colour::ERROR_TEXT),
        };
        egui::Grid::new("builds")
            .num_columns(2)
            .spacing([32.0, 12.0])
            .show(ui, |ui| {
                row(ui, "This copy", &this, colour::TEXT_BODY);
                row(ui, "Newest build", &newest, ink);
            });
    }
}

/// A setting's name and its value, as one row of a two-column grid.
fn row(ui: &mut Ui, name: &str, value: &str, ink: egui::Color32) {
    widgets::label(ui, name, text::setting_name(), colour::TEXT_BODY);
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        widgets::label(ui, value, text::setting_hint(), ink);
    });
    ui.end_row();
}
