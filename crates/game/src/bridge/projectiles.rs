//! Projectiles in game code: once a tick, before game code, every projectile flies
//! (`crate::projectiles::fly`), and what each hit is told as events: the projectile's
//! `Hit`, carrying what it hit, then that thing's `HitBy`, carrying the
//! projectile. A projectile that stopped or went as far as it may is taken away once
//! the events are heard, the modules on it destroyed.

use super::context::{Carried, Context, Told};

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    event Hit(Entity what);
    event HitBy(Entity projectile);
";

impl Context {
    /// Flies every projectile one tick, adding what they hit to the events told
    /// this tick, and noting the projectiles to take away.
    pub(super) fn fly(&mut self) {
        let seconds = self.delta() as f32;
        for (projectile, flight) in crate::projectiles::fly(&mut self.world, seconds, self.per_unit)
        {
            for hit in flight.hits {
                self.told.push((
                    projectile,
                    Told {
                        event: "Hit",
                        carries: Carried::Entity(hit),
                    },
                ));
                self.told.push((
                    hit,
                    Told {
                        event: "HitBy",
                        carries: Carried::Entity(projectile),
                    },
                ));
            }
            if flight.done {
                self.spent.push(projectile);
            }
            self.changed.insert(projectile);
        }
    }
}
