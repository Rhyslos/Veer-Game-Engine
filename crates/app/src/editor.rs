//! The editor: the tab bar along the top, as the earlier engine's (File,
//! whose menu opens and saves levels, then the tabs), and the viewport
//! under it: the level's entities drawn by the `render` crate into a
//! picture the window shows. The level starts as the test scene; a click
//! adds a slime to it, and every change can be undone and redone.

use crate::gamepad::Gamepads;
use crate::level_file::{self, FileWindow, Purpose};
use crate::scene::{self, Player};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu, wgpu};
use game::Clock;
use game::history::History;
use game::input::{Actions, Devices, PAD_BUTTONS};
use game::world::{EntityId, Transform, World};
use render::{Camera, PictureId, PixelSettings, Renderer, Scaling, Target};
use std::path::PathBuf;

/// The test sprite: a 16 by 16 pixel character.
const TEST_SPRITE: &[u8] = include_bytes!("../assets/test-sprite.png");

/// The viewport's background, behind everything drawn: the theme's
/// viewport grey.
const BACKGROUND: [f32; 4] = [
    colour::VIEWPORT.r() as f32 / 255.0,
    colour::VIEWPORT.g() as f32 / 255.0,
    colour::VIEWPORT.b() as f32 / 255.0,
    1.0,
];

/// What the editor asks the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Nothing.
    Nothing,
    /// Go back to the launcher.
    Launcher,
}

/// The editor's viewport: what it draws, and the picture the window shows.
pub(crate) struct Editor {
    renderer: Renderer,
    /// The test sprite's picture: the only one there is yet.
    slime: PictureId,
    /// The level being edited.
    world: World,
    /// Its undo and redo.
    history: History,
    /// Its file, once it's been saved or opened.
    path: Option<PathBuf>,
    /// The Open or Save window, while one is open.
    file_window: FileWindow,
    /// What the last save or open said, shown under the game's picture.
    message: Option<String>,
    /// The game's clock: it runs while playing, and the slimes hop on it.
    clock: Clock,
    /// The keyboard, mouse and gamepad, fed while the game plays.
    devices: Devices,
    gamepads: Gamepads,
    actions: Actions,
    /// The level's entity the game's actions steer, if it has one, and
    /// how it's moving.
    player: Option<(EntityId, Player)>,
    camera: Camera,
    /// The game's pixels: drawn at its resolution, then scaled.
    pixels: PixelSettings,
    /// The wheel's notches not yet turned into a zoom step.
    scrolled: f32,
    shown: Option<Shown>,
}

/// The picture the game is drawn into, as the window knows it.
struct Shown {
    target: Target,
    texture: egui::TextureId,
    /// How the window samples it: nearest for pixel-perfect, smoothed
    /// otherwise.
    filter: wgpu::FilterMode,
}

impl Editor {
    /// Opens the editor on the window's GPU, or explains why it can't.
    pub(crate) fn new(gpu: &egui_wgpu::RenderState) -> Result<Self, String> {
        let mut renderer = Renderer::new(&gpu.device);
        let slime = load_picture(&mut renderer, gpu, TEST_SPRITE)?;
        let mut editor = Self {
            renderer,
            slime,
            world: World::default(),
            history: History::new(&World::default()),
            path: None,
            file_window: FileWindow::default(),
            message: None,
            clock: Clock::default(),
            devices: Devices::default(),
            gamepads: Gamepads::default(),
            actions: Actions::default(),
            player: None,
            camera: Camera::default(),
            pixels: PixelSettings::default(),
            scrolled: 0.0,
            shown: None,
        };
        editor.show_level(scene::test_level());
        Ok(editor)
    }

    /// Makes `world` the level being edited, its player standing where
    /// the level puts it.
    fn show_level(&mut self, world: World) {
        self.player = scene::find_player(&world).and_then(|id| {
            let local = world.get(id)?.local;
            Some((id, Player::standing(&local)))
        });
        self.history = History::new(&world);
        self.world = world;
    }

    /// Undoes or redoes the last step, saying which; the player then
    /// stands where the level now puts it.
    fn step(&mut self, back: bool) {
        let done = if back {
            self.history.undo(&mut self.world)
        } else {
            self.history.redo(&mut self.world)
        };
        self.message = Some(match (done, back) {
            (Some(name), true) => format!("Undid: {name}"),
            (Some(name), false) => format!("Redid: {name}"),
            (None, true) => "Nothing to undo".to_string(),
            (None, false) => "Nothing to redo".to_string(),
        });
        if let Some((id, player)) = &mut self.player
            && let Some(entity) = self.world.get(*id)
        {
            *player = Player::standing(&entity.local);
        }
    }

