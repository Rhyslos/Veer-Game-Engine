//! The Level slot: the level's entities as a tree, each child under its
//! parent. A click picks a row (Ctrl adds or takes away), the arrow
//! folds a family away, a double-click or `F2` renames in place, dragging
//! a row onto another makes it that one's child (onto the empty room
//! under the rows, a child of nothing), and a right-click offers Rename,
//! Duplicate and Delete. Every change is one undo step.

use super::selection;
use super::{Command, Editor};
use crate::ui::fields::{self, Renamed};
use crate::ui::frame;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use game::world::{EntityId, Transform, World};
use std::collections::HashSet;

/// What the Level slot remembers between frames: never saved, never an
/// undo step.
#[derive(Debug, Default)]
pub(super) struct LevelPanel {
    /// Families folded away.
    folded: HashSet<EntityId>,
    /// The row being renamed, and what's typed so far; and whether it
    /// started this frame.
    renaming: Option<(EntityId, String, bool)>,
    /// The row being dragged, while one is.
    dragged: Option<EntityId>,
    /// The first picked when the list was last drawn: when it changes
    /// from elsewhere (the view, Problems), the list shows its row.
    shown_pick: Option<EntityId>,
    /// Whether the list itself picked this frame, so it doesn't jump.
    picked_here: bool,
}

impl LevelPanel {
    /// Starts renaming `id`, whose name is `name`.
    pub(super) fn rename(&mut self, id: EntityId, name: &str) {
        self.renaming = Some((id, name.to_string(), true));
    }
}

/// One row of the tree: an entity, how deep it is, whether it has
/// children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) id: EntityId,
    pub(super) depth: usize,
    pub(super) has_children: bool,
}

/// The rows of `world`'s tree, parents before their children, leaving
/// out the children of `folded` families.
pub(super) fn rows(world: &World, folded: &HashSet<EntityId>) -> Vec<Row> {
    let mut rows = Vec::with_capacity(world.len());
    let mut stack: Vec<(EntityId, usize)> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(id, _)| (id, 0))
        .collect();
    stack.reverse();
    while let Some((id, depth)) = stack.pop() {
        let Some(entity) = world.get(id) else {
            continue;
        };
        if rows.len() > world.len() {
            break;
        }
        let children = entity.children();
        rows.push(Row {
            id,
            depth,
            has_children: !children.is_empty(),
        });
        if !folded.contains(&id) {
            for child in children.iter().rev() {
                stack.push((*child, depth + 1));
            }
        }
    }
    rows
}

/// The local transform that keeps `id` where it is in the world once
/// `parent` (or nothing) is its parent.
pub(super) fn kept_in_place(
    world: &World,
    id: EntityId,
    parent: Option<EntityId>,
) -> Option<Transform> {
    let seen = world.world_transform(id)?;
    let Some(parent) = parent else {
        return Some(seen);
    };
    let by = world.world_transform(parent)?;
    let scale = if by.scale.abs() > f32::EPSILON {
        by.scale
    } else {
        1.0
    };
    let (sin, cos) = (-by.rotation).sin_cos();
    let dx = seen.position[0] - by.position[0];
    let dy = seen.position[1] - by.position[1];
    let x = (dx * cos - dy * sin) / scale;
    let y = (dx * sin + dy * cos) / scale;
    let turn = seen.rotation - by.rotation;
    Some(Transform {
        position: if by.flip_x { [-x, y] } else { [x, y] },
        rotation: if by.flip_x { -turn } else { turn },
        scale: seen.scale / scale,
        flip_x: seen.flip_x != by.flip_x,
    })
}

/// Makes `id` a child of `parent` (or of nothing), staying where it is in
/// the world. Whether it moved: never under itself or its own children.
pub(super) fn reparent(world: &mut World, id: EntityId, parent: Option<EntityId>) -> bool {
    if world.get(id).and_then(|e| e.parent()) == parent {
        return false;
    }
    let Some(local) = kept_in_place(world, id, parent) else {
        return false;
    };
    if world.set_parent(id, parent).is_err() {
        return false;
    }
    if let Some(entity) = world.get_mut(id) {
        entity.local = local;
    }
    true
}

