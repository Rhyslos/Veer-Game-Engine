//! A script of input to play a game with, without anyone at the keys: on
//! which tick each input goes down or comes up. One step a line,
//!
//! ```text
//! # Walk right for a second, then jump.
//! 1 press D
//! 60 release D
//! 60 press Space
//! 62 release Space
//! ```
//!
//! the tick first (the game's first tick is 1), then `press` or
//! `release`, then the input as the game's actions name it (`Space`,
//! `Pad A`, `Mouse Left`). Empty lines and lines starting with `#` are
//! passed over.

use crate::input::{Devices, valid_input};

/// The most steps a script has.
pub const MOST_STEPS: usize = 100_000;

/// One step: on `tick`, `input` goes down (or up).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The tick it happens before.
    pub tick: u64,
    /// The input, by name.
    pub input: String,
    /// Down, or up.
    pub down: bool,
}

/// A script: its steps, in the order of their ticks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Script {
    steps: Vec<Step>,
}

impl Script {
    /// Reads a script's text; a line it can't read is a mistake that says
    /// which line and how to write it.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mistake = |what: &str| {
                format!(
                    "Line {}: {what}. Write a tick, press or release, then an input, such as `60 press Space`.",
                    at + 1
                )
            };
            let mut words = line.splitn(3, char::is_whitespace);
            let tick = words
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .filter(|t| *t >= 1)
                .ok_or_else(|| mistake("it doesn't start with a tick, from 1"))?;
            let down = match words.next() {
                Some("press") => true,
                Some("release") => false,
                _ => return Err(mistake("after the tick comes press or release")),
            };
            let input = words.next().map(str::trim).unwrap_or_default();
            if !valid_input(input) {
                return Err(mistake("it doesn't name an input"));
            }
            if steps.len() >= MOST_STEPS {
                return Err(mistake(&format!("a script has at most {MOST_STEPS} steps")));
            }
            steps.push(Step {
                tick,
                input: input.to_string(),
                down,
            });
        }
        steps.sort_by_key(|s| s.tick);
        Ok(Self { steps })
    }

    /// The tick of its last step: none for an empty script.
    pub fn last_tick(&self) -> Option<u64> {
        self.steps.last().map(|s| s.tick)
    }

    /// Puts tick `tick`'s steps into `devices`, in the script's order.
    pub fn play(&self, tick: u64, devices: &mut Devices) {
        for step in self.steps.iter().filter(|s| s.tick == tick) {
            devices.set(&step.input, step.down);
        }
    }
}
