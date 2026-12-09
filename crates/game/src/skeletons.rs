//! Skeletons: a tree of bones with pictures hung on them, each a file of
//! its own (`soldier.vskeleton`, TOML) made on the editor's Skeleton page
//! and put on an entity by its Skeleton component. Turning a bone turns
//! everything below it in the tree, pictures and all: a gun arm turns at
//! its shoulder, and the hand on it goes along.
//!
//! Everything in a skeleton is in the game's pixels, with up as up: a
//! bone's joint is where it starts, on its parent (the first bones' on the
//! entity's place), and it points along its turn, anticlockwise from its
//! parent's way. A bone's picture is pinned to its joint by one of the
//! picture's own pixels (its pin, from the picture's top left, down as
//! down). In the skeleton's own pose every picture stands as it's drawn;
//! turning a bone from there turns its picture by as much. Bones are drawn
//! in the file's order, the last in front.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A skeleton file's extension.
pub const EXTENSION: &str = "vskeleton";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a skeleton file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most bones a skeleton may have.
pub const MOST_BONES: usize = 200;
/// The furthest a joint, pin or length may be, in the game's pixels.
pub const FURTHEST: f32 = 10_000.0;

/// Why a skeleton file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonError(pub String);

impl std::fmt::Display for SkeletonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SkeletonError {}

/// One bone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    /// Its name: game code names it `Bone.Soldier.Gun`.
    pub name: String,
    /// The bone it hangs from, by name: none for one on the entity itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Where it starts, in its parent's pixels: across its parent's way,
    /// then up from it (on the entity: right and up from its place).
    #[serde(default)]
    pub joint: [f32; 2],
    /// How long it is, in pixels: where its children usually start, and
    /// what's drawn of it on the Skeleton page.
    #[serde(default = "standard_length")]
    pub length: f32,
    /// Which way it points, in degrees anticlockwise from its parent's way
    /// (from right, on the entity).
    #[serde(default)]
    pub turn: f32,
    /// The picture hung on it, by its key: none if empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// The piece of the picture shown: the whole picture if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<String>,
    /// The picture's pixel that sits on the joint, from its top left
    /// (across, then down).
    #[serde(default)]
    pub pin: [f32; 2],
}

fn standard_length() -> f32 {
    16.0
}

impl Bone {
    /// A bone called `name` hanging from `parent`, at its parent's end.
    pub fn new(name: &str, parent: Option<&Bone>) -> Self {
        Self {
            name: name.to_string(),
            parent: parent.map(|p| p.name.clone()),
            joint: parent.map_or([0.0, 0.0], |p| [p.length, 0.0]),
            length: standard_length(),
            turn: if parent.is_some() { 0.0 } else { 90.0 },
            picture: String::new(),
            piece: None,
            pin: [0.0, 0.0],
        }
    }
}

/// A skeleton: its bones, in the order they're drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    /// Its bones, the first drawn first.
    pub bones: Vec<Bone>,
}

/// A bone placed: where it starts and ends and which way it points, in
/// the entity's pixels (up as up), before the entity is moved, turned or
/// mirrored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Its joint.
    pub start: [f32; 2],
    /// Its end.
    pub end: [f32; 2],
    /// Its way, in degrees anticlockwise from right.
    pub angle: f32,
}

/// A point turned `degrees` anticlockwise.
pub fn turned(point: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        point[0] * cos - point[1] * sin,
        point[0] * sin + point[1] * cos,
    ]
}

impl Skeleton {
    /// Where the bone called `name` is in the list.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// Every bone placed, in the list's order, with `turns` (by name) in
    /// place of the file's own: a bone's turn, from game code. A bone whose
    /// parent is missing hangs on the entity.
    pub fn pose(&self, turns: &HashMap<String, f32>) -> Vec<Placed> {
        let mut placed: Vec<Option<Placed>> = vec![None; self.bones.len()];
        for at in 0..self.bones.len() {
            self.place(at, turns, &mut placed, 0);
        }
        placed
            .into_iter()
            .map(|p| {
                p.unwrap_or(Placed {
                    start: [0.0, 0.0],
                    end: [0.0, 0.0],
                    angle: 0.0,
                })
            })
            .collect()
    }

    fn place(
        &self,
        at: usize,
        turns: &HashMap<String, f32>,
        placed: &mut [Option<Placed>],
        depth: usize,
    ) -> Placed {
        if let Some(done) = placed[at] {
            return done;
        }
        let bone = &self.bones[at];
        let parent = bone
            .parent
            .as_deref()
            .and_then(|name| self.find(name))
            .filter(|_| depth < self.bones.len());
        let (origin, way) = match parent {
            Some(p) => {
                let up = self.place(p, turns, placed, depth + 1);
                (up.start, up.angle)
            }
            None => ([0.0, 0.0], 0.0),
        };
        let offset = turned(bone.joint, way);
        let start = [origin[0] + offset[0], origin[1] + offset[1]];
        let angle = way + turns.get(&bone.name).copied().unwrap_or(bone.turn);
        let reach = turned([bone.length, 0.0], angle);
        let done = Placed {
            start,
            end: [start[0] + reach[0], start[1] + reach[1]],
            angle,
        };
        placed[at] = Some(done);
        done
    }

