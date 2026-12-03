//! Grid and snapping, as Solis's: the ribbon's group (the grid's size,
//! Snap to tiles, Pixel perfect), the grid drawn over the level, and the
//! pills along the view's foot: Lock X and Y, Snap, and Grid. What's moved
//! by dragging lands on whole pixels, on the grid, or anywhere, and an
//! axis locked keeps its place.

use super::Editor;
use crate::ui::fields::{self, Number};
use crate::ui::ribbon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind, pos2};
use render::Scaling;

/// Where a moved thing lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Snap {
    /// Anywhere.
    Off,
    /// On whole game pixels.
    #[default]
    Pixels,
    /// On the grid.
    Grid,
}

impl Snap {
    /// Every choice, in the Snap pill's menu's order.
    pub(crate) const ALL: [Self; 3] = [Self::Off, Self::Pixels, Self::Grid];

    /// Its name, after "Snap:".
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Pixels => "Whole pixels",
            Self::Grid => "Grid",
        }
    }
}

/// The least and most a grid's cell may be, in game pixels.
pub(crate) const GRID_RANGE: (f64, f64) = (1.0, 512.0);

/// The grid and how moves snap.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Snapping {
    pub(crate) snap: Snap,
    /// A grid cell's side, in game pixels.
    pub(crate) grid: u32,
    /// Whether the grid is drawn.
    pub(crate) show_grid: bool,
    /// Whether moving along X and along Y is locked.
    pub(crate) lock: [bool; 2],
}

impl Default for Snapping {
    fn default() -> Self {
        Self {
            snap: Snap::Pixels,
            grid: 16,
            show_grid: false,
            lock: [false, false],
        }
    }
}

impl Snapping {
    /// The step a moved thing lands on, in world units, at `per_unit`
    /// game pixels a unit: none while snapping is off.
    pub(crate) fn step(&self, per_unit: f32) -> Option<f32> {
        let per_unit = per_unit.max(f32::EPSILON);
        match self.snap {
            Snap::Off => None,
            Snap::Pixels => Some(1.0 / per_unit),
            Snap::Grid => Some(self.grid.max(1) as f32 / per_unit),
        }
    }

    /// `by`, a move, with each locked axis kept still.
    pub(crate) fn locked(&self, mut by: [f32; 2]) -> [f32; 2] {
        for (axis, locked) in self.lock.iter().enumerate() {
            if *locked {
                by[axis] = 0.0;
            }
        }
        by
    }
}

