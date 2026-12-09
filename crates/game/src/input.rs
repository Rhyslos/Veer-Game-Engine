//! The game's input as named actions: game code asks about "Jump" or
//! "Move", never about keys, so a game can be played with keys or a
//! gamepad without extra code, and its keys can change later.
//!
//! Inputs are named as text: keys by their names (`W`, `Space`, `Up`),
//! `Mouse Left`, `Mouse Right`, `Mouse Middle`, and `Pad A` and the rest
//! of [`PAD_BUTTONS`]. `Pad LeftStick` and `Pad RightStick` are sticks in
//! an axis and presses in a button.

use std::collections::{BTreeMap, BTreeSet};

/// The gamepad's buttons, by the names inputs use (after `Pad `): the
/// layout most PC gamepads follow.
pub const PAD_BUTTONS: [&str; 16] = [
    "A",
    "B",
    "X",
    "Y",
    "LB",
    "RB",
    "LT",
    "RT",
    "Back",
    "Start",
    "LeftStick",
    "RightStick",
    "Up",
    "Down",
    "Left",
    "Right",
];

/// The most actions a game has.
pub const MOST_ACTIONS: usize = 200;
/// The most inputs in one of an action's lists.
pub const MOST_INPUTS: usize = 16;
/// The longest an input's name is.
pub const LONGEST_INPUT: usize = 40;
/// The sticks an axis can follow.
pub const STICKS: [&str; 2] = ["Pad LeftStick", "Pad RightStick"];

/// Whether `name` could be an input's: a few printable letters, no lines.
pub fn valid_input(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= LONGEST_INPUT
        && name.chars().all(|c| !c.is_control())
}

/// How far a stick must lean before it counts: sticks rarely rest at
/// exactly zero.
pub const DEAD_ZONE: f32 = 0.15;

/// What sets an action off.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Held or not: any of its inputs down.
    Button(Vec<String>),
    /// Two numbers, across and up, each -1 to 1: from keys for each way,
    /// and from sticks.
    Axis {
        /// Keys or buttons that push left.
        left: Vec<String>,
        /// Keys or buttons that push right.
        right: Vec<String>,
        /// Keys or buttons that push down.
        down: Vec<String>,
        /// Keys or buttons that push up.
        up: Vec<String>,
        /// Sticks: `Pad LeftStick` or `Pad RightStick`.
        sticks: Vec<String>,
    },
}

impl Action {
    /// Every input that sets it off, sticks included, each once, in order.
    pub fn inputs(&self) -> Vec<&str> {
        let lists: Vec<&Vec<String>> = match self {
            Action::Button(inputs) => vec![inputs],
            Action::Axis {
                left,
                right,
                down,
                up,
                sticks,
            } => vec![left, right, down, up, sticks],
        };
        let mut all: Vec<&str> = Vec::new();
        for input in lists.into_iter().flatten() {
            if !all.contains(&input.as_str()) {
                all.push(input);
            }
        }
        all
    }
}

/// A game's actions, by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Actions(pub BTreeMap<String, Action>);

impl Default for Actions {
    /// The ready-made set: Move (W A S D, the arrows, the left stick and
    /// the pad's arrows) and Jump (Space, the pad's A).
    fn default() -> Self {
        let words = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect();
        let mut actions = BTreeMap::new();
        actions.insert(
            "Move".to_string(),
            Action::Axis {
                left: words(&["A", "Left", "Pad Left"]),
                right: words(&["D", "Right", "Pad Right"]),
                down: words(&["S", "Down", "Pad Down"]),
                up: words(&["W", "Up", "Pad Up"]),
                sticks: words(&["Pad LeftStick"]),
            },
        );
        actions.insert(
            "Jump".to_string(),
            Action::Button(words(&["Space", "Pad A"])),
        );
        Self(actions)
    }
}

impl Actions {
    /// Inputs set off by two actions at once: each input with the two
    /// actions' names, in order.
    pub fn clashes(&self) -> Vec<(String, String, String)> {
        let list: Vec<(&String, Vec<&str>)> =
            self.0.iter().map(|(name, a)| (name, a.inputs())).collect();
        let mut found = Vec::new();
        for (n, (a, a_inputs)) in list.iter().enumerate() {
            for (b, b_inputs) in &list[n + 1..] {
                for input in a_inputs {
                    if b_inputs.contains(input) {
                        found.push(((*input).to_string(), (*a).clone(), (*b).clone()));
                    }
                }
            }
        }
        found
    }
}

/// One action's state in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ActionState {
    /// Down now (an axis: not at rest).
    pub held: bool,
    /// Went down since the last tick.
    pub pressed: bool,
    /// Came up since the last tick.
    pub released: bool,
    /// An axis's two numbers: across (x, right positive) and up (y).
    pub axis: [f32; 2],
}

/// What game code sees of the input in one tick: every action's state.
/// The same all tick long, however the screen draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    actions: BTreeMap<String, ActionState>,
    /// Where the mouse points in the world, if it's over the game.
    pub pointer: Option<[f32; 2]>,
}