impl Editor {
    /// Draws the Level slot over `slot`; what its right-click menu asked.
    pub(super) fn level_panel(
        &mut self,
        ui: &mut egui::Ui,
        slot: Rect,
        command: &mut Option<Command>,
    ) {
        let count = self.world.len().to_string();
        let under = frame::column_head(ui, slot, "Level", &self.level_name(), &count);
        // Something picked elsewhere: unfold its family and bring its row
        // into view.
        let first = self.selection.ids().first().copied();
        let picked_here = std::mem::take(&mut self.level.picked_here);
        let picked_elsewhere = first != self.level.shown_pick && !picked_here;
        self.level.shown_pick = first;
        if picked_elsewhere && let Some(id) = first {
            let mut up = self.world.get(id).and_then(|e| e.parent());
            while let Some(parent) = up {
                self.level.folded.remove(&parent);
                up = self.world.get(parent).and_then(|e| e.parent());
            }
        }
        let rows = rows(&self.world, &self.level.folded);
        let scroll_to = picked_elsewhere
            .then(|| first.and_then(|id| rows.iter().position(|r| r.id == id)))
            .flatten();
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(under));
        inside.set_clip_rect(under);
        // Rows sit edge to edge: the scrolling's sums must count them so.
        inside.spacing_mut().item_spacing.y = 0.0;
        let row_h = size::TREE_ROW_H;
        let mut dropped_on: Option<Option<EntityId>> = None;
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("level rows")
            .auto_shrink([false, false]);
        if let Some(n) = scroll_to {
            let middle = n as f32 * row_h - (under.height() - row_h) / 2.0;
            scroll = scroll.vertical_scroll_offset(middle.max(0.0));
        }
        scroll.show_rows(&mut inside, row_h, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                if let Some(target) = self.level_row(ui, row, command) {
                    dropped_on = Some(Some(target));
                }
            }
            // The room under the rows: a drop there is onto nothing.
            let rest = ui.available_rect_before_wrap();
            if rest.height() > 0.0 && self.level.dragged.is_some() {
                let response = ui.allocate_rect(rest, Sense::hover());
                if response.contains_pointer() {
                    ui.painter().hline(
                        rest.x_range(),
                        rest.top() + 1.0,
                        egui::Stroke::new(2.0, colour::ACCENT),
                    );
                    if ui.input(|i| i.pointer.any_released()) {
                        dropped_on = Some(None);
                    }
                }
            }
        });
        if ui.input(|i| i.pointer.any_released()) {
            let dragged = self.level.dragged.take();
            if let (Some(id), Some(parent)) = (dragged, dropped_on) {
                self.drop_under(id, parent);
            }
        }
    }

    /// One row: its fold arrow, icon and name, picked, renamed, dragged
    /// or dropped on. The entity a dragged row was let go on, if it's
    /// this one.
    fn level_row(
        &mut self,
        ui: &mut egui::Ui,
        row: &Row,
        command: &mut Option<Command>,
    ) -> Option<EntityId> {
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), size::TREE_ROW_H),
            Sense::click_and_drag(),
        );
        let entity = self.world.get(row.id)?;
        let name = entity.name.clone();
        let has_look = entity.look.is_some();
        let picked = self.selection.has(row.id);
        let painter = ui.painter();
        let dragging_other = self.level.dragged.is_some_and(|d| d != row.id);
        let hovered_drop = dragging_other && response.contains_pointer();
        if picked {
            painter.rect_filled(rect, 0.0, colour::SELECT_ROW);
        } else if hovered_drop {
            painter.rect_stroke(
                rect.shrink(1.0),
                3.0,
                egui::Stroke::new(1.0, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            painter.rect_filled(rect, 0.0, colour::ROW_HOVER);
        }
        let left =
            rect.left() + size::ROW_PAD + size::TREE_FOLD_W + row.depth as f32 * size::TREE_LEVEL;
        let fold = Rect::from_min_size(
            pos2(left - size::TREE_FOLD_W - 2.0, rect.top()),
            vec2(size::TREE_FOLD_W, rect.height()),
        );
        if row.has_children {
            let folded = self.level.folded.contains(&row.id);
            let arrow = if folded {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            };
            let spot =
                Rect::from_center_size(fold.center(), vec2(size::FOLD_ICON, size::FOLD_ICON));
            icons::icon(painter, spot, arrow, colour::TEXT_META);
            let fold_click = ui.interact(fold, Id::new(("fold", row.id)), Sense::click());
            if fold_click.clicked() {
                if folded {
                    self.level.folded.remove(&row.id);
                } else {
                    self.level.folded.insert(row.id);
                }
                return None;
            }
        }
        let ink = if picked {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        let icon = if has_look { Icon::Sprite } else { Icon::Empty };
        let spot = Rect::from_center_size(
            pos2(left + size::ROW_ICON / 2.0, rect.center().y),
            vec2(size::ROW_ICON, size::ROW_ICON),
        );
        icons::icon(
            ui.painter(),
            spot,
            icon,
            if picked {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_META
            },
        );
        let words_at = Rect::from_min_max(pos2(spot.right() + size::GAP, rect.top()), rect.max);
        let renaming = matches!(&self.level.renaming, Some((id, ..)) if *id == row.id);
        if renaming {
            if let Some((id, typed, first)) = &mut self.level.renaming {
                let field = Rect::from_min_max(
                    pos2(words_at.left() - 3.0, rect.top() + 1.0),
                    pos2(rect.right() - size::GAP, rect.bottom() - 1.0),
                );
                let answer =
                    fields::rename_in(ui, field, Id::new(("rename", *id)), &name, typed, *first);
                *first = false;
                match answer {
                    Renamed::Typing => {}
                    Renamed::Leave => self.level.renaming = None,
                    Renamed::Keep(new) => {
                        let id = *id;
                        self.level.renaming = None;
                        self.rename_entity(id, &new);
                    }
                }
            }
        } else {
            widgets::words(ui, words_at, Align2::LEFT_CENTER, &name, text::row(), ink);
        }
        let ctrl = ui.input(|i| i.modifiers.command);
        if response.clicked() {
            self.selection.click(Some(row.id), ctrl);
            self.level.picked_here = true;
        }
        if response.double_clicked() {
            self.selection.only(row.id);
            self.level.picked_here = true;
            self.level.rename(row.id, &name);
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.level.dragged = Some(row.id);
            if !self.selection.has(row.id) {
                self.selection.only(row.id);
                self.level.picked_here = true;
            }
        }
        if self.level.dragged == Some(row.id)
            && let Some(pointer) = ui.input(|i| i.pointer.latest_pos())
        {
            let tag = Rect::from_min_size(
                pointer + vec2(12.0, 4.0),
                vec2(
                    widgets::width_of(ui, &name, text::row()) + 12.0,
                    size::TREE_ROW_H - 4.0,
                ),
            );
            let top = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::new("dragged row"),
            ));
            top.rect_filled(tag, 4.0, colour::HOVER);
            top.text(
                tag.left_center() + vec2(6.0, 0.0),
                Align2::LEFT_CENTER,
                &name,
                text::row(),
                colour::TEXT_PRIMARY,
            );
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if !self.selection.has(row.id) {
                self.selection.only(row.id);
                self.level.picked_here = true;
            }
            if widgets::menu_row(ui, "Rename", "F2").clicked() {
                self.level.rename(row.id, &name);
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "Ctrl + D").clicked() {
                *command = Some(Command::Duplicate);
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                *command = Some(Command::Delete);
                ui.close();
            }
        });
        let released = ui.input(|i| i.pointer.any_released());
        (hovered_drop && released).then_some(row.id)
    }

    /// Renames `id` to `name`: one undo step.
    fn rename_entity(&mut self, id: EntityId, name: &str) {
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        let was = std::mem::replace(&mut entity.name, name.to_string());
        let step = format!("Rename {was} to {name}");
        self.commit(&step);
        self.follow_player();
        self.message = Some(step);
    }

    /// Makes what's picked (with `id` among it) children of `parent`, or
    /// of nothing, each staying where it is: one undo step.
    fn drop_under(&mut self, id: EntityId, parent: Option<EntityId>) {
        let mut moving = selection::tops(&self.world, self.selection.ids());
        if !moving.contains(&id) {
            moving = vec![id];
        }
        let mut moved = Vec::new();
        for each in moving {
            if Some(each) != parent && reparent(&mut self.world, each, parent) {
                moved.push(each);
            }
        }
        if moved.is_empty() {
            return;
        }
        let under = parent
            .and_then(|p| self.world.get(p))
            .map(|p| p.name.clone());
        let what = selection::step_name(&self.world, "Move", &moved);
        let step = match under {
            Some(under) => format!("{what} under {under}"),
            None => format!("{what} out of its parent"),
        };
        if let Some(parent) = parent {
            self.level.folded.remove(&parent);
        }
        self.commit(&step);
        self.follow_player();
        self.message = Some(step);
    }
}

#[cfg(test)]
#[path = "level_panel_tests.rs"]
mod tests;
