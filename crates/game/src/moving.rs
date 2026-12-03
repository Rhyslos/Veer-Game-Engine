//! Moving an entity against colliders: it goes as far as it can, stopping
//! against what blocks it instead of passing through, and says what it
//! touched: the ground under it, a wall beside it, a ceiling over it.
//!
//! The entity moves as its collider's box, standing upright on its place
//! as if it weren't turned (so a character leaning into its walk doesn't
//! sink into the ground), or as a point at its place if it has no box. It moves across first, then
//! up or down, each the whole way at once, so however fast it goes it
//! can't skip through something thin. It's blocked by solid colliders,
//! and by one-way colliders only from above: when it comes down onto one
//! from over its top. It's blocked only by colliders sharing one of its
//! layers (a pointlike mover is on layer 1), and never by its own or its
//! children's. Something it already overlaps doesn't hold it, so it can
//! always get out.
//!
//! Slopes and free-form ground come later; this is boxes and tiles.

use crate::colliders::{Block, FIRST_LAYER, Shape, box_area};
use crate::grid::Area;
use crate::world::{EntityId, Transform, World};

/// What a move touched.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    /// It stands on something, after the move: something solid or one-way
    /// right under any part of it.
    pub ground: bool,
    /// Something stopped it going across.
    pub wall: bool,
    /// Something stopped it going up.
    pub ceiling: bool,
}

/// How near two edges count as touching, in units: well under a pixel,
/// and over what adding numbers loses.
pub const TOUCHING: f32 = 1.0e-3;

impl World {
    /// Moves `id` by `by` (across and up, in the world's units) as far as
    /// colliders let it, and says what it touched; nothing if it isn't
    /// there. A tile map's cells are measured at `per_unit` pixels a unit.
    /// A child is moved in its parent's terms, so it ends up where the
    /// world sees it moved to.
    pub fn move_by(&mut self, id: EntityId, by: [f32; 2], per_unit: f32) -> Option<Touched> {
        let placed = self.world_transform(id)?;
        let entity = self.get(id)?;
        // Its box as if it weren't turned, so leaning or spinning doesn't
        // sink it into the ground.
        let upright = Transform {
            rotation: 0.0,
            ..placed
        };
        let (mut area, layers) = match entity.collider {
            Some(collider) => match collider.shape {
                Shape::Box { size, offset } => (box_area(&upright, size, offset), collider.layers),
                Shape::Tiles => ([placed.position, placed.position], collider.layers),
            },
            None => ([placed.position, placed.position], FIRST_LAYER),
        };
        let by = by.map(|v| if v.is_finite() { v } else { 0.0 });
        let start = area;
        let mut touched = Touched::default();

        // What could block it: within the box swept the whole way, sharing
        // a layer, not its own family's, not overlapped already.
        let swept = [
            [
                area[0][0] + by[0].min(0.0),
                area[0][1] + by[1].min(0.0) - TOUCHING,
            ],
            [area[1][0] + by[0].max(0.0), area[1][1] + by[1].max(0.0)],
        ];
        let blocks: Vec<Block> = self
            .blocks_in(swept, per_unit)
            .into_iter()
            .filter(|b| b.layers & layers != 0 && !self.is_family(id, b.entity))
            .filter(|b| !overlap(&b.area, &start))
            .collect();

        // Across: only solid blocks, level with it.
        let mut dx = by[0];
        for b in blocks
            .iter()
            .filter(|b| !b.one_way && level(&b.area, &area, 1))
        {
            if dx > 0.0 && b.area[0][0] >= area[1][0] - TOUCHING {
                let room = (b.area[0][0] - area[1][0]).max(0.0);
                if room < dx {
                    dx = room;
                    touched.wall = true;
                }
            } else if dx < 0.0 && b.area[1][0] <= area[0][0] + TOUCHING {
                let room = (b.area[1][0] - area[0][0]).min(0.0);
                if room > dx {
                    dx = room;
                    touched.wall = true;
                }
            }
        }
        area[0][0] += dx;
        area[1][0] += dx;

        // Up or down: blocks over or under it once it's moved across; a
        // one-way one only coming down onto it from above.
        let mut dy = by[1];
        for b in blocks.iter().filter(|b| level(&b.area, &area, 0)) {
            if dy > 0.0 && !b.one_way && b.area[0][1] >= area[1][1] - TOUCHING {
                let room = (b.area[0][1] - area[1][1]).max(0.0);
                if room < dy {
                    dy = room;
                    touched.ceiling = true;
                }
            } else if dy < 0.0 && b.area[1][1] <= area[0][1] + TOUCHING {
                let room = (b.area[1][1] - area[0][1]).min(0.0);
                if room > dy {
                    dy = room;
                }
            }
        }
        area[0][1] += dy;
        area[1][1] += dy;

        // Standing on something: a top just under its feet, under any
        // part of it.
        let feet = [
            [area[0][0], area[0][1] - TOUCHING],
            [area[1][0], area[0][1]],
        ];
        touched.ground = self
            .blocks_in(feet, per_unit)
            .iter()
            .filter(|b| b.layers & layers != 0 && !self.is_family(id, b.entity))
            .any(|b| {
                level(&b.area, &area, 0)
                    && (b.area[1][1] - area[0][1]).abs() <= TOUCHING
                    && b.area[0][1] < area[0][1]
            });

        if dx != 0.0 || dy != 0.0 {
            let to = [placed.position[0] + dx, placed.position[1] + dy];
            let parent = self.get(id)?.parent();
            let local = match parent.and_then(|p| self.world_transform(p)) {
                Some(parent) => parent.into_local(to),
                None => to,
            };
            self.get_mut(id)?.local.position = local;
        }
        Some(touched)
    }

    /// Whether `other` is `id` or one of its children, grandchildren and
    /// so on.
    fn is_family(&self, id: EntityId, other: EntityId) -> bool {
        let mut at = Some(other);
        while let Some(now) = at {
            if now == id {
                return true;
            }
            at = self.get(now).and_then(|e| e.parent());
        }
        false
    }
}

/// Whether two boxes overlap by more than touching, both ways.
fn overlap(a: &Area, b: &Area) -> bool {
    level(a, b, 0) && level(a, b, 1)
}

/// Whether two boxes overlap by more than touching along `axis` (0 across,
/// 1 up): side by side for 1, one over the other for 0.
fn level(a: &Area, b: &Area, axis: usize) -> bool {
    a[0][axis] < b[1][axis] - TOUCHING && b[0][axis] < a[1][axis] - TOUCHING
}

#[cfg(test)]
#[path = "moving_tests.rs"]
mod tests;
