//! Screens (roadmap step 47): text, pictures and bars drawn over the game,
//! a HUD, each screen a file of its own (`hud.vscreen`, TOML) made in the
//! editor's Screen page. A screen's elements are each pinned to a corner,
//! an edge or the middle of the game's picture, an offset from there in
//! the game's pixels, so they keep their place at any resolution.
//!
//! An element's values come from the game: a text's words are Veer text,
//! so `Gold {Score.coins}` reads a single module's field each tick, and a
//! bar's value and most are Veer numbers (`Player.hp`, `Player.maxHp`).
//! The engine puts these into the game's code ([`code`]), so Veer checks
//! every name; game code can also set any element itself.

use serde::{Deserialize, Serialize};

/// A screen file's extension.
pub const EXTENSION: &str = "vscreen";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a screen file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most elements a screen may have.
pub const MOST_ELEMENTS: usize = 200;
/// The longest an element's words, value or most may be, in characters.
pub const LONGEST_WORDS: usize = 2_000;
/// The furthest an offset or size may be, in the game's pixels.
pub const FURTHEST: f32 = 10_000.0;
/// The least and most a text's size may be, in the game's pixels.
pub const TEXT_SIZE: (f32, f32) = (4.0, 400.0);

/// Why a screen file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenError(pub String);

impl std::fmt::Display for ScreenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScreenError {}

/// Where an element is pinned on the game's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)] // Each is its name.
pub enum Pin {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Pin {
    /// Every pin, in the order a list shows them.
    pub const ALL: [Pin; 9] = [
        Pin::TopLeft,
        Pin::Top,
        Pin::TopRight,
        Pin::Left,
        Pin::Middle,
        Pin::Right,
        Pin::BottomLeft,
        Pin::Bottom,
        Pin::BottomRight,
    ];

    /// Its name, as people see it.
    pub fn name(self) -> &'static str {
        match self {
            Pin::TopLeft => "Top left",
            Pin::Top => "Top",
            Pin::TopRight => "Top right",
            Pin::Left => "Left",
            Pin::Middle => "Middle",
            Pin::Right => "Right",
            Pin::BottomLeft => "Bottom left",
            Pin::Bottom => "Bottom",
            Pin::BottomRight => "Bottom right",
        }
    }

    /// Where it is across and down: 0 at the start (left, top), 1 in the
    /// middle, 2 at the end (right, bottom).
    fn share(self) -> [u8; 2] {
        let across = match self {
            Pin::TopLeft | Pin::Left | Pin::BottomLeft => 0,
            Pin::Top | Pin::Middle | Pin::Bottom => 1,
            Pin::TopRight | Pin::Right | Pin::BottomRight => 2,
        };
        let down = match self {
            Pin::TopLeft | Pin::Top | Pin::TopRight => 0,
            Pin::Left | Pin::Middle | Pin::Right => 1,
            Pin::BottomLeft | Pin::Bottom | Pin::BottomRight => 2,
        };
        [across, down]
    }
}

/// What an element shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Shows {
    /// Words, as Veer text: `{…}` reads a single module's field.
    Text {
        /// The words.
        words: String,
        /// How tall its letters are, in the game's pixels.
        text_size: f32,
        /// Its colour: red, green, blue, see-through, 0 to 1.
        colour: [f32; 4],
    },
    /// A picture, by its look key (as a sprite's), or a piece of one.
    Picture {
        /// The picture's key, empty for none yet.
        picture: String,
        /// A piece of it, by name, if not the whole picture.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        piece: Option<String>,
    },
    /// A bar filled as far as its value is of its most.
    Bar {
        /// Its value, as Veer: `Player.hp`. Empty for one set by code.
        value: String,
        /// Its most, as Veer: `Player.maxHp`, or a number.
        most: String,
        /// The filled part's colour.
        fill: [f32; 4],
        /// The empty part's colour.
        back: [f32; 4],
    },
}

