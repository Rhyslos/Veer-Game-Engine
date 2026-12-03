//! Colliders: what stops things moving through an entity. A collider is a
//! box, or the painted cells of the entity's tile map, and it's solid from
//! every side or one-way: solid only from above, so something falling
//! onto it lands, and something jumping up from below passes through.
//!
//! Colliders are found through a grid of what's where the world keeps
//! ([`crate::world::World::blocks_in`]), so asking what's solid in a
//! small part of the world costs what's there, not the whole world.
//! Each collider is on one or more of 16 layers: two things block each
//! other only if they share a layer. A collider can carry what stands on
//! it, as a moving platform does. Moving against colliders is in
//! [`crate::moving`].

use crate::grid::{Area, around, meet};
use crate::tiles::TileMap;
use crate::world::{Entity, EntityId, Transform};

/// An entity's collider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Collider {
    /// Its shape.
    pub shape: Shape,
    /// Solid only from above (a platform to jump up through); from every
    /// side if not.
    pub one_way: bool,
    /// The layers it's on, one bit each (layer 1 is the lowest bit): two
    /// things block each other only if they share a layer.
    pub layers: u16,
    /// Carries what stands on it: something whose move ends standing on it
    /// is moved with it by however far it moved since, however it was
    /// moved (a moving platform).
    pub carries: bool,
}

/// How many layers there are.
pub const LAYERS: u32 = 16;

/// The layers a new collider is on: layer 1 alone.
pub const FIRST_LAYER: u16 = 1;

/// A collider's shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A box, `size` units across and up (at the entity's size 1), its
    /// middle `offset` from the entity's place. It moves, grows and
    /// mirrors with its entity, but stays upright however the entity is
    /// turned.
    Box {
        /// Across and up, in units.
        size: [f32; 2],
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// Each painted cell of the entity's tile map; none for an entity with
    /// no tile map.
    Tiles,
}

/// The box a new collider is: one unit square, standing on the entity's
/// feet, as a slime does.
pub const NEW_BOX: Shape = Shape::Box {
    size: [1.0, 1.0],
    offset: [0.0, 0.5],
};

/// The biggest a box collider may be, each way, in units.
pub const BIGGEST: f32 = 10_000.0;

impl Collider {
    /// A solid collider of `shape`.
    pub fn solid(shape: Shape) -> Self {
        Self {
            shape,
            one_way: false,
            layers: FIRST_LAYER,
            carries: false,
        }
    }
}

/// One thing that blocks, as the world sees it: an entity's box, or one
/// painted cell of its tile map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// The entity it belongs to.
    pub entity: EntityId,
    /// The cell of its tile map, for a tile.
    pub cell: Option<(i32, i32)>,
    /// Where it is: the upright box round it.
    pub area: Area,
    /// Solid only from above.
    pub one_way: bool,
    /// The layers its collider is on.
    pub layers: u16,
}

/// A box collider's area in the world, for its entity standing at
/// `placed`: upright, its middle carried with the entity, its size grown
/// with it.
pub fn box_area(placed: &Transform, size: [f32; 2], offset: [f32; 2]) -> Area {
    let middle = placed.then(&Transform::at(offset)).position;
    let scale = placed.scale.abs();
    let half = [
        size[0].clamp(0.0, BIGGEST) * scale / 2.0,
        size[1].clamp(0.0, BIGGEST) * scale / 2.0,
    ];
    [
        [middle[0] - half[0], middle[1] - half[1]],
        [middle[0] + half[0], middle[1] + half[1]],
    ]
}

/// A tile map's cell size in units, at `per_unit` pixels a unit.
fn cell_size(map: &TileMap, per_unit: f32) -> [f32; 2] {
    let per_unit = per_unit.max(f32::EPSILON);
    [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit]
}