    /// Every bone placed as the file has it, with no turns from game code:
    /// the skeleton's own pose, in which every picture stands as drawn.
    pub fn rest(&self) -> Vec<Placed> {
        self.pose(&HashMap::new())
    }

    /// Whether `bone` is `under` or hangs below it, however far down.
    pub fn is_below(&self, bone: usize, under: usize) -> bool {
        let mut at = Some(bone);
        for _ in 0..=self.bones.len() {
            let Some(now) = at else {
                return false;
            };
            if now == under {
                return true;
            }
            at = self.bones[now].parent.as_deref().and_then(|n| self.find(n));
        }
        false
    }

    /// A name for a new bone, `Bone` or `Bone2` and so on, not yet used.
    pub fn free_name(&self, wanted: &str) -> String {
        let wanted = if wanted.is_empty() { "Bone" } else { wanted };
        if self.find(wanted).is_none() {
            return wanted.to_string();
        }
        (2..)
            .map(|n| format!("{wanted}{n}"))
            .find(|name| self.find(name).is_none())
            .unwrap_or_default()
    }
}

/// Where a bone's picture's feet (its bottom middle) are, in the entity's
/// pixels: the picture `size` pixels big, pinned to the bone's joint by
/// `pin`, and turned `turn` degrees from how it's drawn (how far its bone
/// has turned from the skeleton's own pose).
pub fn picture_feet(placed: &Placed, pin: [f32; 2], size: [f32; 2], turn: f32) -> [f32; 2] {
    let to_feet = [size[0] / 2.0 - pin[0], -(size[1] - pin[1])];
    let along = turned(to_feet, turn);
    [placed.start[0] + along[0], placed.start[1] + along[1]]
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    #[serde(default, rename = "bone")]
    bones: Vec<Bone>,
}

/// A skeleton's text, as its file holds it.
pub fn write(skeleton: &Skeleton) -> String {
    toml::to_string(&File {
        format: FORMAT,
        bones: skeleton.bones.clone(),
    })
    .unwrap_or_default()
}

/// A skeleton file's text read, or why it can't be: damaged, newer, too
/// big, a bone with a name game code can't use or one used twice, a
/// parent that isn't there or that hangs below the bone itself, or numbers
/// that aren't real or are too far.
pub fn read(text: &str) -> Result<Skeleton, SkeletonError> {
    let fail = |why: String| Err(SkeletonError(why));
    if text.len() > MAX_BYTES {
        return fail("it's bigger than 1 MB".to_string());
    }
    let file: File = toml::from_str(text)
        .map_err(|e| SkeletonError(format!("it's damaged: {}", e.message())))?;
    if file.format > FORMAT {
        return fail("it was made by a newer Veer".to_string());
    }
    if file.bones.len() > MOST_BONES {
        return fail(format!("it has more than {MOST_BONES} bones"));
    }
    let skeleton = Skeleton { bones: file.bones };
    for (at, bone) in skeleton.bones.iter().enumerate() {
        let name = bone.name.as_str();
        if !crate::bridge::usable_action(name) {
            return fail(format!(
                "the bone `{name}` has a name game code can't use: letters and digits, starting with a letter"
            ));
        }
        if skeleton.find(name) != Some(at) {
            return fail(format!("two bones are called `{name}`"));
        }
        let numbers = [
            bone.joint[0],
            bone.joint[1],
            bone.length,
            bone.pin[0],
            bone.pin[1],
        ];
        if numbers.iter().any(|n| !n.is_finite() || n.abs() > FURTHEST)
            || bone.length < 0.0
            || !bone.turn.is_finite()
        {
            return fail(format!(
                "the bone `{name}` has a number that's too far or not a number"
            ));
        }
        if let Some(parent) = &bone.parent {
            let Some(up) = skeleton.find(parent) else {
                return fail(format!(
                    "the bone `{name}` hangs from `{parent}`, which isn't there"
                ));
            };
            if skeleton.is_below(up, at) {
                return fail(format!(
                    "the bone `{name}` hangs below itself, through `{parent}`"
                ));
            }
        }
    }
    Ok(skeleton)
}

/// A skeleton on an entity: which file, and the turns and pieces game
/// code gave its bones, by name, in place of the file's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnEntity {
    /// The skeleton file's key.
    pub file: String,
    /// Bones turned by game code.
    pub turns: HashMap<String, f32>,
    /// The pieces of their pictures bones show, set by game code: none
    /// for the whole picture.
    pub pieces: HashMap<String, Option<String>>,
}

impl OnEntity {
    /// The piece of its picture `bone` shows on this entity: game code's,
    /// or the file's.
    pub fn piece<'a>(&'a self, bone: &'a Bone) -> Option<&'a str> {
        match self.pieces.get(&bone.name) {
            Some(set) => set.as_deref(),
            None => bone.piece.as_deref(),
        }
    }
}
