//! The Properties slot: the settings of what's picked, as cards. For an
//! entity: its name and parent in the header, then Transform (place, turn,
//! size, mirrored) and Look (its picture and tint, or a button to give it
//! one). A change is one undo step, kept when the field lets go: a drag
//! across a number is one step, not one a frame. With nothing picked, it
//! shows the game's own settings: its resolution, how many of its pixels
//! make a unit, and how its picture fills the view.

use super::Editor;
use crate::scene;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Response, vec2};
use game::history::History;
use game::world::{EntityId, Look, World};
use render::{PixelSettings, Scaling};

/// The game's least and most resolution, each way, and pixels a unit.
const RESOLUTION: (f64, f64) = (16.0, 3840.0);
const PER_UNIT: (f64, f64) = (1.0, 256.0);

/// The scaling's choices, in the dropdown's order.
const SCALINGS: [(Scaling, &str); 2] = [
    (Scaling::PixelPerfect, "Pixel-perfect"),
    (Scaling::Smooth, "Smooth"),
];

/// A change made in Properties and not yet an undo step: its name, kept
/// until the field that made it lets go.
#[derive(Debug, Default)]
pub(super) struct Pending {
    pub(super) step: Option<String>,
}

impl Pending {
    /// Notes `response`'s change, named `step`; whether its field still
    /// holds on (being dragged or typed in).
    fn note(&mut self, response: &Response, step: impl FnOnce() -> String) -> bool {
        if response.changed() {
            self.step = Some(step());
        }
        response.dragged() || response.has_focus()
    }
}

