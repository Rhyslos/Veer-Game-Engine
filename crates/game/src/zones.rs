//! Trigger zones: a place that blocks nothing and only notices. A zone is
//! an upright box on its entity, as a box collider is (it moves, grows
//! and mirrors with its entity, but stays upright however it's turned),
//! on one or more of the 16 layers colliders use.
//!
//! What it notices is any other entity's box collider sharing one of its
//! layers and overlapping it by more than touching, never its own family's
//! (its parents and children, all the way up and down). Once a tick, before
//! game code, the world says what's inside each zone ([`World::inside`]);
//! the bridge compares that with the last tick's and tells game code who
//! came in and who went out, as events.

use crate::colliders::{BIGGEST, box_area};
use crate::grid::Area;
use crate::world::{EntityId, World};
use std::collections::BTreeSet;

/// An entity's trigger zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    /// Across and up, in units (at the entity's size 1).
    pub size: [f32; 2],
    /// Its middle, from the entity's place.
    pub offset: [f32; 2],
    /// The layers it notices, one bit each (layer 1 is the lowest bit), as
    /// a collider's.
    pub layers: u16,
}

impl Default for Zone {
    /// Two units square, standing on the entity's feet, on layer 1.
    fn default() -> Self {
        Self {
            size: [2.0, 2.0],
            offset: [0.0, 1.0],
            layers: crate::colliders::FIRST_LAYER,
        }
    }
}

/// The biggest a zone may be, each way, in units: a collider's biggest.
pub const BIGGEST_ZONE: f32 = BIGGEST;

impl Zone {
    /// Its upright box in the world, for its entity standing at `placed`.
    pub fn area(&self, placed: &crate::world::Transform) -> Area {
        box_area(placed, self.size, self.offset)
    }
}

/// Whether two boxes overlap by more than touching, both ways.
fn overlap(a: &Area, b: &Area) -> bool {
    a[0][0] < b[1][0] && b[0][0] < a[1][0] && a[0][1] < b[1][1] && b[0][1] < a[1][1]
}

impl World {
    /// What's inside each zone now, as (zone, what's inside) pairs, in the
    /// order of the zones' numbers, then of what's inside. Something
    /// inside is another entity's box collider sharing one of the zone's
    /// layers and overlapping its box by more than touching, never the
    /// zone's own family. Found through the grid of colliders, so each
    /// zone costs what's around it. A tile map's cells are measured at
    /// `per_unit` pixels a unit (they never count, but the grid is shared).
    pub fn inside(&mut self, per_unit: f32) -> BTreeSet<(EntityId, EntityId)> {
        let zones: Vec<(EntityId, Area, u16)> = self
            .iter()
            .filter_map(|(id, entity)| {
                let zone = entity.zone?;
                let placed = self.world_transform(id)?;
                Some((id, zone.area(&placed), zone.layers))
            })
            .collect();
        let mut inside = BTreeSet::new();
        for (zone, area, layers) in zones {
            for block in self.blocks_in(area, per_unit) {
                if block.cell.is_none()
                    && block.line.is_none()
                    && block.layers & layers != 0
                    && overlap(&block.area, &area)
                    && !self.is_family(zone, block.entity)
                {
                    inside.insert((zone, block.entity));
                }
            }
        }
        inside
    }
}