impl Frame {
    /// An action's state; at rest if there's no such action.
    pub fn get(&self, action: &str) -> ActionState {
        self.actions.get(action).copied().unwrap_or_default()
    }
}

/// A gamepad's sticks, x right and y up, each -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sticks {
    /// The left stick.
    pub left: [f32; 2],
    /// The right stick.
    pub right: [f32; 2],
}

/// The keyboard, mouse and gamepad as they are, fed as things happen,
/// and what changed since the last tick.
#[derive(Debug, Clone, Default)]
pub struct Devices {
    /// Inputs down now.
    down: BTreeSet<String>,
    /// Inputs that went down since the last tick, even if up again: a tap
    /// between two ticks is still a press.
    went_down: BTreeSet<String>,
    sticks: Sticks,
    /// Which actions were held at the last tick, for presses and releases.
    was_held: BTreeSet<String>,
    /// Where the mouse points in the world, if it's over the game: the
    /// last place it was, after it leaves.
    pointer: Option<[f32; 2]>,
}

impl Devices {
    /// An input (by its name) went down or up.
    pub fn set(&mut self, input: &str, down: bool) {
        if down {
            if self.down.insert(input.to_string()) {
                self.went_down.insert(input.to_string());
            }
        } else {
            self.down.remove(input);
        }
    }

    /// The gamepad's sticks are now `sticks` (at rest when none is
    /// connected). Its buttons come through [`Devices::set`].
    pub fn set_sticks(&mut self, sticks: Sticks) {
        self.sticks = sticks;
    }

    /// The mouse points at `at` in the world.
    pub fn set_pointer(&mut self, at: [f32; 2]) {
        if at.iter().all(|n| n.is_finite()) {
            self.pointer = Some(at);
        }
    }

    /// Lets everything go, as when the window loses focus: no key stays
    /// stuck down.
    pub fn release_all(&mut self) {
        self.down.clear();
        self.sticks = Sticks::default();
    }

    /// Every action's state for one tick, then forgets what changed, ready
    /// for the next.
    pub fn sample(&mut self, actions: &Actions) -> Frame {
        let mut frame = Frame::default();
        let mut held_now = BTreeSet::new();
        for (name, action) in &actions.0 {
            let state = self.state_of(action, self.was_held.contains(name));
            if state.held {
                held_now.insert(name.clone());
            }
            frame.actions.insert(name.clone(), state);
        }
        self.was_held = held_now;
        self.went_down.clear();
        frame.pointer = self.pointer;
        frame
    }

    fn any_down(&self, list: &[String]) -> bool {
        list.iter().any(|input| self.down.contains(input))
    }

    fn any_went_down(&self, list: &[String]) -> bool {
        list.iter().any(|input| self.went_down.contains(input))
    }

    fn state_of(&self, action: &Action, was_held: bool) -> ActionState {
        let (held, went, axis) = match action {
            Action::Button(inputs) => (self.any_down(inputs), self.any_went_down(inputs), [0.0; 2]),
            Action::Axis {
                left,
                right,
                down,
                up,
                sticks,
            } => {
                let way = |minus: &[String], plus: &[String]| {
                    f32::from(u8::from(self.any_down(plus)))
                        - f32::from(u8::from(self.any_down(minus)))
                };
                let mut axis = [way(left, right), way(down, up)];
                for stick in sticks {
                    let lean = match stick.as_str() {
                        "Pad LeftStick" => stick_lean(self.sticks.left),
                        "Pad RightStick" => stick_lean(self.sticks.right),
                        _ => [0.0; 2],
                    };
                    axis = [axis[0] + lean[0], axis[1] + lean[1]];
                }
                let axis = at_most_one(axis);
                let all: Vec<String> = [left, right, down, up]
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect();
                (axis != [0.0; 2], self.any_went_down(&all), axis)
            }
        };
        ActionState {
            held,
            // A tap between two ticks: pressed and released in the same tick.
            pressed: (held && !was_held) || went,
            released: (was_held && !held) || (went && !held),
            axis,
        }
    }
}

/// A stick's lean past the dead zone, rescaled so it starts at 0 there.
fn stick_lean(v: [f32; 2]) -> [f32; 2] {
    let length = v[0].hypot(v[1]);
    if !length.is_finite() || length < DEAD_ZONE {
        return [0.0; 2];
    }
    let scale = (length.min(1.0) - DEAD_ZONE) / (1.0 - DEAD_ZONE) / length;
    [v[0] * scale, v[1] * scale]
}

/// `v` shortened to length 1 if it's longer, so diagonals aren't faster.
fn at_most_one(v: [f32; 2]) -> [f32; 2] {
    let length = v[0].hypot(v[1]);
    if !length.is_finite() {
        return [0.0; 2];
    }
    if length > 1.0 {
        [v[0] / length, v[1] / length]
    } else {
        v
    }
}
