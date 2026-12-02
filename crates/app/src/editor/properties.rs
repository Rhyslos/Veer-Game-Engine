//! The Properties slot: what's picked in the level, and its settings.
//! With nothing picked, it shows the game's own settings: its resolution,
//! how many of its pixels make a unit, and how its picture fills the view.

use super::Editor;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::size;
use eframe::egui::{self, Rect, vec2};
use render::{PixelSettings, Scaling};

/// The game's least and most resolution, each way, and pixels a unit.
const RESOLUTION: (f64, f64) = (16.0, 3840.0);
const PER_UNIT: (f64, f64) = (1.0, 256.0);

/// The scaling's choices, in the dropdown's order.
const SCALINGS: [(Scaling, &str); 2] = [
    (Scaling::PixelPerfect, "Pixel-perfect"),
    (Scaling::Smooth, "Smooth"),
];

impl Editor {
    /// Draws the Properties slot over `slot`.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, slot: Rect) {
        let under = frame::column_head(ui, slot, "Properties", "The game", "");
        let head = Rect::from_min_max(slot.min, egui::pos2(slot.right(), under.top()));
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head.shrink2(vec2(size::GAP, 2.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        if fields::icon_button(&mut tools, Icon::Reset, "Put the game's settings back").clicked() {
            self.pixels = PixelSettings::default();
        }
        let room = under.shrink2(vec2(size::GAP + 2.0, size::GAP + 2.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.set_clip_rect(under);
        self.game_card(&mut inside);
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
