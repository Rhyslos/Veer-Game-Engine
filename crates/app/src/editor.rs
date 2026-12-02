//! The editor: the tab bar along the top, as the earlier engine's (File,
//! whose menu holds what's done with the project and the program, then
//! the tabs), and the viewport under it: the world
//! drawn by the `render` crate into a picture the window shows, with a
//! crowd of test sprites, the lower ones standing in front, hopping on
//! the game's clock while it plays, and a lime one steered with the
//! game's Move and Jump actions, carrying a little one on its head that
//! moves, leans and turns round with it.

use crate::gamepad::Gamepads;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu, wgpu};
use game::Clock;
use game::input::{Actions, Devices, Frame, PAD_BUTTONS};
use game::world::{EntityId, Transform, World};
use render::{Camera, PictureId, PixelSettings, Renderer, Scaling, Sprite, Target};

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
    sprites: Vec<Sprite>,
    /// Where each test slime stands when it isn't hopping.
    homes: Vec<[f32; 2]>,
    /// The game's clock: it runs while playing, and the slimes hop on it.
    clock: Clock,
    /// The keyboard, mouse and gamepad, fed while the game plays.
    devices: Devices,
    gamepads: Gamepads,
    actions: Actions,
    /// The lime slime the game's actions steer.
    player: Player,
    /// The game's entities: the lime slime and the little one riding it,
    /// each with the sprite that shows it.
    world: World,
    shown_entities: Vec<(EntityId, usize)>,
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
        let picture = load_picture(&mut renderer, gpu, TEST_SPRITE)?;
        let mut sprites = crowd(picture);
        let homes = sprites.iter().map(|sprite| sprite.position).collect();
        let player = Player::default();
        let mut world = World::default();
        let lime = world.spawn("Slime", Transform::at(player.ground));
        let rider = world.spawn_child(
            lime,
            "Rider",
            Transform {
                scale: 0.5,
                ..Transform::at([0.1, 0.75])
            },
        );
        let mut shown_entities = Vec::new();
        for entity in [lime, rider] {
            shown_entities.push((entity, sprites.len()));
            sprites.push(Sprite {
                tint: [1.0, 1.0, 0.4, 1.0],
                ..Sprite::new(picture, player.ground)
            });
        }
        let mut editor = Self {
            renderer,
            homes,
            sprites,
            clock: Clock::default(),
            devices: Devices::default(),
            gamepads: Gamepads::default(),
            actions: Actions::default(),
            player,
            world,
            shown_entities,
            camera: Camera::default(),
            pixels: PixelSettings::default(),
            scrolled: 0.0,
            shown: None,
        };
        editor.show_entities();
        Ok(editor)
    }

    /// Draws the editor; what the person asked the window to do.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Asked {
        let mut asked = Asked::Nothing;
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
                file_menu(&file, &mut asked);
                widgets::tab(&mut strip, "Home", true);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colour::VIEWPORT))
            .show(ui, |ui| self.viewport(ui, gpu));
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
        let camera = match self.pixels.scaling {
            Scaling::PixelPerfect => self.camera.snapped(),
            Scaling::Smooth => self.camera,
        };
        self.renderer.draw(
            &gpu.device,
            &gpu.queue,
            &shown.target,
            &camera,
            &self.sprites,
            BACKGROUND,
        );
        egui::Image::new((shown.texture, picture.size())).paint_at(ui, picture);
        self.scaling_switch(ui, area);
        self.play_switch(ui, area);
    }

    /// Moves the game's clock on by the time since the last frame, and
    /// runs the ticks it gives. Each tick, every slime hops a little.
    fn run(&mut self, ui: &egui::Ui) {
        let real = ui.input(|i| i.unstable_dt);
        self.feed(ui);
        let ticks = self.clock.advance(f64::from(real));
        for _ in 0..ticks {
            let frame = self.devices.sample(&self.actions);
            self.player.tick(&frame, self.clock.delta() as f32);
        }
        if ticks > 0 {
            let time = self.clock.time();
            for (n, (sprite, home)) in self.sprites.iter_mut().zip(&self.homes).enumerate() {
                sprite.position = [home[0], home[1] + hop(time, n as u32)];
            }
            self.show_entities();
        }
        if !self.clock.paused {
            ui.ctx().request_repaint();
        }
    }

    /// Puts the lime slime where the player is, then each entity's sprite
    /// where the world sees it: the little one rides along, leaning and
    /// turning round with it.
    fn show_entities(&mut self) {
        let Some(&(lime, _)) = self.shown_entities.first() else {
            return;
        };
        if let Some(entity) = self.world.get_mut(lime) {
            entity.local = Transform {
                position: self.player.feet(),
                rotation: self.player.lean,
                scale: 1.0,
                flip_x: self.player.facing.is_some_and(|way| way < 0.0),
            };
        }
        for (order, &(entity, index)) in self.shown_entities.iter().enumerate() {
            let (Some(seen), Some(sprite)) = (
                self.world.world_transform(entity),
                self.sprites.get_mut(index),
            ) else {
                continue;
            };
            sprite.position = seen.position;
            sprite.rotation = seen.rotation;
            sprite.scale = seen.scale;
            sprite.flip_x = seen.flip_x;
            // Sorted by where the lime slime stands, each child just in
            // front of its parent.
            sprite.depth = -self.player.ground[1] + order as f32 * 0.001;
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

    /// Moves and zooms the camera from the mouse over `area`. `picture` is
    /// where the game's picture is drawn, `scale` how many points a game
    /// pixel takes there.
    fn steer(&mut self, ui: &egui::Ui, area: egui::Rect, picture: egui::Rect, scale: f32) {
        let response = ui.interact(area, ui.id().with("viewport"), egui::Sense::drag());
        let scale = scale.max(f32::EPSILON);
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

/// The File menu, opened by its tab: opening and saving (greyed out until
/// projects and levels exist), going back to the launcher, and quitting.
fn file_menu(tab: &egui::Response, asked: &mut Asked) {
    egui::Popup::menu(tab).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        ui.add_enabled_ui(false, |ui| {
            widgets::menu_row(ui, "Open…", "Ctrl + O")
                .on_disabled_hover_text("Comes with projects");
            widgets::menu_row(ui, "Save", "Ctrl + S").on_disabled_hover_text("Comes with levels");
        });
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

/// How fast the lime slime walks, in units a second.
const WALK: f32 = 4.0;
/// How fast it leaves the ground when it jumps, in units a second.
const JUMP: f32 = 7.0;
/// How fast it falls back, in units a second, each second.
const FALL: f32 = 28.0;
/// How far it leans into its walk, in radians.
const LEAN: f32 = 0.2;

/// The lime slime: where it stands, and how high it is off the ground.
#[derive(Debug, Clone, PartialEq)]
struct Player {
    /// The spot on the ground under it.
    ground: [f32; 2],
    /// How high off the ground it is, and how fast that's changing.
    height: f32,
    rising: f32,
    /// Which way it last walked across: below 0 left, above 0 right.
    facing: Option<f32>,
    /// How far it's leaning into its walk, in radians, anticlockwise.
    lean: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            ground: [0.0, -0.5],
            height: 0.0,
            rising: 0.0,
            facing: None,
            lean: 0.0,
        }
    }
}

impl Player {
    /// One tick `dt` seconds long: walks by Move, jumps on Jump.
    fn tick(&mut self, frame: &Frame, dt: f32) {
        let [x, y] = frame.get("Move").axis;
        self.ground = [
            self.ground[0] + x * WALK * dt,
            self.ground[1] + y * WALK * dt,
        ];
        if x != 0.0 {
            self.facing = Some(x);
        }
        // Leans forward, the way it walks: clockwise going right.
        let wanted = -x * LEAN;
        self.lean += (wanted - self.lean) * (12.0 * dt).min(1.0);
        if frame.get("Jump").pressed && self.height == 0.0 {
            self.rising = JUMP;
        }
        self.rising -= FALL * dt;
        self.height += self.rising * dt;
        if self.height <= 0.0 {
            self.height = 0.0;
            self.rising = 0.0;
        }
    }

    /// Where its feet are drawn: over its spot, as high as it is.
    fn feet(&self) -> [f32; 2] {
        [self.ground[0], self.ground[1] + self.height]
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

/// How high slime `n` is off the ground, in units, at game time `time`:
/// a hop every second or so, each slime at its own moment.
fn hop(time: f64, n: u32) -> f32 {
    let phase = f64::from(scatter(n, 4));
    let rate = 0.8 + 0.4 * f64::from(scatter(n, 5));
    let along = (time * rate + phase).fract();
    // In the air for the first third of each hop, resting the rest.
    let air = along * 3.0;
    if air >= 1.0 {
        return 0.0;
    }
    (0.4 * (air * std::f64::consts::PI).sin()) as f32
}

/// How many slimes stand in the test crowd.
const CROWD: u32 = 150;

/// A crowd of slimes scattered over the game's picture (20 by 11 units at
/// 320 by 180 pixels, 16 to a unit), some facing left, some a
/// shade darker, all overlapping, so the ones lower down stand in front.
/// The same crowd every time: each slime's place comes from its number.
fn crowd(picture: PictureId) -> Vec<Sprite> {
    (0..CROWD)
        .map(|n| {
            let a = scatter(n, 1);
            let b = scatter(n, 2);
            let shade = 0.75 + 0.25 * scatter(n, 3);
            Sprite {
                flip_x: n % 3 == 0,
                // Sorted by where it stands, so it stays put in the crowd
                // while it hops.
                depth: -((b - 0.5) * 10.0 - 0.5),
                tint: [shade, shade, shade, 1.0],
                ..Sprite::new(picture, [(a - 0.5) * 18.0, (b - 0.5) * 10.0 - 0.5])
            }
        })
        .collect()
}

/// A number from 0 to 1 that looks random but is always the same for the
/// same `n` and `salt`.
fn scatter(n: u32, salt: u32) -> f32 {
    let mut x = n
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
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
