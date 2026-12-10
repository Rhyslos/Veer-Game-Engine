//! Lists of the entities with each kind of part the engine's own steps
//! work on, so a step looks only at those, not at the whole level:
//! flying projectiles, noticing zones, hearing clips' events and moving
//! cameras each cost what their own entities cost, whatever else the level
//! holds (the scale study, 2026-12-10: walking 100,000 entities to find a
//! few cost 2.3 ms a tick).
//!
//! An entity is looked at again only once it changed: [`crate::world::World`]
//! marks each one changed (as it does for its grids) and the lists take the
//! marked ones in the next time they're asked. Each list keeps its entities
//! in the order of their slots, the order walking the whole level gives, so
//! every step does exactly what it did before, in the same order.

use crate::world::Entity;
use std::collections::BTreeSet;

/// A kind of part the engine's steps look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A look playing clips.
    Clips,
    /// A trigger zone.
    Zone,
    /// A projectile.
    Projectile,
    /// A camera.
    Camera,
}

impl Kind {
    /// Every kind, in order.
    const ALL: [Kind; 4] = [Kind::Clips, Kind::Zone, Kind::Projectile, Kind::Camera];

    /// Whether `entity` has this kind of part.
    fn of(self, entity: &Entity) -> bool {
        match self {
            Kind::Clips => entity.look.as_ref().is_some_and(|l| l.clips.is_some()),
            Kind::Zone => entity.zone.is_some(),
            Kind::Projectile => entity.projectile.is_some(),
            Kind::Camera => entity.camera.is_some(),
        }
    }
}

/// The lists, and the slots marked changed since they were last brought up
/// to date.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kinds {
    /// Each kind's slots, in order; none until first asked for, then built
    /// from the whole level once.
    lists: Option<[BTreeSet<u32>; 4]>,
    waiting: Vec<u32>,
    marked: Vec<bool>,
}

impl Kinds {
    /// The entity in `slot` may have changed.
    pub(crate) fn mark(&mut self, slot: usize) {
        if self.lists.is_none() {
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

    /// The slots with a `kind` of part, in order, once brought up to date
    /// with `entity_at` (each slot's entity, if any; `slots` of them).
    pub(crate) fn slots<'a>(
        &mut self,
        kind: Kind,
        slots: usize,
        entity_at: impl Fn(usize) -> Option<&'a Entity>,
    ) -> Vec<u32> {
        let lists = self.lists.get_or_insert_with(|| {
            let mut lists: [BTreeSet<u32>; 4] = Default::default();
            for slot in 0..slots {
                if let Some(entity) = entity_at(slot) {
                    for (n, kind) in Kind::ALL.iter().enumerate() {
                        if kind.of(entity) {
                            lists[n].insert(slot as u32);
                        }
                    }
                }
            }
            lists
        });
        for slot in std::mem::take(&mut self.waiting) {
            if let Some(marked) = self.marked.get_mut(slot as usize) {
                *marked = false;
            }
            let entity = entity_at(slot as usize);
            for (n, each) in Kind::ALL.iter().enumerate() {
                if entity.is_some_and(|e| each.of(e)) {
                    lists[n].insert(slot);
                } else {
                    lists[n].remove(&slot);
                }
            }
        }
        let n = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        lists[n].iter().copied().collect()
    }
}

/// The lists as the world keeps them: behind a lock, so a world shared for
/// reading can still bring them up to date when asked, and copied with the
/// world.
#[derive(Debug, Default)]
pub(crate) struct Shared(std::sync::Mutex<Kinds>);

impl Shared {
    /// The lists, to change.
    pub(crate) fn get_mut(&mut self) -> &mut Kinds {
        self.0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The lists, locked while asked.
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Kinds> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Clone for Shared {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.lock().clone()))
    }
}
