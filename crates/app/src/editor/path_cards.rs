//! Paths' cards in Properties (Alpha 1): the Path card, on an entity
//! that is a path. Its points are drawn and moved in the view
//! (`path_points.rs`).

use super::properties::Pending;
use crate::ui::fields;
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui;
use game::paths::Path;
use game::world::{EntityId, World};

/// The Path card of the entity `id`, if it's a path (or one is `add`ed,
/// asked by + Component): how many Points it has, its Shape (open, or
/// going round from the last point to the first), and Draw it again in
/// the view (taking its points away to click new ones); its ⋯ menu
/// removes it. Gives back an undo step's name when a change is to be
/// kept.
pub(super) fn path_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.path.clone();
    let mut path = before.clone();
    match &mut path {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_with_menu(
                ui,
                "Path",
                |ui| {
                    if widgets::menu_row(ui, "Remove the path", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Points", |ui| {
                        let count = if shown.points.is_empty() {
                            "none yet: click in the view".to_string()
                        } else {
                            shown.points.len().to_string()
                        };
                        widgets::label(ui, &count, text::row(), colour::TEXT_PRIMARY);
                    });
                    fields::row(ui, "Shape", |ui| {
                        let names = ["Open", "Round"];
                        let now = usize::from(shown.closed);
                        let mut chosen = now;
                        if fields::dropdown(ui, "Path shape", &mut chosen, &names, f32::INFINITY)
                            && chosen != now
                        {
                            shown.closed = chosen == 1;
                            pending.step = Some(format!("Change {name}'s shape"));
                        }
                    });
                    if !shown.points.is_empty() {
                        fields::row(ui, "", |ui| {
                            if widgets::plain(ui, "Draw it again in the view").clicked() {
                                shown.points.clear();
                                pending.step = Some(format!("Draw {name} again"));
                            }
                        });
                    }
                    widgets::sentence(
                        ui,
                        if shown.points.is_empty() {
                            "Click in the view to place its points. Enter ends it; clicking the first point ends it going round. Esc takes the points back."
                        } else {
                            "Drag a point to move it, click + between two to add one, and Delete takes the picked one away. Something follows it with + Component › Follows a path."
                        },
                    );
                },
            );
            if remove_asked.get() {
                path = None;
                pending.step = Some(format!("Remove {name}'s path"));
            }
        }
        None => {
            if add {
                path = Some(Path::default());
                pending.step = Some(format!("Make {name} a path"));
            }
        }
    }
    if path != before {
        world.get_mut(id)?.path = path;
    }
    pending.step.take()
}
