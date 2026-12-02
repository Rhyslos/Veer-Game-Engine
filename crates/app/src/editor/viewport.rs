//! The viewport: the level drawn by the `render` crate at the game's own
//! resolution, then scaled into the view pixel-perfect or smooth. Dragging
//! with the middle or right button moves the camera, the wheel zooms
//! towards the pointer, and a left click adds a slime. While the game
//! plays, the keys, mouse and gamepad are handed to it.

use super::{BACKGROUND, Editor, Shown};
use crate::scene;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu, wgpu};
use game::input::PAD_BUTTONS;
use render::{Camera, Scaling, Target};

impl Editor {
    /// Draws the game at its own resolution, then shows that picture
    /// scaled into the viewport as the pixel settings say, with bars
    /// round it, and the scaling's switch in the corner. Dragging with the
    /// middle or right button moves the camera; the wheel zooms towards
    /// the pointer.
    pub(super) fn viewport(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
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
        self.game_clock(ui, area);
    }

    /// The camera the game is drawn through: on whole pixels when
    /// pixel-perfect.
    pub(super) fn seen_through(&self) -> Camera {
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

    /// The game's time in the viewport's top-left corner.
    fn game_clock(&self, ui: &mut egui::Ui, area: egui::Rect) {
        let mut place = corner_row(ui, area, egui::Layout::left_to_right(egui::Align::Center));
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
pub(super) fn game_time(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}