impl Editor {
    /// The ribbon's grid and snapping group: the grid's size, Snap to
    /// tiles (moves land on the grid) and Pixel perfect (the view drawn on
    /// whole pixels).
    pub(super) fn snapping_group(&mut self, row: &mut egui::Ui) {
        let snapping = &mut self.snapping;
        let pixels = &mut self.pixels;
        ribbon::group(row, "", |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let grid = ribbon::words_row(ui, "Grid", &format!("{} px", snapping.grid))
                    .on_hover_text("The grid's cell, in game pixels: click to change it");
                egui::Popup::menu(&grid).show(|ui| {
                    ui.horizontal(|ui| {
                        widgets::label(ui, "Grid", text::row(), colour::TEXT_BODY);
                        let number = Number::whole(GRID_RANGE.0, GRID_RANGE.1).unit(" px");
                        fields::number_box(
                            ui,
                            "Grid",
                            &mut snapping.grid,
                            &number,
                            size::GRID_BOX_W,
                        );
                    });
                });
                let mut on_grid = snapping.snap == Snap::Grid;
                if ribbon::check_row(ui, "Snap to tiles", &mut on_grid).changed() {
                    snapping.snap = if on_grid { Snap::Grid } else { Snap::Pixels };
                }
                let mut whole = pixels.scaling == Scaling::PixelPerfect;
                if ribbon::check_row(ui, "Pixel perfect", &mut whole).changed() {
                    pixels.scaling = if whole {
                        Scaling::PixelPerfect
                    } else {
                        Scaling::Smooth
                    };
                }
            });
        });
    }

    /// The pills along the view's foot, at its right: Lock X Y, Snap and
    /// Grid. They never reach under the tool bar in the middle: where the
    /// room runs out, Lock goes first, then Snap.
    pub(super) fn snapping_pills(&mut self, ui: &mut egui::Ui, area: Rect, tool_bar: Rect) {
        let inset = size::OVERLAY_INSET;
        let room = Rect::from_min_max(
            pos2(
                tool_bar.right() + inset,
                area.bottom() - inset - size::PILL_H,
            ),
            pos2(area.right() - inset, area.bottom() - inset),
        );
        let grid_words = format!("Grid {} px", self.snapping.grid);
        let snap_words = format!("Snap: {}", self.snapping.snap.name());
        let widths = [
            pill_width(ui, "Lock X Y"),
            pill_width(ui, &snap_words),
            pill_width(ui, &grid_words),
        ];
        let gap = size::GAP;
        let all = widths.iter().sum::<f32>() + 2.0 * gap;
        let shown = if room.width() >= all {
            0
        } else if room.width() >= widths[1] + widths[2] + gap {
            1
        } else if room.width() >= widths[2] {
            2
        } else {
            3
        };
        let mut x = room.right();
        // Grid: shows the grid, or hides it.
        if shown <= 2 {
            let spot = Rect::from_min_max(pos2(x - widths[2], room.top()), pos2(x, room.bottom()));
            let shown = self.snapping.show_grid;
            if pill(ui, spot, &grid_words, shown, "grid pill")
                .on_hover_text(if shown {
                    "Hide the grid"
                } else {
                    "Show the grid"
                })
                .clicked()
            {
                self.snapping.show_grid = !shown;
            }
            x = spot.left() - gap;
        }
        // Snap: a menu of where moved things land.
        if shown <= 1 {
            let spot = Rect::from_min_max(pos2(x - widths[1], room.top()), pos2(x, room.bottom()));
            let response = pill(ui, spot, &snap_words, false, "snap pill")
                .on_hover_text("Where moved things land");
            egui::Popup::menu(&response).show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                for snap in Snap::ALL {
                    let mark = if snap == self.snapping.snap {
                        "✓"
                    } else {
                        ""
                    };
                    if widgets::menu_row(ui, snap.name(), mark).clicked() {
                        self.snapping.snap = snap;
                        ui.close();
                    }
                }
            });
            x = spot.left() - gap;
        }
        // Lock X Y: each letter locks its axis.
        if shown == 0 {
            let spot = Rect::from_min_max(pos2(x - widths[0], room.top()), pos2(x, room.bottom()));
            pill(ui, spot, "", false, "lock pill");
            let painter = ui.painter();
            let mut at = spot.left() + size::PILL_PAD;
            painter.text(
                pos2(at, spot.center().y),
                Align2::LEFT_CENTER,
                "Lock",
                text::small(),
                colour::TEXT_META,
            );
            at += widgets::width_of(ui, "Lock ", text::small());
            for (axis, letter, ink) in
                [(0, "X", colour::AXIS_X_TEXT), (1, "Y", colour::AXIS_Y_TEXT)]
            {
                let w = widgets::width_of(ui, letter, text::small()) + size::GAP;
                let hit = Rect::from_min_max(
                    pos2(at - size::GAP / 2.0, spot.top()),
                    pos2(at + w - size::GAP / 2.0, spot.bottom()),
                );
                let locked = self.snapping.lock[axis];
                let response = ui
                    .interact(hit, egui::Id::new(("lock axis", axis)), Sense::click())
                    .on_hover_text(if locked {
                        format!("{letter} is locked: moving keeps it")
                    } else {
                        format!("Lock {letter}: moving keeps it")
                    });
                if locked {
                    painter.rect_filled(hit.shrink(3.0), CornerRadius::same(3), colour::PRESSED);
                }
                painter.text(
                    pos2(at, spot.center().y),
                    Align2::LEFT_CENTER,
                    letter,
                    text::small(),
                    if locked { ink } else { colour::TEXT_FAINT },
                );
                if response.clicked() {
                    self.snapping.lock[axis] = !locked;
                }
                at += w;
            }
        }
    }

    /// The grid over the level's picture, a line each grid cell, in
    /// `picture`: drawn only while it's shown and its lines are far enough
    /// apart to see between.
    pub(super) fn draw_grid(&self, ui: &egui::Ui, view: &super::viewport::View) {
        if !self.snapping.show_grid {
            return;
        }
        let cell = self.snapping.grid.max(1) as f32 / self.pixels.per_unit.max(f32::EPSILON);
        let picture = view.picture;
        let [left, top] = view.world_at(picture.left_top());
        let [right, bottom] = view.world_at(picture.right_bottom());
        let apart = (view.screen_of([cell, 0.0]).x - view.screen_of([0.0, 0.0]).x).abs();
        if apart < size::GRID_LEAST_APART {
            return;
        }
        let painter = ui.painter().with_clip_rect(picture);
        let stroke = Stroke::new(size::LINE, colour::GRID);
        let (x0, x1) = (left.min(right), left.max(right));
        let (y0, y1) = (top.min(bottom), top.max(bottom));
        let mut x = (x0 / cell).floor() * cell;
        while x <= x1 {
            let at = view.screen_of([x, 0.0]).x;
            painter.vline(at, picture.y_range(), stroke);
            x += cell;
        }
        let mut y = (y0 / cell).floor() * cell;
        while y <= y1 {
            let at = view.screen_of([0.0, y]).y;
            painter.hline(picture.x_range(), at, stroke);
            y += cell;
        }
    }
}

/// How wide a pill with `words` is.
fn pill_width(ui: &egui::Ui, words: &str) -> f32 {
    widgets::width_of(ui, words, text::small()) + 2.0 * size::PILL_PAD
}

/// A pill on the view: `words` on a dark plate, lit while `on`.
fn pill(ui: &egui::Ui, spot: Rect, words: &str, on: bool, id: &str) -> egui::Response {
    let response = ui.interact(spot, egui::Id::new(id), Sense::click());
    let painter = ui.painter();
    let fill = if response.hovered() {
        colour::PRESSED
    } else {
        colour::TOOL_BAR
    };
    painter.rect(
        spot,
        CornerRadius::same(size::radius::CONTROL),
        fill,
        Stroke::new(
            size::LINE,
            if on {
                colour::ACCENT
            } else {
                colour::STRONG_LINE
            },
        ),
        StrokeKind::Inside,
    );
    if !words.is_empty() {
        painter.text(
            spot.center(),
            Align2::CENTER_CENTER,
            words,
            text::small(),
            if on {
                colour::TEXT_PRIMARY
            } else {
                colour::TEXT_BODY
            },
        );
    }
    response
}

#[cfg(test)]
#[path = "snapping_tests.rs"]
mod tests;
