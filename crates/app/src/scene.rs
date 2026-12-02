//! The test scene the editor opens on until projects exist: a crowd of
//! slimes hopping on the game's clock, and a lime one, the player, steered
//! with the game's Move and Jump actions and carrying a little one on its
//! head. It's a level like any other: saved, opened and added to.

use game::input::Frame;
use game::world::{EntityId, Look, Transform, World};
use render::{PictureId, Sprite};
use std::collections::HashMap;

/// The test sprite's picture name.
pub(crate) const SLIME: &str = "slime";

/// The name of the entity the game's actions steer.
pub(crate) const PLAYER: &str = "Player";

/// The player's colour: lime.
const LIME: [f32; 4] = [1.0, 1.0, 0.4, 1.0];

/// How many slimes stand in the test crowd.
const CROWD: u32 = 150;

/// The test scene: a crowd of slimes scattered over the game's picture
/// (20 by 11 units at 320 by 180 pixels, 16 to a unit), some facing left,
/// some a shade darker, and the lime player in the middle with its rider.
/// The same every time: each slime's place comes from its number.
pub(crate) fn test_level() -> World {
    let mut world = World::default();
    for n in 0..CROWD {
        let place = [
            (scatter(n, 1) - 0.5) * 18.0,
            (scatter(n, 2) - 0.5) * 10.0 - 0.5,
        ];
        let slime = world.spawn(
            &format!("Slime {}", n + 1),
            Transform {
                flip_x: n % 3 == 0,
                ..Transform::at(place)
            },
        );
        if let Some(entity) = world.get_mut(slime) {
            entity.look = Some(slime_look(n));
        }
    }
    let player = world.spawn(PLAYER, Transform::at([0.0, -0.5]));
    let rider = world.spawn_child(
        player,
        "Rider",
        Transform {
            scale: 0.5,
            ..Transform::at([0.1, 0.75])
        },
    );
    for id in [player, rider] {
        if let Some(entity) = world.get_mut(id) {
            entity.look = Some(Look {
                tint: LIME,
                ..Look::new(SLIME)
            });
        }
    }
    world
}

/// Slime `n`'s look: the test sprite, a shade darker or lighter.
pub(crate) fn slime_look(n: u32) -> Look {
    let shade = 0.75 + 0.25 * scatter(n, 3);
    Look {
        tint: [shade, shade, shade, 1.0],
        ..Look::new(SLIME)
    }
}

/// The entity the game's actions steer, if the level has one.
pub(crate) fn find_player(world: &World) -> Option<EntityId> {
    world
        .iter()
        .find(|(_, e)| e.name == PLAYER && e.parent().is_none())
        .map(|(id, _)| id)
}

/// How fast the player walks, in units a second.
const WALK: f32 = 4.0;
/// How fast it leaves the ground when it jumps, in units a second.
const JUMP: f32 = 7.0;
/// How fast it falls back, in units a second, each second.
const FALL: f32 = 28.0;
/// How far it leans into its walk, in radians.
pub(crate) const LEAN: f32 = 0.2;

/// The player as it moves: where it stands, how high it is off the
/// ground, and how it leans. Only where it stands is part of the level.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Player {
    /// The spot on the ground under it.
    pub(crate) ground: [f32; 2],
    /// How high off the ground it is, and how fast that's changing.
    pub(crate) height: f32,
    pub(crate) rising: f32,
    /// Which way it last walked across: below 0 left, above 0 right.
    pub(crate) facing: Option<f32>,
    /// How far it's leaning into its walk, in radians, anticlockwise.
    pub(crate) lean: f32,
}

impl Player {
    /// Standing still where `local` puts it, facing as it does.
    pub(crate) fn standing(local: &Transform) -> Self {
        Self {
            ground: local.position,
            facing: Some(if local.flip_x { -1.0 } else { 1.0 }),
            ..Self::default()
        }
    }

    /// One tick `dt` seconds long: walks by Move, jumps on Jump.
    pub(crate) fn tick(&mut self, frame: &Frame, dt: f32) {
        let [x, y] = frame.get("Move").axis;
        self.ground = [
            self.ground[0] + x * WALK * dt,
            self.ground[1] + y * WALK * dt,
        ];
        if x != 0.0 {
            self.facing = Some(x);
        }
        // Leans forward, the way it walks: clockwise going right.
        let wanted = -x * LEAN;
        self.lean += (wanted - self.lean) * (12.0 * dt).min(1.0);
        if frame.get("Jump").pressed && self.height == 0.0 {
            self.rising = JUMP;
        }
        self.rising -= FALL * dt;
        self.height += self.rising * dt;
        if self.height <= 0.0 {
            self.height = 0.0;
            self.rising = 0.0;
        }
    }

