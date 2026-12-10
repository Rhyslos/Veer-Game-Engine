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
//!
//! A bone may reach for another (its `reach`): it and its parent turn so
//! its end holds a grip on the other bone, its elbow (its joint) bending
//! the way set. Two arms hold a gun wherever game code points it.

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
    /// What it reaches for: none if it only turns as set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
}

/// Which way an elbow bends: up is anticlockwise of the line from the
/// shoulder to the grip, down clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bend {
    /// Anticlockwise of the line from the shoulder to the grip.
    Up,
    /// Clockwise of it.
    #[default]
    Down,
}

/// A bone reaching for another: it and its parent turn so its end holds
/// the grip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    /// The bone held, by name.
    pub bone: String,
    /// Where on it, in its pixels: along its way from its joint, then
    /// across (up of it).
    #[serde(default)]
    pub grip: [f32; 2],
    /// Which way the elbow bends.
    #[serde(default)]
    pub bend: Bend,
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
            reach: None,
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
    /// parent is missing hangs on the entity. Then each bone that reaches
    /// turns, with its parent, to hold its grip, in the list's order.
    pub fn pose(&self, turns: &HashMap<String, f32>) -> Vec<Placed> {
        let mut placed = self.placed(turns);
        if self.bones.iter().all(|b| b.reach.is_none()) {
            return placed;
        }
        let mut turns = turns.clone();
        for at in 0..self.bones.len() {
            if let Some(reached) = self.reaching(at, &placed) {
                for (name, turn) in reached {
                    turns.insert(name, turn);
                }
                placed = self.placed(&turns);
            }
        }
        placed
    }

    /// Where the grip of the bone at `at` is, placed so, if it reaches
    /// for a bone that's there.
    pub fn grip(&self, at: usize, placed: &[Placed]) -> Option<[f32; 2]> {
        let reach = self.bones.get(at)?.reach.as_ref()?;
        let held = placed.get(self.find(&reach.bone)?)?;
        let off = turned(reach.grip, held.angle);
        Some([held.start[0] + off[0], held.start[1] + off[1]])
    }

    /// The turns that make the bone at `at` hold its grip: its own and
    /// its parent's, from their parents' ways. None if it reaches for
    /// nothing there, or for a bone that hangs below the ones that turn.
    fn reaching(&self, at: usize, placed: &[Placed]) -> Option<Vec<(String, f32)>> {
        let bone = &self.bones[at];
        let reach = bone.reach.as_ref()?;
        let held = self.find(&reach.bone)?;
        let parent = bone.parent.as_deref().and_then(|p| self.find(p));
        if self.is_below(held, parent.unwrap_or(at)) {
            return None;
        }
        let grip = self.grip(at, placed)?;
        let hand = placed[at];
        let Some(upper) = parent else {
            // No parent: the bone only points at the grip.
            let way = angle_to(hand.start, grip)?;
            let from = hand.angle - turn_of(bone, &hand, placed, self);
            return Some(vec![(bone.name.clone(), way - from)]);
        };
        let shoulder = placed[upper];
        let up_bone = &self.bones[upper];
        let parent_way = shoulder.angle - turn_of(up_bone, &shoulder, placed, self);
        // The elbow sits at the hand's joint: its distance from the
        // shoulder and its angle off the upper bone's way stay as they are.
        let a = (bone.joint[0].powi(2) + bone.joint[1].powi(2)).sqrt();
        let off = bone.joint[1].atan2(bone.joint[0]).to_degrees();
        let b = bone.length;
        let to = [grip[0] - shoulder.start[0], grip[1] - shoulder.start[1]];
        let d = (to[0].powi(2) + to[1].powi(2))
            .sqrt()
            .clamp((a - b).abs(), a + b);
        let toward = angle_to(shoulder.start, grip).unwrap_or(shoulder.angle);
        let elbow_way = if a > f32::EPSILON && d > f32::EPSILON {
            let cos = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
            let bend = cos.acos().to_degrees();
            match reach.bend {
                Bend::Up => toward + bend,
                Bend::Down => toward - bend,
            }
        } else {
            toward
        };
        let upper_angle = elbow_way - off;
        let elbow_at = turned([a, 0.0], elbow_way);
        let elbow = [
            shoulder.start[0] + elbow_at[0],
            shoulder.start[1] + elbow_at[1],
        ];
        let hand_angle = angle_to(elbow, grip).unwrap_or(upper_angle);
        Some(vec![
            (up_bone.name.clone(), upper_angle - parent_way),
            (bone.name.clone(), hand_angle - upper_angle),
        ])
    }

    fn placed(&self, turns: &HashMap<String, f32>) -> Vec<Placed> {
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

    /// Every bone placed as the file has it, with no turns from game code
    /// and no reaching: the skeleton's own pose, in which every picture
    /// stands as drawn.
    pub fn rest(&self) -> Vec<Placed> {
        self.placed(&HashMap::new())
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

/// The way from `from` to `to`, in degrees anticlockwise from right:
/// none if they're the same point.
fn angle_to(from: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    (x.abs() > f32::EPSILON || y.abs() > f32::EPSILON).then(|| y.atan2(x).to_degrees())
}

/// The turn `bone` was placed with: its angle less its parent's way.
fn turn_of(bone: &Bone, at: &Placed, placed: &[Placed], skeleton: &Skeleton) -> f32 {
    let way = bone
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .and_then(|p| placed.get(p))
        .map_or(0.0, |p| p.angle);
    at.angle - way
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
        if let Some(reach) = &bone.reach {
            let held = &reach.bone;
            let Some(found) = skeleton.find(held) else {
                return fail(format!(
                    "the bone `{name}` reaches for `{held}`, which isn't there"
                ));
            };
            if !reach
                .grip
                .iter()
                .all(|n| n.is_finite() && n.abs() <= FURTHEST)
            {
                return fail(format!(
                    "the bone `{name}` has a grip that's too far or not a number"
                ));
            }
            let turning = bone
                .parent
                .as_deref()
                .and_then(|p| skeleton.find(p))
                .unwrap_or(at);
            if skeleton.is_below(found, turning) {
                return fail(format!(
                    "the bone `{name}` reaches for `{held}`, which hangs below the arm that reaches: it would chase itself"
                ));
            }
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
