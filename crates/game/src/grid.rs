//! The grid of what's where: the world cut into square cells, each knowing
//! the entities whose box reaches into it, so "what's in this part of the
//! world" asks only the cells there, never every entity. The view uses it
//! to draw only what's in sight; colliders, picking, rays and "what's
//! near" use it too.
//!
//! A [`Kept`] grid stays current as the world changes: the world marks
//! each entity it hands out to change, and only those (and their
//! children, which move with them) are placed again when the grid is next
//! asked. So a frame costs what changed, never the whole world.

use crate::world::{Entity, EntityId, Transform, World};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A quick hash for a cell's two numbers: the standard one guards against
/// crafted keys, which a cell's place can't be, at many times the cost.
#[derive(Default)]
pub(crate) struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(u64::from(n as u32));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

type Cells = HashMap<(i32, i32), Vec<EntityId>, BuildHasherDefault<Quick>>;

/// A box of the world, in units: its least corner, then its most.
pub type Area = [[f32; 2]; 2];

/// A cell's side, in units. A view of the game's picture at 1× (20 by
/// 11 units) is about five cells by three.
pub const CELL: f32 = 4.0;

/// An entry reaching into more cells than this is kept apart, in a short
/// list every question looks at, instead of in each cell: a huge tile map
/// would otherwise sit in tens of thousands of cells, and be moved out of
/// and into all of them whenever it's painted.
const BIG: i64 = 256;

/// The farthest cell either way, so a box at a nonsense place still finds
/// a cell.
const FARTHEST: f32 = 1.0e6;

/// Where an entity is in the grid: its number, its box, and the cells it
/// reaches (least across, least up, most across, most up), or none for one
/// kept apart as big.
type Placed = (EntityId, Area, Option<[i32; 4]>);

/// The grid: each entity's box, found by where it is.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    cells: Cells,
    /// Entries too big for the cells.
    big: Vec<EntityId>,
    /// Each slot's entry, if it has one.
    placed: Vec<Option<Placed>>,
    count: usize,
}

/// The cell a point is in, one way.
fn cell(v: f32) -> i32 {
    (v / CELL).floor().clamp(-FARTHEST, FARTHEST) as i32
}

/// Whether `area` is a real box: every number real, least below most.
fn real(area: &Area) -> bool {
    area.iter().flatten().all(|v| v.is_finite())
        && area[0][0] <= area[1][0]
        && area[0][1] <= area[1][1]
}

/// Whether two boxes meet (touching edges count).
pub fn meet(a: &Area, b: &Area) -> bool {
    a[0][0] <= b[1][0] && b[0][0] <= a[1][0] && a[0][1] <= b[1][1] && b[0][1] <= a[1][1]
}

/// The upright box in the world round `local`, a box as something
/// standing at `placed` sees it: its four corners carried into the world,
/// however it's moved, turned, grown or mirrored.
pub fn around(placed: &Transform, local: Area) -> Area {
    let [[x0, y0], [x1, y1]] = local;
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]]
        .map(|corner| placed.then(&Transform::at(corner)).position);
    let fold =
        |n: usize, f: fn(f32, f32) -> f32| corners.iter().map(|c| c[n]).reduce(f).unwrap_or(0.0);
    [
        [fold(0, f32::min), fold(1, f32::min)],
        [fold(0, f32::max), fold(1, f32::max)],
    ]
}

impl Grid {
    /// Puts `id` in the grid with the box `area`, in place of what its slot
    /// held. A box that isn't real (a number that isn't) leaves it out, so
    /// it's never found. Moved within the cells it was in, only its box
    /// changes: the cells' lists aren't touched.
    pub fn set(&mut self, id: EntityId, area: Area) {
        if !real(&area) {
            self.remove(id);
            return;
        }
        let reach = [
            cell(area[0][0]),
            cell(area[0][1]),
            cell(area[1][0]),
            cell(area[1][1]),
        ];
        if let Some(Some((was, kept, cells))) = self.placed.get_mut(id.slot())
            && *was == id
            && *cells == Some(reach)
        {
            *kept = area;
            return;
        }
        self.remove(id);
        let many = (i64::from(reach[2]) - i64::from(reach[0]) + 1)
            * (i64::from(reach[3]) - i64::from(reach[1]) + 1);
        let cells = if many > BIG {
            self.big.push(id);
            None
        } else {
            for x in reach[0]..=reach[2] {
                for y in reach[1]..=reach[3] {
                    self.cells.entry((x, y)).or_default().push(id);
                }
            }
            Some(reach)
        };
        let slot = id.slot();
        if self.placed.len() <= slot {
            self.placed.resize(slot + 1, None);
        }
        self.placed[slot] = Some((id, area, cells));
        self.count += 1;
    }

    /// Takes whatever `id`'s slot holds out of the grid.
    pub fn remove(&mut self, id: EntityId) {
        let Some((was, _, cells)) = self.placed.get_mut(id.slot()).and_then(Option::take) else {
            return;
        };
        self.count -= 1;
        let Some(reach) = cells else {
            self.big.retain(|b| *b != was);
            return;
        };
        for x in reach[0]..=reach[2] {
            for y in reach[1]..=reach[3] {
                if let Some(list) = self.cells.get_mut(&(x, y)) {
                    if let Some(at) = list.iter().position(|e| *e == was) {
                        list.swap_remove(at);
                    }
                    if list.is_empty() {
                        self.cells.remove(&(x, y));
                    }
                }
            }
        }
    }

