//! Cameras: what the game looks through. A camera is an entity with a
//! [`Camera`]: its place is the middle of the game's picture. The game
//! looks through the active one (the first ticked active, by number).
//!
//! Each tick, after game code, a camera that follows an entity moves
//! towards it ([`World::follow_cameras`]): not at all while the entity is
//! within its dead zone round the middle, then catching up in about its
//! smoothing's seconds, easing in and never going past; one told to stay
//! inside a tile map never shows past the map's edges, and a map smaller
//! than the picture stays in its middle.
//!
//! Game code shakes a camera ([`World::shake`]): by up to its intensity in
//! units, dying away over its seconds. Shakes add up. The shake moves only
//! what's seen ([`World::looking_at`]), never the camera's place, and is
//! worked out from the tick, so it's the same every Play and takes no
//! random numbers from game code.

use crate::world::{EntityId, World};

/// An entity's camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The one the game looks through: the first ticked, by number.
    pub active: bool,
    /// The entity it follows, if any.
    pub follows: Option<EntityId>,
    /// How far, across and up in units, what it follows can be from its
    /// middle before it moves.
    pub dead_zone: [f32; 2],
    /// About how many seconds it takes to catch up; 0 for at once.
    pub smoothing: f32,
    /// A tile map entity whose edges it never shows past, if any.
    pub stay_inside: Option<EntityId>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            active: true,
            follows: None,
            dead_zone: [1.0, 0.75],
            smoothing: 0.2,
            stay_inside: None,
        }
    }
}

/// The biggest dead zone a camera may have, each way, in units; also the
/// strongest shake.
pub const MOST_DEAD_ZONE: f32 = 1_000.0;

/// The longest a camera may take to catch up, in seconds.
pub const MOST_SMOOTHING: f32 = 10.0;

/// One shake of a camera, while the game runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shake {
    camera: EntityId,
    intensity: f32,
    /// How long, in ticks.
    ticks: u64,
    /// The tick it started on.
    from: u64,
}

impl World {
    /// The camera the game looks through: the first, by number, with a
    /// camera ticked active.
    pub fn active_camera(&self) -> Option<EntityId> {
        self.having(crate::kinds::Kind::Camera)
            .into_iter()
            .filter(|id| {
                self.get(*id)
                    .and_then(|e| e.camera)
                    .is_some_and(|c| c.active)
            })
            .min()
    }

    /// Moves each camera that follows something, after a tick `seconds`
    /// long, for a picture `view` units across and up; a tile map's cells
    /// measured at `per_unit` pixels a unit. The cameras it moved.
    pub fn follow_cameras(&mut self, seconds: f32, view: [f32; 2], per_unit: f32) -> Vec<EntityId> {
        let cameras: Vec<(EntityId, Camera)> = self
            .having(crate::kinds::Kind::Camera)
            .into_iter()
            .filter_map(|id| Some((id, self.get(id)?.camera?)))
            .collect();
        let mut moved = Vec::new();
        for (id, camera) in cameras {
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let mut at = placed.position;
            if let Some(target) = camera.follows.and_then(|t| self.world_transform(t)) {
                let catch = if camera.smoothing <= 0.0 {
                    1.0
                } else {
                    // About 95% of the way in `smoothing` seconds.
                    1.0 - (-3.0 * seconds / camera.smoothing).exp()
                };
                for ((now, goal), zone) in at.iter_mut().zip(target.position).zip(camera.dead_zone)
                {
                    let gap = goal - *now;
                    let zone = zone.max(0.0);
                    if gap.abs() > zone {
                        let wanted = goal - zone * gap.signum();
                        *now += (wanted - *now) * catch;
                    }
                }
            }
            if let Some(bounds) = camera
                .stay_inside
                .and_then(|m| self.get(m))
                .and_then(|map| {
                    let placed = self.world_transform(camera.stay_inside?)?;
                    crate::tiles::painted_area(map.tiles.as_ref()?, &placed, per_unit)
                })
            {
                for axis in 0..2 {
                    let half = view[axis] / 2.0;
                    let (low, high) = (bounds[0][axis] + half, bounds[1][axis] - half);
                    at[axis] = if low > high {
                        (bounds[0][axis] + bounds[1][axis]) / 2.0
                    } else {
                        at[axis].clamp(low, high)
                    };
                }
            }
            if at != placed.position && at.iter().all(|v| v.is_finite()) {
                let parent = self.get(id).and_then(|e| e.parent());
                let local = match parent.and_then(|p| self.world_transform(p)) {
                    Some(parent) => parent.into_local(at),
                    None => at,
                };
                if let Some(entity) = self.get_mut(id) {
                    entity.local.position = local;
                    moved.push(id);
                }
            }
        }
        moved
    }

    /// Shakes `camera` (the active one if nothing) by up to `intensity`
    /// units, dying away over `ticks` ticks from `tick`. Whether there was
    /// a camera to shake.
    pub fn shake(
        &mut self,
        camera: Option<EntityId>,
        intensity: f32,
        ticks: u64,
        tick: u64,
    ) -> bool {
        let Some(camera) = camera
            .filter(|c| self.get(*c).is_some_and(|e| e.camera.is_some()))
            .or_else(|| self.active_camera())
        else {
            return false;
        };
        if intensity.is_finite() && intensity > 0.0 && ticks > 0 {
            self.shakes.retain(|s| s.from + s.ticks > tick);
            self.shakes.push(Shake {
                camera,
                intensity: intensity.min(MOST_DEAD_ZONE),
                ticks,
                from: tick,
            });
        }
        true
    }

    /// Where the game looks on `tick`: the active camera's place, moved by
    /// its shakes; nothing without an active camera.
    pub fn looking_at(&self, tick: u64) -> Option<[f32; 2]> {
        let camera = self.active_camera()?;
        let mut at = self.world_transform(camera)?.position;
        for (n, shake) in self.shakes.iter().enumerate() {
            if shake.camera != camera || tick < shake.from || tick >= shake.from + shake.ticks {
                continue;
            }
            let left = 1.0 - (tick - shake.from) as f32 / shake.ticks as f32;
            let size = shake.intensity * left * left;
            for (axis, value) in at.iter_mut().enumerate() {
                *value += size * wobble(tick, n as u64, axis as u64);
            }
        }
        Some(at)
    }
}

/// A number from -1 to 1 for `tick`, the same every time: a hash of the
/// tick, the shake and the axis.
fn wobble(tick: u64, shake: u64, axis: u64) -> f32 {
    let mut x = tick
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(shake.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(axis.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 31;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 32;
    (x as f64 / u64::MAX as f64 * 2.0 - 1.0) as f32
}

#[cfg(test)]
#[path = "cameras_tests.rs"]
mod tests;