    /// Opens, saves or saves as, as the File menu or a key asked.
    fn carry_out(&mut self, command: Command) {
        match (command, &self.path) {
            (Command::Undo, _) => self.step(true),
            (Command::Redo, _) => self.step(false),
            (Command::Open, _) => self.file_window.ask(Purpose::Open, ""),
            (Command::Save, Some(path)) => self.save(path.clone()),
            (Command::Save | Command::SaveAs, _) => {
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map_or_else(|| "Level".to_string(), |n| n.to_string_lossy().into_owned());
                self.file_window.ask(Purpose::Save, &name);
            }
        }
    }

    /// Saves the level to `path`, saying how it went.
    fn save(&mut self, path: PathBuf) {
        self.message = Some(match level_file::save(&path, &self.world) {
            Ok(()) => {
                let said = format!("Saved {}", file_name(&path));
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't save {}: {why}", file_name(&path)),
        });
    }

    /// Opens the level at `path`, saying how it went.
    fn open(&mut self, path: PathBuf) {
        self.message = Some(match level_file::read(&path) {
            Ok(world) => {
                self.show_level(world);
                let said = format!("Opened {}", file_name(&path));
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't open {}: {why}", file_name(&path)),
        });
    }

    /// Adds a slime to the level with its feet at `place`.
    fn add_slime(&mut self, place: [f32; 2]) {
        let n = self.world.len() as u32;
        let slime = self
            .world
            .spawn(&format!("Slime {}", n + 1), Transform::at(place));
        if let Some(entity) = self.world.get_mut(slime) {
            entity.look = Some(scene::slime_look(n));
        }
        self.history.commit(&self.world, "Add a slime");
    }

    /// Draws the editor; what the person asked the window to do.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Asked {
        let mut asked = Asked::Nothing;
        let mut command = ui.input_mut(|i| {
            // The longer keys first: Ctrl + Z would also take Ctrl + Shift + Z.
            if i.consume_shortcut(&REDO_SHIFT) || i.consume_shortcut(&REDO) {
                Some(Command::Redo)
            } else if i.consume_shortcut(&UNDO) {
                Some(Command::Undo)
            } else if i.consume_shortcut(&SAVE_AS) {
                Some(Command::SaveAs)
            } else if i.consume_shortcut(&SAVE) {
                Some(Command::Save)
            } else if i.consume_shortcut(&OPEN) {
                Some(Command::Open)
            } else {
                None
            }
        });
        egui::Panel::top("tab bar")
            .frame(
                egui::Frame::new()
                    .fill(colour::APP)
                    .inner_margin(egui::Margin::symmetric(size::TAB_BAR_PAD as i8, 0)),
            )
            .exact_size(size::TAB_BAR_H)
            .show_separator_line(false)
            .show(ui, |ui| {
                let bar = ui.max_rect();
                let room = egui::Rect::from_min_max(
                    egui::pos2(bar.left(), bar.bottom() - size::TAB_H),
                    bar.right_bottom(),
                );
                let mut strip = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(room)
                        .layout(egui::Layout::left_to_right(egui::Align::Max)),
                );
                strip.spacing_mut().item_spacing.x = 0.0;
                let file = widgets::tab(&mut strip, "File", false);
                file_menu(&file, &mut asked, &mut command);
                widgets::tab(&mut strip, "Home", true);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colour::VIEWPORT))
            .show(ui, |ui| self.viewport(ui, gpu));
        if let Some(command) = command {
            self.carry_out(command);
        }
        match self.file_window.chosen() {
            Some((Purpose::Open, Some(path))) => self.open(path),
            Some((Purpose::Save, Some(path))) => self.save(path),
            _ => {}
        }
        asked
    }