/// The box round `entity`'s collider standing at `placed`, for the grid
/// of what's where: none for no collider, or tiles with none painted.
pub(crate) fn area_of(entity: &Entity, placed: &Transform, per_unit: f32) -> Option<Area> {
    let collider = entity.collider?;
    match collider.shape {
        Shape::Box { size, offset } => Some(box_area(placed, size, offset)),
        Shape::Tiles => {
            let map = entity.tiles.as_ref()?;
            let (least, most) = map.chunk_bounds()?;
            let [w, h] = cell_size(map, per_unit);
            Some(around(
                placed,
                [
                    [least.0 as f32 * w, least.1 as f32 * h],
                    [(most.0 as f32 + 1.0) * w, (most.1 as f32 + 1.0) * h],
                ],
            ))
        }
    }
}

/// Past this many cells, a tile map's cells under a box are found chunk
/// by chunk instead of one by one.
const MOST_CELLS_LOOKED_AT: i64 = 4_096;

/// What blocks within `area` of `entity`'s collider (its number `id`,
/// standing at `placed`), added to `found`: its box, or each of its
/// painted cells whose box meets `area`, in the order of the cells.
pub(crate) fn blocks(
    id: EntityId,
    entity: &Entity,
    placed: &Transform,
    area: Area,
    per_unit: f32,
    found: &mut Vec<Block>,
) {
    let Some(collider) = entity.collider else {
        return;
    };
    match collider.shape {
        Shape::Box { size, offset } => {
            let own = box_area(placed, size, offset);
            if meet(&own, &area) {
                found.push(Block {
                    entity: id,
                    cell: None,
                    area: own,
                    one_way: collider.one_way,
                    layers: collider.layers,
                });
            }
        }
        Shape::Tiles => {
            let Some(map) = &entity.tiles else {
                return;
            };
            let [w, h] = cell_size(map, per_unit);
            // The cells under the area, as the map sees it.
            let [[x0, y0], [x1, y1]] = area;
            let local = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|p| placed.into_local(p));
            let fold = |n: usize, f: fn(f32, f32) -> f32| {
                local.iter().map(|p| p[n]).reduce(f).unwrap_or(0.0)
            };
            // No cell is painted past the farthest, so none is looked for.
            let far = crate::tiles::FARTHEST as f32 + 1.0;
            let cell =
                |v: f32, side: f32| (v / side.max(f32::EPSILON)).floor().clamp(-far, far) as i32;
            let from = (cell(fold(0, f32::min), w), cell(fold(1, f32::min), h));
            let to = (cell(fold(0, f32::max), w), cell(fold(1, f32::max), h));
            let within =
                |at: (i32, i32)| (from.0..=to.0).contains(&at.0) && (from.1..=to.1).contains(&at.1);
            let mut push = |at: (i32, i32)| {
                let own = around(
                    placed,
                    [
                        [at.0 as f32 * w, at.1 as f32 * h],
                        [(at.0 as f32 + 1.0) * w, (at.1 as f32 + 1.0) * h],
                    ],
                );
                if meet(&own, &area) {
                    found.push(Block {
                        entity: id,
                        cell: Some(at),
                        area: own,
                        one_way: collider.one_way,
                        layers: collider.layers,
                    });
                }
            };
            let many = (i64::from(to.0) - i64::from(from.0) + 1)
                * (i64::from(to.1) - i64::from(from.1) + 1);
            if many > MOST_CELLS_LOOKED_AT {
                let cells: Vec<(i32, i32)> = map
                    .cells_in_chunks(|low, high| {
                        low.0 <= to.0 && from.0 <= high.0 && low.1 <= to.1 && from.1 <= high.1
                    })
                    .map(|(at, _)| at)
                    .filter(|at| within(*at))
                    .collect();
                let mut cells = cells;
                cells.sort_unstable_by_key(|at| (at.1, at.0));
                cells.into_iter().for_each(&mut push);
            } else {
                for y in from.1..=to.1 {
                    for x in from.0..=to.0 {
                        if map.get((x, y)).is_some() {
                            push((x, y));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "colliders_tests.rs"]
mod tests;
