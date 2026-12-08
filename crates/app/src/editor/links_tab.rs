//! The Links tab, beside Properties (roadmap step 39): every link the
//! picked entity is part of, and what it points at, with anything broken
//! marked and the fix said under it. "All in level" shows every link in
//! the level instead.
//!
//! - **Sends:** the links made in the editor from the entity's events
//!   ([`game::links::Link`], kept on the sender), each with an × to remove
//!   it (one undo step).
//! - **Hears:** links made in the editor from other entities to its
//!   components, and the links written in code in its components' modules,
//!   with their file and line; a click on one opens its file.
//! - **Points at:** the entities its camera follows and stays inside, and
//!   the files it uses (its saved entity file, picture, clips, tile map).
//!
//! A link is broken when [`game::links::trouble`] says so, once the game's
//! code reads without mistakes; a file or entity pointed at is broken when
//! it's gone. Nothing broken is ever removed by itself.

use super::Editor;
use crate::ui::fields;
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Color32, Rect, vec2};
use game::links::{ENTITY, Link};
use game::world::{EntityId, World};

/// The right column's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RightTab {
    /// The picked entity's settings.
    #[default]
    Properties,
    /// The links it's part of.
    Links,
}

/// What the Links tab remembers.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LinksTab {
    /// Showing every link in the level, not only the picked entity's.
    pub(super) all: bool,
}

/// A link made in the editor, found in the world: the entity sending it,
/// its place in that entity's list, and the link.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    pub(super) sender: EntityId,
    pub(super) index: usize,
    pub(super) link: Link,
}

/// The links made in the editor that `id` sends, in order.
pub(super) fn sends(world: &World, id: EntityId) -> Vec<Found> {
    world
        .get(id)
        .map(|e| {
            e.links
                .iter()
                .enumerate()
                .map(|(index, link)| Found {
                    sender: id,
                    index,
                    link: link.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The links made in the editor that go to `id`'s components, from any
/// entity, in the world's order.
pub(super) fn hears(world: &World, id: EntityId) -> Vec<Found> {
    every(world)
        .into_iter()
        .filter(|f| f.link.to == id)
        .collect()
}

/// Every link made in the editor in the level, in the world's order.
pub(super) fn every(world: &World) -> Vec<Found> {
    world.iter().flat_map(|(id, _)| sends(world, id)).collect()
}

/// The links written in code in the modules on `id`, in the order the
/// checker found them.
pub(super) fn written_for<'a>(
    links: &'a [game::code::CodeLink],
    world: &World,
    id: EntityId,
) -> Vec<&'a game::code::CodeLink> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    links
        .iter()
        .filter(|l| {
            l.module
                .as_ref()
                .is_some_and(|m| entity.code.iter().any(|c| &c.module == m))
        })
        .collect()
}

/// What's wrong with a link made in the editor, in words with the fix, if
/// anything: only once the game's code reads without mistakes, as
/// Problems checks it.
pub(super) fn broken(
    world: &World,
    found: &Found,
    checked: Option<&crate::code::Checked>,
) -> Option<String> {
    let checked = checked.filter(|c| c.mistakes.is_empty())?;
    game::links::trouble(
        world,
        found.sender,
        &found.link,
        &checked.modules,
        &checked.entity_events,
    )
}

/// How many links made in the editor in the level are broken.
pub(super) fn broken_count(world: &World, checked: Option<&crate::code::Checked>) -> usize {
    every(world)
        .iter()
        .filter(|f| broken(world, f, checked).is_some())
        .count()
}

/// One thing an entity points at: what it is to the entity ("Follows",
/// "Clips"), its name, whether it's an entity or a file, and whether it's
/// gone.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pointer {
    pub(super) what: &'static str,
    pub(super) name: String,
    pub(super) entity: bool,
    pub(super) gone: bool,
}

/// Everything `id` points at, given how to name a file from its Library
/// ID (`None` for one that isn't there; with no Library, nothing is gone).
pub(super) fn points_at(
    world: &World,
    id: EntityId,
    file: &dyn Fn(&str) -> Option<String>,
) -> Vec<Pointer> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut to_entity = |what: &'static str, other: Option<EntityId>| {
        if let Some(other) = other {
            let name = world.get(other).map(|e| e.name.clone());
            found.push(Pointer {
                what,
                gone: name.is_none(),
                name: name.unwrap_or_else(|| "a deleted entity".to_string()),
                entity: true,
            });
        }
    };
    if let Some(camera) = &entity.camera {
        to_entity("Follows", camera.follows);
        to_entity("Stays inside", camera.stay_inside);
    }
    let mut to_file = |what: &'static str, key: &str| {
        if key.is_empty() {
            return;
        }
        let name = file(key);
        found.push(Pointer {
            what,
            gone: name.is_none(),
            name: name.unwrap_or_else(|| "a missing file".to_string()),
            entity: false,
        });
    };
    if let Some(link) = &entity.link {
        to_file("Its file", &link.file);
    }
    if let Some(look) = &entity.look {
        match &look.clips {
            Some(clips) => to_file("Clips", &clips.file),
            None => to_file("Picture", &look.picture),
        }
    }
    if let Some(tiles) = &entity.tiles {
        to_file("Tile map", &tiles.file);
    }
    found
}

