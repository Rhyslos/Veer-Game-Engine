//! Undo and redo. The history keeps a copy of the world as it was at the
//! last step, and each step is what changed since: the entities' slots
//! before and after. Any change to the world can be undone, however it
//! was made, and a step costs only what it changed.

use crate::world::{Slot, World};

/// The most steps kept: older ones are forgotten.
pub const MOST_STEPS: usize = 500;

/// The world's undo and redo.
#[derive(Debug, Clone)]
pub struct History {
    /// The world as it was at the last step.
    baseline: World,
    undo: Vec<Step>,
    redo: Vec<Step>,
}

/// One undoable change.
#[derive(Debug, Clone)]
struct Step {
    /// What it was, as people say it: "Add a slime".
    name: String,
    /// Each slot changed: its number, and what was in it before and
    /// after. `None` is a slot that didn't exist yet.
    slots: Vec<(usize, Option<Slot>, Option<Slot>)>,
    /// The emptied slots' list before and after.
    free: (Vec<u32>, Vec<u32>),
}

impl History {
    /// A history starting from `world`, with nothing to undo.
    pub fn new(world: &World) -> Self {
        Self {
            baseline: world.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Records what changed in `world` since the last step as one step
    /// called `name`. Nothing is recorded if nothing changed. Redo is
    /// forgotten once something new is done.
    pub fn commit(&mut self, world: &World, name: &str) {
        let all: Vec<usize> = (0..world.slots.len().max(self.baseline.slots.len())).collect();
        self.record(world, name, &all, false);
    }

    /// Like [`History::commit`], looking only at the slots of the entities
    /// numbered `slots` (cheap for a big world), and folded into the last
    /// step if it has the same name: a walk of many ticks is one step.
    pub fn commit_slots(&mut self, world: &World, name: &str, slots: &[usize]) {
        self.record(world, name, slots, true);
    }

    fn record(&mut self, world: &World, name: &str, slots: &[usize], fold: bool) {
        let mut changed = Vec::new();
        for &index in slots {
            let before = self.baseline.slots.get(index);
            let after = world.slots.get(index);
            if before != after {
                changed.push((index, before.cloned(), after.cloned()));
            }
        }
        let free_changed = self.baseline.free != world.free;
        if changed.is_empty() && !free_changed {
            return;
        }
        let free = (self.baseline.free.clone(), world.free.clone());
        apply(&mut self.baseline, &changed, &free.1, Way::Forward);
        self.redo.clear();
        if fold
            && let Some(last) = self.undo.last_mut()
            && last.name == name
        {
            for (index, before, after) in changed {
                match last.slots.iter_mut().find(|(i, _, _)| *i == index) {
                    Some(slot) => slot.2 = after,
                    None => last.slots.push((index, before, after)),
                }
            }
            last.free.1 = free.1;
            return;
        }
        self.undo.push(Step {
            name: name.to_string(),
            slots: changed,
            free,
        });
        if self.undo.len() > MOST_STEPS {
            self.undo.remove(0);
        }
    }

    /// Undoes the last step in `world`, giving its name; nothing if
    /// there's none. Changes made since the last step are kept as they
    /// are: commit them first.
    pub fn undo(&mut self, world: &mut World) -> Option<String> {
        let step = self.undo.pop()?;
        apply(world, &step.slots, &step.free.0, Way::Back);
        apply(&mut self.baseline, &step.slots, &step.free.0, Way::Back);
        let name = step.name.clone();
        self.redo.push(step);
        Some(name)
    }

    /// Does again the last step undone, giving its name.
    pub fn redo(&mut self, world: &mut World) -> Option<String> {
        let step = self.redo.pop()?;
        apply(world, &step.slots, &step.free.1, Way::Forward);
        apply(&mut self.baseline, &step.slots, &step.free.1, Way::Forward);
        let name = step.name.clone();
        self.undo.push(step);
        Some(name)
    }

    /// The name of the step undo would undo.
    pub fn next_undo(&self) -> Option<&str> {
        self.undo.last().map(|s| s.name.as_str())
    }

    /// The name of the step redo would do again.
    pub fn next_redo(&self) -> Option<&str> {
        self.redo.last().map(|s| s.name.as_str())
    }
}

#[derive(Clone, Copy)]
enum Way {
    Forward,
    Back,
}

/// Puts each slot as it was before (`Back`) or after (`Forward`), and the
/// emptied slots' list as `free`.
fn apply(world: &mut World, slots: &[(usize, Option<Slot>, Option<Slot>)], free: &[u32], way: Way) {
    let mut ordered: Vec<_> = slots.iter().collect();
    // Slots grow from the end: fill them in order, trim from the end.
    ordered.sort_by_key(|(index, _, _)| *index);
    for (index, before, after) in &ordered {
        let wanted = match way {
            Way::Forward => after,
            Way::Back => before,
        };
        if let Some(slot) = wanted {
            if *index < world.slots.len() {
                world.slots[*index] = slot.clone();
            } else if *index == world.slots.len() {
                world.slots.push(slot.clone());
            }
        }
    }
    for (index, before, after) in ordered.iter().rev() {
        let wanted = match way {
            Way::Forward => after,
            Way::Back => before,
        };
        if wanted.is_none() && *index + 1 == world.slots.len() {
            world.slots.pop();
        }
    }
    world.free = free.to_vec();
}