impl Editor {
    /// Draws the Properties slot over `slot`.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, slot: Rect) {
        let picked = self.selection.ids().first().copied();
        let name = picked
            .and_then(|id| self.world.get(id))
            .map(|e| e.name.clone());
        let quiet = match (&name, self.selection.ids().len()) {
            (Some(_), 1) => String::new(),
            (Some(_), n) => format!("the first of {n} picked"),
            (None, _) => "The game".to_string(),
        };
        let under = frame::column_head(ui, slot, "Properties", &quiet, "");
        let room = under.shrink2(vec2(size::GAP + 2.0, size::GAP + 2.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.set_clip_rect(under);
        match picked {
            Some(id) if self.world.get(id).is_some() => {
                egui::ScrollArea::vertical()
                    .id_salt("properties")
                    .auto_shrink([false, false])
                    .show(&mut inside, |ui| {
                        if self.play.running() {
                            ui.disable();
                        }
                        let pictures = self.picture_choices();
                        let key = self
                            .world
                            .get(id)
                            .and_then(|e| e.look.as_ref())
                            .map(|l| l.picture.clone())
                            .unwrap_or_default();
                        let pieces: Vec<String> = self
                            .pieces_of(&key)
                            .iter()
                            .map(|p| p.name.clone())
                            .collect();
                        let kept = entity_cards(
                            ui,
                            &mut self.world,
                            &mut self.history,
                            &mut self.pending,
                            id,
                            &Choices {
                                pictures: &pictures,
                                pieces: &pieces,
                            },
                        );
                        if self.pending.step.is_some() || kept.is_some() {
                            self.follow_player();
                        }
                        if kept.is_some() {
                            self.message = kept;
                        }
                        self.tile_map_card(ui, id);
                    });
            }
            _ => {
                let head = Rect::from_min_max(slot.min, egui::pos2(slot.right(), under.top()));
                let mut tools = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(head.shrink2(vec2(size::GAP, 2.0)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if fields::icon_button(&mut tools, Icon::Reset, "Put the game's settings back")
                    .clicked()
                {
                    self.pixels = PixelSettings::default();
                }
                self.game_card(&mut inside);
            }
        }
    }

    /// The game's settings, as a card.
    fn game_card(&mut self, ui: &mut egui::Ui) {
        let pixels = &mut self.pixels;
        fields::card(ui, "The game", |ui| {
            fields::row(ui, "Resolution", |ui| {
                let width = fields::share_of(ui, 2);
                let whole = Number::whole(RESOLUTION.0, RESOLUTION.1).unit(" px");
                fields::number_box(
                    ui,
                    "Width",
                    &mut pixels.resolution[0],
                    &whole.clone().on(Axis::W),
                    width,
                );
                fields::number_box(
                    ui,
                    "Height",
                    &mut pixels.resolution[1],
                    &whole.on(Axis::H),
                    width,
                );
            });
            fields::row(ui, "Pixels a unit", |ui| {
                let number = Number::whole(PER_UNIT.0, PER_UNIT.1).unit(" px");
                fields::number_box(
                    ui,
                    "Pixels a unit",
                    &mut pixels.per_unit,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::row(ui, "Scaling", |ui| {
                let mut chosen = SCALINGS
                    .iter()
                    .position(|(s, _)| *s == pixels.scaling)
                    .unwrap_or(0);
                let names = SCALINGS.map(|(_, name)| name);
                if fields::dropdown(ui, "Scaling", &mut chosen, &names, f32::INFINITY)
                    && let Some((scaling, _)) = SCALINGS.get(chosen)
                {
                    pixels.scaling = *scaling;
                }
            });
        });
    }
}

/// An entity's cards: Transform and Look. Keeps a change as an undo step
/// once its field lets go; the step's name, when one is kept.
pub(super) fn entity_cards(
    ui: &mut egui::Ui,
    world: &mut World,
    history: &mut History,
    pending: &mut Pending,
    id: EntityId,
    choices: &Choices<'_>,
) -> Option<String> {
    let pictures = choices.pictures;
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let parent = entity
        .parent()
        .and_then(|p| world.get(p))
        .map(|p| p.name.clone());
    let mut local = entity.local;
    let mut look = entity.look.clone();
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");

    ui.spacing_mut().item_spacing.y = size::CARD_GAP;
    ui.horizontal(|ui| {
        widgets::label(ui, &name, text::card_name(), colour::TEXT_EMPHASIS);
        if let Some(parent) = &parent {
            widgets::label(ui, &format!("in {parent}"), text::row(), colour::TEXT_META);
        }
    });
    fields::card(ui, "Transform", |ui| {
        fields::row(ui, "Position", |ui| {
            let width = fields::share_of(ui, 2);
            for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                let number = Number::default().on(axis);
                let r =
                    fields::number_box(ui, axis_name(axis), &mut local.position[n], &number, width);
                holding |= pending.note(&r, || whose("position"));
            }
        });
        fields::row(ui, "Rotation", |ui| {
            let mut degrees = local.rotation.to_degrees();
            let number = Number {
                speed: 1.0,
                decimals: 1,
                ..Number::default()
            }
            .unit("°");
            let r = fields::number_box(ui, "Rotation", &mut degrees, &number, f32::INFINITY);
            if r.changed() {
                local.rotation = degrees.to_radians();
            }
            holding |= pending.note(&r, || whose("rotation"));
        });
        fields::row(ui, "Scale", |ui| {
            let number = Number {
                speed: 0.01,
                range: 0.01..=100.0,
                ..Number::default()
            };
            let r = fields::number_box(ui, "Scale", &mut local.scale, &number, f32::INFINITY);
            holding |= pending.note(&r, || whose("scale"));
        });
        fields::row(ui, "Mirrored", |ui| {
            let r = fields::checkbox(ui, "Mirrored", &mut local.flip_x);
            pending.note(&r, || whose("mirroring"));
        });
    });
    match &mut look {
        Some(shown) => {
            let mut removed = false;
            fields::card(ui, "Look", |ui| {
                fields::row(ui, "Picture", |ui| {
                    let (names, known) = picture_names(pictures, &shown.picture);
                    let mut chosen = known.unwrap_or(0);
                    if fields::dropdown(ui, "Picture", &mut chosen, &names, f32::INFINITY)
                        && let Some(key) = picture_key(pictures, known, chosen)
                    {
                        shown.picture = key;
                        shown.piece = None;
                        pending.step = Some(whose("picture"));
                    }
                });
                if !choices.pieces.is_empty() || shown.piece.is_some() {
                    fields::row(ui, "Piece", |ui| {
                        let (names, now) = piece_names(choices.pieces, shown.piece.as_deref());
                        let mut chosen = now;
                        if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                            && let Some(piece) =
                                chosen_piece(choices.pieces, shown.piece.as_deref(), chosen)
                        {
                            shown.piece = piece;
                            pending.step = Some(whose("piece"));
                        }
                    });
                }
                fields::row(ui, "Tint", |ui| {
                    let (changed, open) = fields::colour_box(ui, "Tint", &mut shown.tint);
                    if changed {
                        pending.step = Some(whose("tint"));
                    }
                    holding |= open;
                });
                ui.add_space(size::ROW_GAP);
                if widgets::plain(ui, "Remove the look").clicked() {
                    removed = true;
                }
            });
            if removed {
                look = None;
                pending.step = Some(format!("Remove {name}'s look"));
            }
        }
        None => {
            if widgets::plain(ui, "Add a look").clicked() {
                look = Some(Look::new(scene::SLIME));
                pending.step = Some(format!("Give {name} a look"));
            }
        }
    }
    if let Some(entity) = world.get_mut(id) {
        entity.local = local;
        entity.look = look;
    }
    if holding {
        return None;
    }
    let step = pending.step.take()?;
    history.commit(world, &step);
    Some(step)
}

/// What a look's dropdowns offer: the pictures, as their key and name, and
/// the pieces the look's picture is cut into, by name.
pub(super) struct Choices<'a> {
    pub(super) pictures: &'a [(String, String)],
    pub(super) pieces: &'a [String],
}

/// The names a look's piece dropdown shows, and which is chosen now:
/// "Whole picture", then the pieces, after "A missing piece" when the look
/// names a piece that's gone.
pub(super) fn piece_names<'a>(pieces: &'a [String], now: Option<&str>) -> (Vec<&'a str>, usize) {
    let mut names: Vec<&str> = vec!["Whole picture"];
    names.extend(pieces.iter().map(String::as_str));
    match now {
        None => (names, 0),
        Some(name) => match pieces.iter().position(|p| p == name) {
            Some(n) => (names, n + 1),
            None => {
                names.insert(0, "A missing piece");
                (names, 0)
            }
        },
    }
}

/// The piece chosen as row `chosen` of [`piece_names`]'s list: `Some(None)`
/// for the whole picture, `Some(Some(name))` for a piece, and `None` for
/// the missing one (nothing to change to).
pub(super) fn chosen_piece(
    pieces: &[String],
    now: Option<&str>,
    chosen: usize,
) -> Option<Option<String>> {
    let missing = now.is_some_and(|name| !pieces.iter().any(|p| p == name));
    let row = if missing {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    match row {
        0 => Some(None),
        n => pieces.get(n - 1).map(|p| Some(p.clone())),
    }
}

/// The names a look's picture dropdown shows, and which is chosen now:
/// the pictures' names, after "A missing picture" when the look's key is
/// none of theirs.
pub(super) fn picture_names<'a>(
    pictures: &'a [(String, String)],
    key: &str,
) -> (Vec<&'a str>, Option<usize>) {
    let mut names: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
    match pictures.iter().position(|(k, _)| k == key) {
        Some(n) => (names, Some(n)),
        None => {
            names.insert(0, "A missing picture");
            (names, None)
        }
    }
}

/// The key of the picture chosen as row `chosen` of [`picture_names`]'s
/// list; none for the missing one.
pub(super) fn picture_key(
    pictures: &[(String, String)],
    known: Option<usize>,
    chosen: usize,
) -> Option<String> {
    let n = if known.is_some() {
        chosen
    } else {
        chosen.checked_sub(1)?
    };
    pictures.get(n).map(|(key, _)| key.clone())
}

/// An axis's name, for screen readers and tests.
fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::X | Axis::W => "Across",
        Axis::Y | Axis::H => "Up",
    }
}

#[cfg(test)]
#[path = "properties_tests.rs"]
mod tests;