/// One element of a screen. (Its kind's fields sit beside its own, so
/// fields a file has that no kind knows are passed over rather than
/// refused.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// Its name: game code names it `ScreenPart.Hud.Gold`.
    pub name: String,
    /// Where it's pinned.
    #[serde(default)]
    pub pin: Pin,
    /// How far from its pin, across and down, in the game's pixels.
    #[serde(default)]
    pub offset: [f32; 2],
    /// Its size, across and down, in the game's pixels: a picture's or a
    /// bar's (a text sizes itself).
    #[serde(default = "small")]
    pub size: [f32; 2],
    /// What it shows.
    #[serde(flatten)]
    pub shows: Shows,
}

fn small() -> [f32; 2] {
    [48.0, 8.0]
}

impl Element {
    /// A new text, `name`, at the top left.
    pub fn text(name: &str) -> Self {
        Self {
            name: name.to_string(),
            pin: Pin::TopLeft,
            offset: [8.0, 8.0],
            size: [64.0, 10.0],
            shows: Shows::Text {
                words: "Words".to_string(),
                text_size: 10.0,
                colour: [1.0, 1.0, 1.0, 1.0],
            },
        }
    }

    /// A new picture, `name`, at the top left.
    pub fn picture(name: &str) -> Self {
        Self {
            name: name.to_string(),
            pin: Pin::TopLeft,
            offset: [8.0, 8.0],
            size: [16.0, 16.0],
            shows: Shows::Picture {
                picture: String::new(),
                piece: None,
            },
        }
    }

    /// A new bar, `name`, at the top left.
    pub fn bar(name: &str) -> Self {
        Self {
            name: name.to_string(),
            pin: Pin::TopLeft,
            offset: [8.0, 8.0],
            size: [60.0, 6.0],
            shows: Shows::Bar {
                value: String::new(),
                most: "100".to_string(),
                fill: [0.9, 0.33, 0.3, 1.0],
                back: [0.23, 0.08, 0.08, 1.0],
            },
        }
    }

    /// Its box on a picture `resolution` game pixels: its top-left corner
    /// and size, in the game's pixels from the picture's top-left. A text's
    /// size is `text_size` (as laid out), the others' their own. The
    /// element's corner lines up with its pin: a top-right one's top-right
    /// corner is its offset in from the picture's top-right.
    pub fn placed(&self, resolution: [u32; 2], text_size: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let size = match self.shows {
            Shows::Text { .. } => text_size,
            _ => self.size,
        };
        let [across, down] = self.pin.share();
        let [w, h] = [resolution[0] as f32, resolution[1] as f32];
        // Offsets point inward from an edge, and are as written from the
        // middle.
        let x = match across {
            0 => self.offset[0],
            2 => w - self.offset[0] - size[0],
            _ => w / 2.0 + self.offset[0] - size[0] / 2.0,
        };
        let y = match down {
            0 => self.offset[1],
            2 => h - self.offset[1] - size[1],
            _ => h / 2.0 + self.offset[1] - size[1] / 2.0,
        };
        ([x, y], size)
    }
}

/// A screen: its elements, drawn in order, the last on top.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Screen {
    /// Its elements.
    pub elements: Vec<Element>,
}

