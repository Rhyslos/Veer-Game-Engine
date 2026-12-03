//! The viewport: the level drawn by the `render` crate at the game's own
//! resolution, then scaled into the view pixel-perfect or smooth. Dragging
//! with the middle or right button moves the camera and the wheel zooms
//! towards the pointer. A left click picks a sprite, a left drag moves
//! what's picked or draws a box that picks. While the game plays, the
//! keys, mouse and gamepad are handed to it.

use super::selection::{self, Quad};
use super::transform_tools::Tool;
use super::{BACKGROUND, Drag, Editor, Shown};
use crate::scene;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu, wgpu};
use game::input::PAD_BUTTONS;
use game::world::EntityId;
use render::{Camera, Scaling, Target};

/// Where the game's picture is in the window, and how to go between its
/// points and the world's.
pub(super) struct View {
    /// The picture's place in the window.
    pub(super) picture: egui::Rect,
    /// How many points a game pixel takes.
    scale: f32,
    /// The camera it's drawn through.
    camera: Camera,
    /// The game's resolution.
    size: [u32; 2],
}

impl View {
    /// The world point under a window point.
    pub(super) fn world_at(&self, at: egui::Pos2) -> [f32; 2] {
        let pixel = (at - self.picture.min) / self.scale;
        self.camera.to_world([pixel.x, pixel.y], self.size)
    }

    /// The box of the world the picture shows, in units.
    pub(super) fn seen(&self) -> scene::Seen {
        let [w, h] = self.size.map(|n| n as f32);
        let [left, top] = self.camera.to_world([0.0, 0.0], self.size);
        let [right, bottom] = self.camera.to_world([w, h], self.size);
        [[left, bottom], [right, top]]
    }