    /// Empties it.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// How many entities it holds.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// `id`'s box, if it's in the grid.
    pub fn area(&self, id: EntityId) -> Option<Area> {
        match self.placed.get(id.slot())? {
            Some((was, area, _)) if *was == id => Some(*area),
            _ => None,
        }
    }

    /// The box round every entry's box; nothing for no entries.
    pub fn bounds(&self) -> Option<Area> {
        self.placed
            .iter()
            .flatten()
            .map(|(_, area, _)| *area)
            .reduce(|a, b| {
                [
                    [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
                    [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
                ]
            })
    }

    /// The entities whose box meets `area`, each once, in the order of
    /// their numbers: the same on every computer, however they were added.
    pub fn find(&self, area: Area) -> Vec<EntityId> {
        let mut found = Vec::new();
        if !real(&area) {
            return found;
        }
        let reach = [
            cell(area[0][0]),
            cell(area[0][1]),
            cell(area[1][0]),
            cell(area[1][1]),
        ];
        let many = (i64::from(reach[2]) - i64::from(reach[0]) + 1)
            * (i64::from(reach[3]) - i64::from(reach[1]) + 1);
        let fits = |id: &EntityId| self.area(*id).is_some_and(|a| meet(&a, &area));
        if many as usize > self.cells.len() {
            // A question bigger than the world: the cells there are, not
            // every cell it covers.
            for (at, list) in &self.cells {
                if (reach[0]..=reach[2]).contains(&at.0) && (reach[1]..=reach[3]).contains(&at.1) {
                    found.extend(list.iter().filter(|id| fits(id)));
                }
            }
        } else {
            for x in reach[0]..=reach[2] {
                for y in reach[1]..=reach[3] {
                    if let Some(list) = self.cells.get(&(x, y)) {
                        found.extend(list.iter().filter(|id| fits(id)));
                    }
                }
            }
        }
        found.extend(self.big.iter().filter(|id| fits(id)));
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// A grid kept current with a world: the world marks each entity that
/// may have changed, and [`Kept::update`] places only those again, with
/// their children. Copying a world doesn't copy its grids: the copy's are
/// made whole the first time they're asked.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) grid: Grid,
    /// Slots marked since the last update, each once.
    waiting: Vec<u32>,
    marked: Vec<bool>,
    /// What the boxes were worked out with, from whoever asks; none until
    /// the grid is first made.
    stamp: Option<u64>,
    /// Which update each slot was last placed in, so each is placed once.
    placed_at: Vec<u64>,
    done: u64,
}

impl Clone for Kept {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Kept {
    /// Marks the entity in `slot` to be placed again.
    pub(crate) fn mark(&mut self, slot: usize) {
        if self.stamp.is_none() {
            return;
        }
        if self.marked.len() <= slot {
            self.marked.resize(slot + 1, false);
        }
        if !self.marked[slot] {
            self.marked[slot] = true;
            self.waiting.push(slot as u32);
        }
    }

    /// Brings the grid up to date with `world`: each marked entity, and
    /// its children, placed again with the box `area_of` gives (none
    /// leaves it out). A `stamp` other than last time's means the boxes
    /// are worked out differently now (a picture loaded, say), so every
    /// entity is placed again.
    pub(crate) fn update(
        &mut self,
        world: &World,
        stamp: u64,
        mut area_of: impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) {
        let mut place =
            |grid: &mut Grid, id: EntityId, entity: &Entity, placed: &Transform| match area_of(
                id, entity, placed,
            ) {
                Some(area) => grid.set(id, area),
                None => grid.remove(id),
            };
        if self.stamp != Some(stamp) {
            self.grid.clear();
            self.waiting.clear();
            self.marked.clear();
            self.stamp = Some(stamp);
            for (id, entity) in world.iter() {
                if let Some(placed) = world.world_transform(id) {
                    place(&mut self.grid, id, entity, &placed);
                }
            }
            return;
        }
        let mut going: Vec<(EntityId, Option<Transform>)> = Vec::new();
        for slot in std::mem::take(&mut self.waiting) {
            let slot = slot as usize;
            if let Some(m) = self.marked.get_mut(slot) {
                *m = false;
            }
            match world.at_slot(slot) {
                None => {
                    // Removed: whatever the slot held goes.
                    if let Some(Some((was, _, _))) = self.grid.placed.get(slot) {
                        let was = *was;
                        self.grid.remove(was);
                    }
                }
                Some(id) => going.push((id, None)),
            }
        }
        // Each marked entity, and its children's children, once: a child's
        // place worked out from its parent's, carried down, not by walking
        // up to its root again.
        self.done += 1;
        let done = self.done;
        while let Some((id, from)) = going.pop() {
            let slot = id.slot();
            if self.placed_at.len() <= slot {
                self.placed_at.resize(slot + 1, 0);
            }
            if self.placed_at[slot] == done {
                continue;
            }
            self.placed_at[slot] = done;
            let Some(entity) = world.get(id) else {
                continue;
            };
            let placed = match from {
                Some(parent) => parent.then(&entity.local),
                None => match world.world_transform(id) {
                    Some(placed) => placed,
                    None => continue,
                },
            };
            place(&mut self.grid, id, entity, &placed);
            going.extend(entity.children().iter().map(|c| (*c, Some(placed))));
        }
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