impl Screen {
    /// `base`, or `base2`, `base3`… whichever none of its elements is
    /// called.
    pub fn free_name(&self, base: &str) -> String {
        (1..)
            .map(|n| {
                if n == 1 {
                    base.to_string()
                } else {
                    format!("{base}{n}")
                }
            })
            .find(|n| !self.elements.iter().any(|e| e.name == *n))
            .unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    #[serde(default, rename = "element")]
    elements: Vec<Element>,
}

/// A screen's file text.
pub fn write(screen: &Screen) -> String {
    toml::to_string(&File {
        format: FORMAT,
        elements: screen.elements.clone(),
    })
    .unwrap_or_default()
}

/// A screen file's text read, or why it can't be: damaged, newer, too big,
/// an element with a name game code can't use or one used twice, words too
/// long, or numbers that aren't real or are out of range.
pub fn read(text: &str) -> Result<Screen, ScreenError> {
    let fail = |why: String| Err(ScreenError(why));
    if text.len() > MAX_BYTES {
        return fail("it's bigger than 1 MB".to_string());
    }
    let file: File =
        toml::from_str(text).map_err(|e| ScreenError(format!("it's damaged: {}", e.message())))?;
    if file.format > FORMAT {
        return fail("it was made by a newer Veer".to_string());
    }
    if file.elements.len() > MOST_ELEMENTS {
        return fail(format!("it has more than {MOST_ELEMENTS} elements"));
    }
    let mut seen: Vec<&str> = Vec::new();
    for element in &file.elements {
        let name = element.name.as_str();
        if !crate::bridge::usable_action(name) {
            return fail(format!(
                "an element is called \"{name}\", which game code can't use as a name"
            ));
        }
        if seen.contains(&name) {
            return fail(format!("two elements are called {name}"));
        }
        seen.push(name);
        let numbers = element.offset.iter().chain(element.size.iter());
        if numbers
            .clone()
            .any(|v| !v.is_finite() || v.abs() > FURTHEST)
        {
            return fail(format!("{name}'s place or size is out of range"));
        }
        let long = match &element.shows {
            Shows::Text {
                words,
                text_size,
                colour,
            } => {
                if !(TEXT_SIZE.0..=TEXT_SIZE.1).contains(text_size) || !colour_ok(colour) {
                    return fail(format!("{name}'s size or colour is out of range"));
                }
                words.chars().count()
            }
            Shows::Picture { picture, piece } => {
                picture.chars().count() + piece.as_ref().map_or(0, |p| p.chars().count())
            }
            Shows::Bar {
                value,
                most,
                fill,
                back,
            } => {
                if !colour_ok(fill) || !colour_ok(back) {
                    return fail(format!("{name}'s colours are out of range"));
                }
                value.chars().count().max(most.chars().count())
            }
        };
        if long > LONGEST_WORDS {
            return fail(format!("{name}'s words are too long"));
        }
    }
    Ok(Screen {
        elements: file.elements,
    })
}

fn colour_ok(colour: &[f32; 4]) -> bool {
    colour
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
}

/// Veer code reading every screen's values each tick, for the hidden file
/// a project's code is loaded through: a single module whose `update`
/// sets each text with words reading the game (`{…}`) and each bar with a
/// value, through game code's `Screens`. `screens` are each screen's name
/// (as `ScreenFile` names it) and the screen. Each line written is noted
/// with the screen and element it's for, so a mistake Veer finds there can
/// be said as the element's: the lines, counted from 1 within the text.
pub fn code(screens: &[(String, Screen)]) -> (String, Vec<(usize, String, String)>) {
    let mut text = String::from(
        "import Screens, ScreenPart from \"game\";\n\nsingle module ScreenValues {\n    update {\n",
    );
    let mut lines = Vec::new();
    let mut line = 5;
    for (screen, shown) in screens {
        for element in &shown.elements {
            let part = format!("ScreenPart.{screen}.{}", element.name);
            let set = match &element.shows {
                Shows::Text { words, .. } if words.contains('{') => Some(format!(
                    "Screens.setText({part}, \"{}\");",
                    veer_text(words)
                )),
                Shows::Bar { value, most, .. } if !value.trim().is_empty() => {
                    let most = if most.trim().is_empty() {
                        "1"
                    } else {
                        most.trim()
                    };
                    Some(format!(
                        "Screens.setBar({part}, {}, {});",
                        one_line(value.trim()),
                        one_line(most)
                    ))
                }
                _ => None,
            };
            if let Some(set) = set {
                text.push_str("        ");
                text.push_str(&set);
                text.push('\n');
                lines.push((line, screen.clone(), element.name.clone()));
                line += 1;
            }
        }
    }
    text.push_str("    }\n}\n");
    (text, lines)
}

/// Words as they go between Veer's quotes, on one line.
fn veer_text(words: &str) -> String {
    one_line(words).replace('\\', "\\\\").replace('"', "\\\"")
}

/// `words` on one line.
fn one_line(words: &str) -> String {
    words.replace(['\n', '\r'], " ")
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
