//! Shots in game code: once a tick, before game code, every shot flies
//! (`crate::shots::fly`), and what each hit is told as events: the shot's
//! `Hit`, carrying what it hit, then that thing's `HitBy`, carrying the
//! shot. A shot that stopped or went as far as it may is taken away once
//! the events are heard, the modules on it destroyed.

use super::context::{Carried, Context, Told};

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    event Hit(Entity what);
    event HitBy(Entity shot);
";

impl Context {
    /// Flies every shot one tick, adding what they hit to the events told
    /// this tick, and noting the shots to take away.
    pub(super) fn fly(&mut self) {
        let seconds = self.delta() as f32;
        for (shot, flight) in crate::shots::fly(&mut self.world, seconds, self.per_unit) {
            for hit in flight.hits {
                self.told.push((
                    shot,
                    Told {
                        event: "Hit",
                        carries: Carried::Entity(hit),
                    },
                ));
                self.told.push((
                    hit,
                    Told {
                        event: "HitBy",
                        carries: Carried::Entity(shot),
                    },
                ));
            }
            if flight.done {
                self.spent.push(shot);
            }
            self.changed.insert(shot);
        }
    }
}