    /// The window point over a world point.
    pub(super) fn screen_of(&self, world: [f32; 2]) -> egui::Pos2 {
        let [x, y] = self.camera.to_pixel(world, self.size);
        self.picture.min + egui::vec2(x, y) * self.scale
    }
}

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
        // Zoomed out, the picture is drawn finer than the game's pixels,
        // as fine as the screen shows it: things then get smaller rather
        // than losing rows of their pixels. At 1× and closer it's drawn at
        // the game's own resolution, exactly as the game looks.
        let detail = detail(self.camera.zoom, fit.scale);
        let [w, h] = self.pixels.resolution;
        let size = [w * detail, h * detail];
        self.camera.pixels_per_unit = self.pixels.per_unit * detail as f32;
        self.run(ui);
        let view = View {
            picture,
            scale: (fit.scale / detail as f32 / per_point).max(f32::EPSILON),
            camera: self.seen_through(),
            size,
        };
        self.load_pictures(gpu);
        let slime = self.slime;
        let seen = view.seen();
        let found = self.seen_in(seen);
        let pictures = &self.pictures;
        let shown = scene::sprites(
            &self.world,
            self.clock.time(),
            self.pixels.per_unit,
            Some((seen, &found)),
            slime,
            |key: &str, piece: Option<&str>| {
                let picture = pictures.get(key).and_then(|(picture, _)| *picture)?;
                let part = match piece {
                    None => None,
                    Some(name) => Some(
                        self.pieces_of(key)
                            .iter()
                            .find(|p| p.name == name)
                            .map(crate::library::Piece::rect)?,
                    ),
                };
                Some((picture, part))
            },
            |key: &str| self.clips_of(key),
        );
        let per_unit = self.pixels.per_unit;
        let markers = self.markers(&view, &found);
        let mut shapes = selection::in_drawing_order(
            shown
                .iter()
                .filter_map(|(id, sprite)| {
                    let whole = self.renderer.picture_size(sprite.picture)?;
                    let [_, _, w, h] = render::shown_part(sprite.part, whole);
                    Some((*id, *sprite, selection::quad(sprite, [w, h], per_unit)))
                })
                .collect(),
        );
        shapes.extend(markers.iter().map(|(id, quad, _)| (*id, *quad)));
        self.steer(ui, area, &view, &shapes);
        self.shapes.clone_from(&shapes);
        let filter = match self.pixels.scaling {
            Scaling::PixelPerfect => wgpu::FilterMode::Nearest,
            Scaling::Smooth => wgpu::FilterMode::Linear,
        };
        self.prepare(gpu, size, filter);
        let Some(target) = &self.shown else {
            return;
        };
        let sprites: Vec<_> = shown.into_iter().map(|(_, sprite)| sprite).collect();
        self.renderer.draw(
            &gpu.device,
            &gpu.queue,
            &target.target,
            &self.seen_through(),
            &sprites,
            BACKGROUND,
        );
        let texture = target.texture;
        egui::Image::new((texture, picture.size())).paint_at(ui, picture);
        draw_markers(ui, &markers);
        self.outlines(ui, &view, &shapes);
        self.draw_gizmo(ui, &view, &shapes);
        self.paint_outline(ui, &view);
        self.scaling_switch(ui, area);
        self.game_clock(ui, area);
        self.tool_bar(ui, area);
    }

    /// The entities seen within `seen`, found through the level's grid of
    /// what's where, each with the box its look and tile map take.
    fn seen_in(&mut self, seen: scene::Seen) -> Vec<EntityId> {
        let (pictures, renderer, library) = (&self.pictures, &self.renderer, &self.library);
        let clips_files = &self.clips_files;
        let per_unit = self.pixels.per_unit;
        let placeholder = renderer.picture_size(self.slime).unwrap_or([1, 1]);
        let size_of = |key: &str, piece: Option<&str>| {
            let picture = pictures.get(key)?.0?;
            let whole = renderer.picture_size(picture)?;
            let part = match piece {
                None => None,
                Some(name) => {
                    let id = crate::library::AssetId::parse(key)?;
                    let pieces = library.as_ref()?.pieces_of(&id);
                    Some(pieces.iter().find(|p| p.name == name)?.rect())
                }
            };
            let [_, _, w, h] = render::shown_part(part, whole);
            Some([w, h])
        };
        let clips_of = |key: &str| clips_files.get(key)?.0.as_ref();
        self.world.seen_in(
            scene::looked_for(seen),
            self.sights_stamp,
            |_, entity, placed| {
                scene::area_of(entity, placed, per_unit, size_of, placeholder, clips_of)
            },
        )
    }

    /// The markers for the entities seen with nothing to see: each with
    /// its box for picking, the same size on screen at any zoom, and
    /// where it's drawn.
    fn markers(&self, view: &View, found: &[EntityId]) -> Vec<(EntityId, Quad, egui::Pos2)> {
        let [a, b] = [
            view.world_at(egui::pos2(0.0, 0.0)),
            view.world_at(egui::pos2(1.0, 0.0)),
        ];
        let per_point = (b[0] - a[0]).abs().max(f32::EPSILON);
        let reach = size::MARKER / 2.0 * per_point;
        found
            .iter()
            .filter(|id| self.world.get(**id).is_some_and(scene::is_empty))
            .filter_map(|id| {
                let [x, y] = self.world.world_transform(*id)?.position;
                let quad = [
                    [x - reach, y - reach],
                    [x + reach, y - reach],
                    [x + reach, y + reach],
                    [x - reach, y + reach],
                ];
                Some((*id, quad, view.screen_of([x, y])))
            })
            .collect()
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
    /// runs the ticks it gives: game code runs once each.
    fn run(&mut self, ui: &egui::Ui) {
        let real = ui.input(|i| i.unstable_dt);
        self.feed(ui);
        let ticks = if self.running() {
            self.clock.advance(f64::from(real))
        } else {
            0
        };
        self.run_ticks(ticks);
        if self.running() && !self.clock.paused {
            ui.ctx().request_repaint();
        }
    }

    /// Hands the game the keys, mouse buttons and gamepad while it plays
    /// and the window has focus; otherwise lets everything go, so no key
    /// stays stuck down.
    fn feed(&mut self, ui: &egui::Ui) {
        let (events, focused) = ui.input(|i| (i.events.clone(), i.focused));
        if !self.running() || self.clock.paused || !focused {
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
            text::mono(),
            colour::TEXT_META,
        );
    }

    /// The mouse over `area`: a left click picks what's under it (with
    /// Ctrl, adds or takes it away), a left drag on a sprite moves what's
    /// picked and on nothing draws a box that picks what's wholly inside
    /// it; dragging with the middle or right button moves the camera, and
    /// the wheel zooms towards the pointer. `shapes` are the sprites'
    /// outlines, back to front.
    fn steer(&mut self, ui: &egui::Ui, area: egui::Rect, view: &View, shapes: &[(EntityId, Quad)]) {
        let response = ui.interact(
            area,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );
        let ctrl = ui.input(|i| i.modifiers.command);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let painting = self.paint_in_view(ui, &response, view);
        if !painting {
            self.pick_and_move(ui, &response, view, shapes, ctrl, pointer);
        }
        // What a click would pick, while the mouse rests over the picture
        // and nothing is being dragged or painted.
        let busy = painting || response.dragged() || ui.input(|i| i.pointer.any_down());
        self.hovered = pointer
            .filter(|at| !busy && response.hovered() && view.picture.contains(*at))
            .and_then(|at| selection::pick(shapes, view.world_at(at)));
        self.pan_and_zoom(ui, &response, view, pointer, painting);
    }

    /// A left click picks, a left drag moves or draws a box that picks.
    fn pick_and_move(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
        ctrl: bool,
        pointer: Option<egui::Pos2>,
    ) {
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            let hit = view
                .picture
                .contains(at)
                .then(|| selection::pick(shapes, view.world_at(at)))
                .flatten();
            self.selection.click(hit, ctrl);
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            let from = view.world_at(origin);
            let hit = view
                .picture
                .contains(origin)
                .then(|| selection::pick(shapes, from))
                .flatten();
            // A tool's handle first; then, unless only picking, what's
            // under the pointer moves; otherwise a box.
            let on_handle = self.start_on_handle(view, shapes, origin);
            self.dragging = Some(match (on_handle, hit) {
                (Some(drag), _) => drag,
                (None, Some(id)) if self.tool != Tool::Select => {
                    if !self.selection.has(id) {
                        self.selection.click(Some(id), ctrl);
                    }
                    Drag::Moving {
                        from,
                        starts: selection::starts(&self.world, self.selection.ids()),
                        axis: None,
                    }
                }
                _ => Drag::Boxing { from, ctrl },
            });
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(now) = pointer
        {
            self.turn_or_size(now, ctrl);
        }
        match (&self.dragging, pointer) {
            (Some(Drag::Moving { from, starts, axis }), Some(now))
                if response.dragged_by(egui::PointerButton::Primary) =>
            {
                let to = view.world_at(now);
                let mut by = [to[0] - from[0], to[1] - from[1]];
                if let Some(axis) = axis {
                    by[1 - axis] = 0.0;
                }
                let pixel = (self.pixels.scaling == Scaling::PixelPerfect)
                    .then(|| 1.0 / self.pixels.per_unit.max(f32::EPSILON));
                selection::move_from(&mut self.world, starts, by, pixel);
            }
            _ => {}
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            match self.dragging.take() {
                Some(Drag::Moving { starts, .. }) => {
                    let moved: Vec<EntityId> = starts.iter().map(|(id, _)| *id).collect();
                    let changed = starts.iter().any(|(id, start)| {
                        self.world
                            .get(*id)
                            .is_some_and(|e| e.local.position != *start)
                    });
                    if changed {
                        let name = selection::step_name(&self.world, "Move", &moved);
                        self.commit(&name);
                    }
                }
                Some(Drag::Turning { starts, .. }) => {
                    let ids: Vec<EntityId> = starts.iter().map(|s| s.id).collect();
                    let changed = starts.iter().any(|s| {
                        self.world
                            .get(s.id)
                            .is_some_and(|e| e.local.rotation != s.rotation)
                    });
                    if changed {
                        let name = selection::step_name(&self.world, "Turn", &ids);
                        self.commit(&name);
                    }
                }
                Some(Drag::Sizing { starts, .. }) => {
                    let ids: Vec<EntityId> = starts.iter().map(|s| s.id).collect();
                    let changed = starts.iter().any(|s| {
                        self.world
                            .get(s.id)
                            .is_some_and(|e| e.local.scale != s.scale)
                    });
                    if changed {
                        let name = selection::step_name(&self.world, "Resize", &ids);
                        self.commit(&name);
                    }
                }
                Some(Drag::Boxing { from, ctrl }) => {
                    if let Some(now) = pointer {
                        let found = selection::inside_box(shapes, from, view.world_at(now));
                        if ctrl {
                            for id in found {
                                self.selection.add(id);
                            }
                        } else {
                            self.selection.set(found);
                        }
                    }
                }
                None => {}
            }
        }
        if let (Some(Drag::Boxing { from, .. }), Some(now)) = (&self.dragging, pointer) {
            let rect = egui::Rect::from_two_pos(view.screen_of(*from), now);
            ui.painter().rect(
                rect,
                0.0,
                crate::ui::theme::mix(colour::ACCENT, colour::VIEWPORT, 0.16),
                egui::Stroke::new(size::LINE, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        if response.hovered()
            && ui.input(|i| i.pointer.any_released())
            && let Some(dragged) =
                egui::DragAndDrop::take_payload::<super::library_panel::Dragged>(ui.ctx())
            && let Some(at) = pointer
            && view.picture.contains(at)
        {
            let mut place = view.world_at(at);
            if self.pixels.scaling == Scaling::PixelPerfect {
                let pixel = 1.0 / self.pixels.per_unit.max(f32::EPSILON);
                place = place.map(|v| (v / pixel).round() * pixel);
            }
            match dragged.kind {
                crate::library::Kind::TileMap => self.place_tile_map(&dragged, place),
                crate::library::Kind::Picture => self.place_picture(&dragged, place),
                // Levels, clips and folders aren't placed in a level.
                _ => {}
            }
        }
    }

    /// Dragging with the middle button (or the right, unless painting,
    /// where it empties cells) moves the camera; the wheel zooms towards
    /// the pointer. A picture dropped from the Library is placed.
    fn pan_and_zoom(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        pointer: Option<egui::Pos2>,
        painting: bool,
    ) {
        let held = response.dragged_by(egui::PointerButton::Middle)
            || (!painting && response.dragged_by(egui::PointerButton::Secondary));
        if held {
            let by = response.drag_delta() / view.scale;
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
        let pointer = pointer.unwrap_or(view.picture.center());
        let at = (pointer - view.picture.min) / view.scale;
        self.camera.zoom_at(steps as i32, [at.x, at.y], view.size);
    }

    /// The picked sprites' outlines, in the accent.
    fn outlines(&self, ui: &egui::Ui, view: &View, shapes: &[(EntityId, Quad)]) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in self.selection.ids() {
            if self.world.get(*id).is_some_and(|e| e.tiles.is_some()) {
                self.map_outline(ui, view, *id);
            }
        }
        for (id, quad) in shapes {
            let map = self.world.get(*id).is_some_and(|e| e.tiles.is_some());
            let picked = self.selection.has(*id);
            let hovered = self.hovered == Some(*id);
            if !(picked || hovered) || map {
                continue;
            }
            let points: Vec<egui::Pos2> = quad.iter().map(|p| view.screen_of(*p)).collect();
            let stroke = if picked {
                egui::Stroke::new(1.5, colour::ACCENT)
            } else {
                egui::Stroke::new(1.0, colour::HOVER_OUTLINE)
            };
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        self.collider_outlines(&painter, view);
    }

    /// The box colliders of what's picked, outlined: upright, as they
    /// block, the top edge of a one-way one drawn heavier, the side it
    /// blocks from. A tile map's collider is its cells, outlined already.
    fn collider_outlines(&self, painter: &egui::Painter, view: &View) {
        for id in self.selection.ids() {
            let Some(entity) = self.world.get(*id) else {
                continue;
            };
            let Some(collider) = entity.collider else {
                continue;
            };
            let game::colliders::Shape::Box { size, offset } = collider.shape else {
                continue;
            };
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            let [[x0, y0], [x1, y1]] = game::colliders::box_area(&placed, size, offset);
            let rect = egui::Rect::from_two_pos(view.screen_of([x0, y1]), view.screen_of([x1, y0]));
            let (line, top) = if collider.one_way {
                (0.75, 2.5)
            } else {
                (1.25, 1.25)
            };
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(line, colour::COLLIDER),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [rect.left_top(), rect.right_top()],
                egui::Stroke::new(top, colour::COLLIDER),
            );
        }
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
        widgets::label(&mut place, &zoom, text::mono(), colour::TEXT_META);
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

/// How many times finer than the game's pixels the view is drawn: once at
/// zoom 1 and closer, so it looks exactly as the game does; zoomed out, as
/// many times as the screen shows each game pixel (`fit_scale`, whole), so
/// a picture shrinks with its shape kept instead of losing pixels. Never
/// more than 8 times, to bound the picture's size.
pub(super) fn detail(zoom: f32, fit_scale: f32) -> u32 {
    if zoom >= 1.0 || zoom.is_nan() || !fit_scale.is_finite() {
        return 1;
    }
    (fit_scale.floor() as u32).clamp(1, 8)
}

/// Draws each marker: the entity's three spokes, with a dark edge so it
/// shows on any picture.
fn draw_markers(ui: &egui::Ui, markers: &[(EntityId, Quad, egui::Pos2)]) {
    let painter = ui.painter();
    for (_, _, at) in markers {
        let spot = egui::Rect::from_center_size(*at, egui::vec2(size::MARKER, size::MARKER));
        for nudge in [
            egui::vec2(-1.0, 0.0),
            egui::vec2(1.0, 0.0),
            egui::vec2(0.0, -1.0),
            egui::vec2(0.0, 1.0),
        ] {
            icons::icon(painter, spot.translate(nudge), Icon::Empty, colour::APP);
        }
        icons::icon(painter, spot, Icon::Empty, colour::TEXT_PRIMARY);
    }
}

#[cfg(test)]
#[path = "viewport_tests.rs"]
mod tests;