    /// Draws the game at its own resolution, then shows that picture
    /// scaled into the viewport as the pixel settings say, with bars
    /// round it, and the scaling's switch in the corner. Dragging with the
    /// middle or right button moves the camera; the wheel zooms towards
    /// the pointer.
    fn viewport(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0.0, colour::APP);
        let per_point = ui.ctx().pixels_per_point();
        let fit = self
            .pixels
            .fit([area.width() * per_point, area.height() * per_point]);
        let picture = egui::Rect::from_min_size(
            area.min + egui::vec2(fit.offset[0], fit.offset[1]) / per_point,
            egui::vec2(fit.size[0], fit.size[1]) / per_point,
        );
        self.camera.pixels_per_unit = self.pixels.per_unit;
        self.run(ui);
        self.steer(ui, area, picture, fit.scale / per_point);
        let filter = match self.pixels.scaling {
            Scaling::PixelPerfect => wgpu::FilterMode::Nearest,
            Scaling::Smooth => wgpu::FilterMode::Linear,
        };
        self.prepare(gpu, self.pixels.resolution, filter);
        let Some(shown) = &self.shown else {
            return;
        };
        let slime = self.slime;
        let sprites = scene::sprites(
            &self.world,
            self.player.as_ref().map(|(id, player)| (*id, player)),
            self.clock.time(),
            |name| (name == scene::SLIME).then_some(slime),
        );
        self.renderer.draw(
            &gpu.device,
            &gpu.queue,
            &shown.target,
            &self.seen_through(),
            &sprites,
            BACKGROUND,
        );
        egui::Image::new((shown.texture, picture.size())).paint_at(ui, picture);
        self.scaling_switch(ui, area);
        self.play_switch(ui, area);
        if let Some(message) = &self.message {
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area.shrink(8.0))
                    .layout(egui::Layout::bottom_up(egui::Align::Min)),
            );
            widgets::label(&mut row, message, text::segment(), colour::TEXT_META);
        }
    }

    /// The camera the game is drawn through: on whole pixels when
    /// pixel-perfect.
    fn seen_through(&self) -> Camera {
        match self.pixels.scaling {
            Scaling::PixelPerfect => self.camera.snapped(),
            Scaling::Smooth => self.camera,
        }
    }

    /// Moves the game's clock on by the time since the last frame, and
    /// runs the ticks it gives. Each tick, every slime hops a little.
    fn run(&mut self, ui: &egui::Ui) {
        let real = ui.input(|i| i.unstable_dt);
        self.feed(ui);
        let ticks = self.clock.advance(f64::from(real));
        for _ in 0..ticks {
            let frame = self.devices.sample(&self.actions);
            if let Some((id, player)) = &mut self.player {
                player.tick(&frame, self.clock.delta() as f32);
                if let Some(entity) = self.world.get_mut(*id) {
                    player.write_into(&mut entity.local);
                }
                // Walking between other changes is one step.
                self.history
                    .commit_slots(&self.world, "Walk the player", &[id.slot()]);
            }
        }
        if !self.clock.paused {
            ui.ctx().request_repaint();
        }
    }

    /// Hands the game the keys, mouse buttons and gamepad while it plays
    /// and the window has focus; otherwise lets everything go, so no key
    /// stays stuck down.
    fn feed(&mut self, ui: &egui::Ui) {
        let (events, focused) = ui.input(|i| (i.events.clone(), i.focused));
        if self.clock.paused || !focused {
            self.devices.release_all();
            return;
        }
        for event in events {
            match event {
                egui::Event::Key {
                    key,
                    pressed,
                    repeat: false,
                    ..
                } => self.devices.set(key.name(), pressed),
                egui::Event::PointerButton {
                    button, pressed, ..
                } => {
                    if let Some(name) = mouse_name(button) {
                        self.devices.set(name, pressed);
                    }
                }
                _ => {}
            }
        }
        let pad = self.gamepads.read().unwrap_or_default();
        for button in PAD_BUTTONS {
            self.devices
                .set(&format!("Pad {button}"), pad.buttons.contains(button));
        }
        self.devices.set_sticks(pad.sticks);
    }

    /// Playing or Paused in the viewport's top-left corner, and the game's
    /// time beside it.
    fn play_switch(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let mut place = corner_row(ui, area, egui::Layout::left_to_right(egui::Align::Center));
        widgets::segmented(
            &mut place,
            "playing",
            &mut self.clock.paused,
            &[(false, "Playing"), (true, "Paused")],
        );
        place.add_space(2.0 * size::GAP);
        widgets::label(
            &mut place,
            &game_time(self.clock.time()),
            text::segment(),
            colour::TEXT_META,
        );
    }

    /// Moves and zooms the camera from the mouse over `area`, and adds a
    /// slime where the game's picture is clicked. `picture` is
    /// where the game's picture is drawn, `scale` how many points a game
    /// pixel takes there.
    fn steer(&mut self, ui: &egui::Ui, area: egui::Rect, picture: egui::Rect, scale: f32) {
        let response = ui.interact(
            area,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );
        let scale = scale.max(f32::EPSILON);
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
            && picture.contains(pointer)
        {
            let at = (pointer - picture.min) / scale;
            let place = self
                .seen_through()
                .to_world([at.x, at.y], self.pixels.resolution);
            self.add_slime(place);
        }
        let held = response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary);
        if held {
            let by = response.drag_delta() / scale;
            self.camera.drag([by.x, by.y]);
        }
        if !response.hovered() {
            self.scrolled = 0.0;
            return;
        }
        self.scrolled += wheel_notches(ui);
        if !self.scrolled.is_finite() {
            self.scrolled = 0.0;
        }
        let steps = self.scrolled.trunc();
        if steps == 0.0 {
            return;
        }
        self.scrolled -= steps;
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .unwrap_or(picture.center());
        let at = (pointer - picture.min) / scale;
        self.camera
            .zoom_at(steps as i32, [at.x, at.y], self.pixels.resolution);
    }

    /// Pixel-perfect or Smooth in the viewport's top-right corner, and the
    /// camera's zoom beside it.
    fn scaling_switch(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let mut place = corner_row(ui, area, egui::Layout::right_to_left(egui::Align::Center));
        widgets::segmented(
            &mut place,
            "scaling",
            &mut self.pixels.scaling,
            &[
                (Scaling::PixelPerfect, "Pixel-perfect"),
                (Scaling::Smooth, "Smooth"),
            ],
        );
        place.add_space(2.0 * size::GAP);
        let zoom = format!("{}×", self.camera.zoom);
        widgets::label(&mut place, &zoom, text::segment(), colour::TEXT_META);
    }

    /// The game's picture, made again when its size changes, and its
    /// sampling changed when the scaling does.
    fn prepare(&mut self, gpu: &egui_wgpu::RenderState, size: [u32; 2], filter: wgpu::FilterMode) {
        let same = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.target.size() == size && shown.filter == filter);
        if same {
            return;
        }
        let old = self.shown.take();
        let old_texture = old.as_ref().map(|o| o.texture);
        let target = match old {
            Some(Shown { target, .. }) if target.size() == size => target,
            _ => Target::new(&gpu.device, size),
        };
        let mut egui_renderer = gpu.renderer.write();
        let texture = match old_texture {
            Some(texture) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(
                    &gpu.device,
                    target.view(),
                    filter,
                    texture,
                );
                texture
            }
            None => egui_renderer.register_native_texture(&gpu.device, target.view(), filter),
        };
        self.shown = Some(Shown {
            target,
            texture,
            filter,
        });
    }
}

