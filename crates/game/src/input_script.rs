//! A script of input to play a game with, without anyone at the keys: on
//! which tick each input goes down or comes up, and where the mouse
//! points. One step a line,
//!
//! ```text
//! # Walk right for a second, then jump.
//! 1 press D
//! 60 release D
//! 60 press Space
//! 62 release Space
//! 90 point 12, 4.5
//! 90 press Mouse Left
//! ```
//!
//! the tick first (the game's first tick is 1), then `press` or
//! `release`, then the input as the game's actions name it (`Space`,
//! `Pad A`, `Mouse Left`); or `point` and a place in the world, `x, y`
//! in units, where the mouse points from then on (`30 point 12, 4.5`), as
//! game code's `Input.pointer()` reads it. Empty lines and lines starting
//! with `#` are passed over.

use crate::input::{Devices, valid_input};

/// The most steps a script has.
pub const MOST_STEPS: usize = 100_000;

/// The furthest a script may point, across or up, in units.
pub const FURTHEST: f32 = 1.0e7;

/// What a step does.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    /// An input, by name, goes down (`true`) or up.
    Input(String, bool),
    /// The mouse points at this place in the world.
    Point([f32; 2]),
}

/// One step: what happens before `tick`.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The tick it happens before.
    pub tick: u64,
    /// What it does.
    pub does: Does,
}

/// A script: its steps, in the order of their ticks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Script {
    steps: Vec<Step>,
}

/// A place written `x, y` (or `x y`), in units, if it is one.
fn place(text: &str) -> Option<[f32; 2]> {
    let mut numbers = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            w.parse::<f32>()
                .ok()
                .filter(|n| n.is_finite() && n.abs() <= FURTHEST)
        });
    let (Some(Some(x)), Some(Some(y)), None) = (numbers.next(), numbers.next(), numbers.next())
    else {
        return None;
    };
    Some([x, y])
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
                    "Line {}: {what}. Write a tick, press or release, then an input, such as `60 press Space`; or a tick, point and a place in the world, such as `60 point 12, 4.5`.",
                    at + 1
                )
            };
            let mut words = line.splitn(3, char::is_whitespace);
            let tick = words
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .filter(|t| *t >= 1)
                .ok_or_else(|| mistake("it doesn't start with a tick, from 1"))?;
            let word = words.next();
            let rest = words.next().map(str::trim).unwrap_or_default();
            let does = match word {
                Some("press" | "release") => {
                    if !valid_input(rest) {
                        return Err(mistake("it doesn't name an input"));
                    }
                    Does::Input(rest.to_string(), word == Some("press"))
                }
                Some("point") => Does::Point(place(rest).ok_or_else(|| {
                    mistake(&format!(
                        "after point come two numbers, across and up, each no further than {FURTHEST}"
                    ))
                })?),
                _ => return Err(mistake("after the tick comes press, release or point")),
            };
            if steps.len() >= MOST_STEPS {
                return Err(mistake(&format!("a script has at most {MOST_STEPS} steps")));
            }
            steps.push(Step { tick, does });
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
            match &step.does {
                Does::Input(input, down) => devices.set(input, *down),
                Does::Point(at) => devices.set_pointer(*at),
            }
        }
    }
}