/// How many things entities in the level point at are gone.
pub(super) fn gone_count(world: &World, file: &dyn Fn(&str) -> Option<String>) -> usize {
    world
        .iter()
        .map(|(id, _)| points_at(world, id, file).iter().filter(|p| p.gone).count())
        .sum()
}

/// A link's event as a chip shows it: `Entered`, `Door.Opened`.
fn event_words(link: &Link) -> String {
    if link.from == ENTITY {
        link.event.clone()
    } else {
        format!("{}.{}", link.from, link.event)
    }
}

/// The chip's colour for a link's event: the entity's own in the zone's
/// green, a component's in code's pink.
fn event_ink(link: &Link) -> Color32 {
    if link.from == ENTITY {
        colour::ZONE
    } else {
        colour::KIND_CODE
    }
}

impl Editor {
    /// The right column's head: its two tabs, Properties and Links (with a
    /// count of what's broken in red), and what's picked after them. The
    /// room under it.
    pub(super) fn right_head(&mut self, ui: &mut egui::Ui, slot: Rect, quiet: &str) -> Rect {
        let head = Rect::from_min_size(slot.min, vec2(slot.width(), size::COLUMN_HEADER_H));
        ui.painter().rect_filled(slot, 0.0, colour::PANEL);
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head.shrink2(vec2(size::GAP, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        strip.spacing_mut().item_spacing.x = 2.0;
        let broken = {
            let name_file = self.file_namer();
            broken_count(&self.world, self.code.last.as_ref()) + gone_count(&self.world, &name_file)
        };
        let count = if broken == 0 {
            String::new()
        } else {
            broken.to_string()
        };
        for (tab, icon, name, count) in [
            (
                RightTab::Properties,
                Icon::Properties,
                "Properties",
                String::new(),
            ),
            (RightTab::Links, Icon::Link, "Links", count),
        ] {
            if frame::counted_tab(
                &mut strip,
                icon,
                name,
                &count,
                colour::ERROR,
                self.right_tab == tab,
            )
            .clicked()
            {
                self.right_tab = tab;
            }
        }
        if !quiet.is_empty() {
            strip.add_space(size::GAP);
            widgets::shortened(&mut strip, quiet, text::row(), colour::TEXT_META);
        }
        Rect::from_min_max(egui::pos2(slot.left(), head.bottom()), slot.max)
    }

    /// Names a file from its Library ID, as the Links tab shows it: `None`
    /// for one that's gone. With no Library (the test scene), every name
    /// is taken as it is.
    fn file_namer(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |key: &str| match &self.library {
            None => Some(key.to_string()),
            Some(library) => crate::library::AssetId::parse(key)
                .and_then(|id| library.get(&id))
                .map(|e| e.name().to_string()),
        }
    }

    /// Draws the Links tab under its head, over `under`.
    pub(super) fn links_tab(&mut self, ui: &mut egui::Ui, under: Rect) {
        let room = under.shrink2(vec2(size::GAP + 2.0, size::GAP + 2.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.set_clip_rect(under);
        let picked = self.selection.ids().first().copied();
        egui::ScrollArea::vertical()
            .id_salt("links")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing.y = size::GAP;
                let mut all = self.links_tab.all || picked.is_none();
                ui.horizontal(|ui| {
                    if picked.is_some()
                        && widgets::segmented(
                            ui,
                            "Links shown",
                            &mut all,
                            &[(false, "This entity"), (true, "All in level")],
                        )
                    {
                        self.links_tab.all = all;
                    }
                });
                let mut removing: Option<(EntityId, usize)> = None;
                let mut opening: Option<String> = None;
                match picked {
                    Some(id) if !all && self.world.get(id).is_some() => {
                        self.entity_links(ui, id, &mut removing, &mut opening);
                    }
                    _ => self.level_links(ui, &mut removing, &mut opening),
                }
                if let Some((sender, index)) = removing {
                    self.remove_link(sender, index);
                }
                if let Some(file) = opening {
                    self.open_code_of(&file);
                }
            });
    }

    /// The picked entity's links and what it points at, as cards.
    fn entity_links(
        &self,
        ui: &mut egui::Ui,
        id: EntityId,
        removing: &mut Option<(EntityId, usize)>,
        opening: &mut Option<String>,
    ) {
        let checked = self.code.last.as_ref();
        let sent = sends(&self.world, id);
        fields::card(ui, "Sends", |ui| {
            if sent.is_empty() {
                widgets::sentence(ui, "No links from this entity's events yet.");
            }
            for found in &sent {
                if self.link_row(ui, found, checked, false) {
                    *removing = Some((found.sender, found.index));
                }
            }
        });
        let heard = hears(&self.world, id);
        let written = checked
            .map(|c| written_for(&c.links, &self.world, id))
            .unwrap_or_default();
        fields::card(ui, "Hears", |ui| {
            if heard.is_empty() && written.is_empty() {
                widgets::sentence(ui, "No links to this entity's components yet.");
            }
            for found in &heard {
                if self.link_row(ui, found, checked, true) {
                    *removing = Some((found.sender, found.index));
                }
            }
            for link in &written {
                if code_row(ui, link) {
                    *opening = Some(link.file.clone());
                }
            }
        });
        let name_file = self.file_namer();
        let pointers = points_at(&self.world, id, &name_file);
        if !pointers.is_empty() {
            fields::card(ui, "Points at", |ui| {
                for pointer in &pointers {
                    pointer_row(ui, pointer);
                }
            });
        }
    }

    /// Every link in the level: a card for each entity that sends any, and
    /// one for the links written in code.
    fn level_links(
        &self,
        ui: &mut egui::Ui,
        removing: &mut Option<(EntityId, usize)>,
        opening: &mut Option<String>,
    ) {
        let checked = self.code.last.as_ref();
        let mut any = false;
        for (id, entity) in self.world.iter() {
            let sent = sends(&self.world, id);
            if sent.is_empty() {
                continue;
            }
            any = true;
            fields::card(ui, &entity.name, |ui| {
                for found in &sent {
                    if self.link_row(ui, found, checked, false) {
                        *removing = Some((found.sender, found.index));
                    }
                }
            });
        }
        if let Some(checked) = checked
            && !checked.links.is_empty()
        {
            any = true;
            fields::card(ui, "Written in code", |ui| {
                for link in &checked.links {
                    if code_row(ui, link) {
                        *opening = Some(link.file.clone());
                    }
                }
            });
        }
        if !any {
            fields::card(ui, "Links", |ui| {
                widgets::sentence(
                    ui,
                    "No links in this level yet. A link runs a component's method each time \
                     an entity's event happens, such as a door opening when something enters \
                     a zone.",
                );
            });
        }
    }

    /// A link made in the editor as a row: its event, the method it runs
    /// and where (or, when `heard`, which entity sends it); in red with the
    /// fix under it when broken. Whether its × was clicked.
    fn link_row(
        &self,
        ui: &mut egui::Ui,
        found: &Found,
        checked: Option<&crate::code::Checked>,
        heard: bool,
    ) -> bool {
        let link = &found.link;
        let method = format!("{}.{}", link.module, link.method);
        let other = if heard {
            let name = self
                .world
                .get(found.sender)
                .map_or("a deleted entity", |e| e.name.as_str());
            format!("from {name}")
        } else {
            let name = self
                .world
                .get(link.to)
                .map_or("a deleted entity", |e| e.name.as_str());
            format!("on {name}")
        };
        let trouble = broken(&self.world, found, checked);
        let ink = if trouble.is_some() {
            colour::ERROR_TEXT
        } else {
            colour::TEXT_PRIMARY
        };
        let shown = event_words(link);
        let (_, removed) = fields::link_row(
            ui,
            &shown,
            event_ink(link),
            &[(&method, ink), (&other, colour::TEXT_META)],
            trouble.is_some(),
            true,
            &format!("{shown} → {method} {other}"),
        );
        if let Some(words) = trouble {
            fields::tip_line_in(ui, &words, colour::ERROR_TEXT);
        }
        removed
    }

    /// Removes the link made in the editor numbered `index` that `sender`
    /// sends: one undo step.
    fn remove_link(&mut self, sender: EntityId, index: usize) {
        let Some(entity) = self.world.get_mut(sender) else {
            return;
        };
        if index >= entity.links.len() {
            return;
        }
        let link = entity.links.remove(index);
        let step = format!("Remove link {}", event_words(&link));
        self.commit(&step);
        self.message = Some(step);
    }
}

/// A link written in code as a row: a code mark's colour on its event, the
/// method it runs, and its file and line in the accent. Whether it was
/// clicked (to open its file).
fn code_row(ui: &mut egui::Ui, link: &game::code::CodeLink) -> bool {
    let method = match &link.module {
        Some(module) => format!("{module}.{}", link.method),
        None => link.method.clone(),
    };
    let place = format!("{}:{}", link.file, link.line);
    let event = if link.unlink {
        format!("unlink {}", link.event_written())
    } else {
        link.event_written()
    };
    let (response, _) = fields::link_row(
        ui,
        &event,
        colour::KIND_CODE,
        &[(&method, colour::TEXT_PRIMARY), (&place, colour::ACCENT)],
        false,
        false,
        &format!("{event} → {method}, written in {place}"),
    );
    response
        .on_hover_text(format!("Written in code: open {}", link.file))
        .clicked()
}

/// One thing an entity points at as a row: what it is to the entity, then
/// its name, in red when it's gone.
fn pointer_row(ui: &mut egui::Ui, pointer: &Pointer) {
    fields::row(ui, pointer.what, |ui| {
        let ink = if pointer.gone {
            colour::ERROR_TEXT
        } else {
            colour::TEXT_PRIMARY
        };
        widgets::shortened(ui, &pointer.name, text::row(), ink);
    });
    if pointer.gone {
        let fix = if pointer.entity {
            "It was deleted: choose another on its card in Properties."
        } else {
            "It isn't in the project any more: choose another, or put it back."
        };
        fields::tip_line_in(ui, fix, colour::ERROR_TEXT);
    }
}

#[cfg(test)]
#[path = "links_tab_tests.rs"]
mod tests;