/// What the File menu or a key asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
}

/// The keys for the File menu's rows.
const OPEN: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const SAVE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const SAVE_AS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::S,
);

const UNDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_SHIFT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::Z,
);

/// The File menu, opened by its tab: opening and saving the level, going
/// back to the launcher, and quitting.
fn file_menu(tab: &egui::Response, asked: &mut Asked, command: &mut Option<Command>) {
    egui::Popup::menu(tab).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        for (row, keys, chosen) in [
            ("Open…", "Ctrl + O", Command::Open),
            ("Save", "Ctrl + S", Command::Save),
            ("Save as…", "Ctrl + Shift + S", Command::SaveAs),
        ] {
            if widgets::menu_row(ui, row, keys).clicked() {
                *command = Some(chosen);
                ui.close();
            }
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Back to the launcher", "").clicked() {
            *asked = Asked::Launcher;
            ui.close();
        }
        if widgets::menu_row(ui, "Quit Veer", "").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

/// A file's name, for messages.
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// How many points of smooth scrolling (a touchpad's) make one notch of a
/// mouse wheel, which is one zoom step.
const POINTS_PER_NOTCH: f32 = 50.0;

/// The wheel's notches this frame, up positive, parts of a notch kept.
fn wheel_notches(ui: &egui::Ui) -> f32 {
    ui.input(|i| {
        i.events
            .iter()
            .map(|event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / POINTS_PER_NOTCH,
                    egui::MouseWheelUnit::Page => delta.y * 3.0,
                },
                _ => 0.0,
            })
            .sum()
    })
}

/// A mouse button's input name.
fn mouse_name(button: egui::PointerButton) -> Option<&'static str> {
    match button {
        egui::PointerButton::Primary => Some("Mouse Left"),
        egui::PointerButton::Secondary => Some("Mouse Right"),
        egui::PointerButton::Middle => Some("Mouse Middle"),
        _ => None,
    }
}

/// A row along the top of the viewport's `area`, as tall as a switch, for
/// the controls in its corners: `layout` says which corner, and centres
/// words against the switches.
fn corner_row(ui: &mut egui::Ui, area: egui::Rect, layout: egui::Layout) -> egui::Ui {
    let inner = area.shrink(8.0);
    let height = size::SEGMENT_H + 2.0 * size::SEGMENT_WELL_PAD;
    let row = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), height));
    ui.new_child(egui::UiBuilder::new().max_rect(row).layout(layout))
}

/// The game's time as minutes, seconds and tenths: `1:05.3`.
fn game_time(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// Reads a PNG and uploads it.
fn load_picture(
    renderer: &mut Renderer,
    gpu: &egui_wgpu::RenderState,
    png: &[u8],
) -> Result<PictureId, String> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("couldn't read the picture: {e}"))?
        .to_rgba8();
    let size = [picture.width(), picture.height()];
    renderer
        .add_picture(&gpu.device, &gpu.queue, size, picture.as_raw())
        .ok_or_else(|| "the picture couldn't be uploaded".to_string())
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