    /// Where its feet are drawn: over its spot, as high as it is.
    pub(crate) fn feet(&self) -> [f32; 2] {
        [self.ground[0], self.ground[1] + self.height]
    }

    /// Puts what's saved of it into its entity's transform.
    pub(crate) fn write_into(&self, local: &mut Transform) {
        local.position = self.ground;
        local.flip_x = self.facing.is_some_and(|way| way < 0.0);
    }
}

/// The sprites showing every entity with a look whose picture is known
/// (`picture_of` says which, and which part of it), each with its entity,
/// at game time `time`. The player is drawn as high as it's jumped and
/// leaning; other entities without a parent hop; children ride along.
/// Each is sorted by where the entity at the top of its family stands,
/// a child just in front of its parent.
pub(crate) fn sprites(
    world: &World,
    player: Option<(EntityId, &Player)>,
    time: f64,
    per_unit: f32,
    picture_of: impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
) -> Vec<(EntityId, Sprite)> {
    let numbers: HashMap<EntityId, u32> = world
        .iter()
        .enumerate()
        .map(|(n, (id, _))| (id, n as u32))
        .collect();
    let mut sprites = Vec::with_capacity(world.len());
    for (id, entity) in world.iter() {
        if let Some(map) = &entity.tiles {
            tile_sprites(world, id, map, per_unit, &picture_of, &mut sprites);
        }
        let Some(look) = &entity.look else {
            continue;
        };
        let Some((picture, part)) = picture_of(&look.picture, look.piece.as_deref()) else {
            continue;
        };
        let mut family = vec![id];
        let mut up = entity.parent();
        while let Some(parent) = up {
            if family.len() > world.len() {
                break;
            }
            family.push(parent);
            up = world.get(parent).and_then(|e| e.parent());
        }
        let root = family[family.len() - 1];
        let Some(root_local) = world.get(root).map(|e| e.local) else {
            continue;
        };
        let mut seen = match player {
            Some((player_id, player)) if player_id == root => Transform {
                position: player.feet(),
                rotation: root_local.rotation + player.lean,
                ..root_local
            },
            _ => {
                let n = numbers.get(&root).copied().unwrap_or(0);
                let [x, y] = root_local.position;
                Transform {
                    position: [x, y + hop(time, n)],
                    ..root_local
                }
            }
        };
        for member in family.iter().rev().skip(1) {
            if let Some(member) = world.get(*member) {
                seen = seen.then(&member.local);
            }
        }
        let ground = match player {
            Some((player_id, player)) if player_id == root => player.ground[1],
            _ => root_local.position[1],
        };
        sprites.push((
            id,
            Sprite {
                rotation: seen.rotation,
                scale: seen.scale,
                flip_x: seen.flip_x,
                tint: look.tint,
                part,
                depth: -ground + (family.len() - 1) as f32 * 0.001,
                ..Sprite::new(picture, seen.position)
            },
        ));
    }
    sprites
}

/// The layer tile maps are drawn on: behind everything else, as ground.
pub(crate) const TILE_LAYER: i32 = -1;

/// The sprites showing `map`'s painted cells, each a piece of its picture,
/// placed and turned with the entity `id` it belongs to.
fn tile_sprites(
    world: &World,
    id: EntityId,
    map: &game::tiles::TileMap,
    per_unit: f32,
    picture_of: &impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
    sprites: &mut Vec<(EntityId, Sprite)>,
) {
    let Some(seen) = world.world_transform(id) else {
        return;
    };
    let per_unit = per_unit.max(f32::EPSILON);
    let [w, h] = [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit];
    for ((x, y), tile) in map.cells() {
        let Some((picture, part)) = picture_of(&map.picture, Some(tile)) else {
            continue;
        };
        let at = seen.then(&Transform::at([(x as f32 + 0.5) * w, y as f32 * h]));
        sprites.push((
            id,
            Sprite {
                rotation: at.rotation,
                scale: at.scale,
                flip_x: at.flip_x,
                part,
                layer: TILE_LAYER,
                ..Sprite::new(picture, at.position)
            },
        ));
    }
}

/// How high slime `n` is off the ground, in units, at game time `time`:
/// a hop every second or so, each slime at its own moment.
pub(crate) fn hop(time: f64, n: u32) -> f32 {
    let phase = f64::from(scatter(n, 4));
    let rate = 0.8 + 0.4 * f64::from(scatter(n, 5));
    let along = (time * rate + phase).fract();
    // In the air for the first third of each hop, resting the rest.
    let air = along * 3.0;
    if air >= 1.0 {
        return 0.0;
    }
    (0.4 * (air * std::f64::consts::PI).sin()) as f32
}

/// A number from 0 to 1 that looks random but is always the same for the
/// same `n` and `salt`.
pub(crate) fn scatter(n: u32, salt: u32) -> f32 {
    let mut x = n
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
