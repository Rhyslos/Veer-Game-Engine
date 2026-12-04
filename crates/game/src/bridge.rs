//! The bridge between game code and the engine. Game code runs on Luau,
//! the language Veer's compiler turns `.vr` files into, and reaches the
//! engine only through one fixed list of calls ([`CALLS`]), all in the
//! `engine` table: its entities, their transforms and looks, the clips
//! their looks play and the frame events heard, the tiles of their tile
//! maps, the input's actions, the game's clock, and seeded random numbers.
//!
//! Same inputs, same game: game code runs once a tick, never sees the
//! computer's clock, gets its random numbers from a seed, and has none of
//! Luau's libraries that would let it reach the computer (files, the
//! system's time, its own random numbers, memory counts).
//!
//! Game code written in Luau defines `start()`, run before the first tick,
//! and `tick()`, run every tick; either can be left out. Game code written
//! in Veer ([`Bridge::veer`]) is turned into Luau by Veer's translator and
//! run on Veer's runtime: its top of the file runs first, then one of
//! Veer's frames each tick, `delta` always one tick long. Its random
//! numbers are the engine's, and what it prints is kept
//! ([`Bridge::take_printed`]).

use crate::TICKS_PER_SECOND;
use crate::clips::{Clips, Facing, Ways};
use crate::input::Frame;
use crate::random::Random;
use crate::world::{EntityId, World};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use veer::mlua::{self, Function, Lua, LuaOptions, StdLib, Value, VmState};

/// Every call game code can make, by name, in the `engine` table: this
/// list, and nothing else. A call is added here with the feature that
/// needs it, never taken away.
pub const CALLS: &[&str] = &[
    // Entities.
    "entities",
    "find",
    "exists",
    "name",
    "parent",
    "children",
    // Transforms, relative to the parent for a child.
    "position",
    "set_position",
    "rotation",
    "set_rotation",
    "scale",
    "set_scale",
    "flipped",
    "set_flipped",
    // Looks.
    "tint",
    "set_tint",
    "piece",
    "set_piece",
    // Clips a look plays, and the events of the frames shown.
    "clip",
    "set_clip",
    "clip_look",
    "set_clip_look",
    "facing",
    "set_facing",
    "heard",
    // Tile maps: a cell's tile, read and painted, and the cell a world
    // point is in.
    "tile",
    "set_tile",
    "cell_at",
    // Colliders: what blocks at a point in the world, and moving an
    // entity against them.
    "collider_at",
    "move_by",
    "drop_down",
    // Cameras: shaking one.
    "shake",
    // Rays: the first collider along a line.
    "ray",
    // A collider's layers, one bit each (layer 1 the lowest), read and set.
    "layers",
    "set_layers",
    // Input actions.
    "held",
    "pressed",
    "released",
    "axis",
    // The game's clock.
    "time",
    "delta",
    "tick",
    // Random numbers.
    "random",
    "random_int",
];

/// The game's pixels a world unit unless its settings say otherwise.
const PIXELS_PER_UNIT: f32 = 16.0;

/// The longest one tick's game code may take before it's stopped, so a
/// loop that never ends can't freeze Veer.
const TIME_LIMIT: Duration = Duration::from_secs(1);

/// How many of Luau's stops (each call and loop round) go by between two
/// looks at the clock for [`TIME_LIMIT`].
const CLOCK_EVERY: u32 = 1024;

/// The most memory game code may hold, in bytes.
const MEMORY_LIMIT: usize = 256 * 1024 * 1024;

/// Entity numbers as game code sees them: slot + generation × 2²⁴, exact
/// in Luau's numbers. Slots past 2²⁴ (16 million entities) aren't seen.
const SLOT_BITS: u32 = 24;
/// Generations are kept modulo 2²⁹, so the number stays below 2⁵³.
const GENERATION_MODULO: u64 = 1 << 29;

/// Something wrong with game code: it didn't read, or a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError(pub String);

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScriptError {}

impl From<mlua::Error> for ScriptError {
    fn from(error: mlua::Error) -> Self {
        // The first line says what went wrong; the trail of calls after it
        // says where, when the first line doesn't.
        let text = error.to_string();
        let mut lines = text.lines().map(str::trim);
        let first = lines.next().unwrap_or("game code failed");
        let first = ["syntax error: ", "runtime error: "]
            .iter()
            .find_map(|p| first.strip_prefix(p))
            .unwrap_or(first);
        let place = lines
            .filter(|l| !l.starts_with('[') && !l.starts_with("stack traceback"))
            .find_map(|l| l.split(": in ").next())
            .filter(|at| !first.starts_with(at));
        Self(match place {
            Some(at) => format!("{at}: {first}"),
            None => first.to_string(),
        })
    }
}

/// What game code works on during a tick: the engine's side of the calls.
struct Context {
    world: World,
    frame: Frame,
    tick: u64,
    random: Random,
    changed: BTreeSet<EntityId>,
    /// Ticks a second, from the game's settings.
    ticks_per_second: u32,
    /// The project's clips files, by ID.
    clips: BTreeMap<String, Clips>,
    /// The frame events each entity heard this tick: those of the frames
    /// its clip came to show since the last tick.
    heard: BTreeMap<EntityId, Vec<String>>,
    /// The game's pixels a world unit, which a tile map's cells are
    /// measured against.
    per_unit: f32,
}

impl Context {
    /// One tick's length, in seconds.
    fn delta(&self) -> f64 {
        1.0 / f64::from(self.ticks_per_second)
    }

    /// The game's time at this tick, in seconds.
    fn time(&self) -> f64 {
        self.tick as f64 * self.delta()
    }

    /// Finds the frame events heard this tick: for each look playing a
    /// clip, the events of the frames it came to show after the last
    /// tick, up to this one (its first frame's too, if it started at or
    /// after the last tick).
    fn hear(&mut self) {
        self.heard.clear();
        // Both worked out the same way, so a frame is never heard twice.
        let now = self.time();
        let before = self.tick.saturating_sub(1) as f64 * self.delta();
        for (id, entity) in self.world.iter() {
            let Some(playing) = entity.look.as_ref().and_then(|l| l.clips.as_ref()) else {
                continue;
            };
            let Some(clip) = self
                .clips
                .get(&playing.file)
                .and_then(|c| c.clip(&playing.clip))
            else {
                continue;
            };
            if clip.events.is_empty() {
                continue;
            }
            let count = clip.frames(playing.facing).len();
            let after = (playing.started < before).then_some(before - playing.started);
            let shown = clip.frames_between(after, now - playing.started, count);
            let names: Vec<String> = shown
                .iter()
                .flat_map(|frame| {
                    clip.events
                        .iter()
                        .filter(move |e| e.frame as usize == frame + 1)
                        .map(|e| e.name.clone())
                })
                .collect();
            if !names.is_empty() {
                self.heard.insert(id, names);
            }
        }
    }
}

/// The name of game code's library from the engine, as Veer code imports it:
/// `import Input, Action from "game";`.
pub const LIBRARY: &str = "game";

/// What the engine gives game code as Veer's host: its library, `game`, and
/// `entity` in every module it puts on an entity.
pub fn host() -> veer::project::Host {
    veer::project::Host {
        library: LIBRARY.to_string(),
        fields: vec![("entity".to_string(), "Entity".to_string())],
    }
}

/// The engine's side of game code's library, in Luau (see `host.luau`).
const HOST: &str = include_str!("host.luau");

/// An option standing in for the game's actions when it has none Veer can
/// use, so `Action` and `Input` are always there to import.
const NO_ACTIONS: &str = "NoActionsYet";

/// Whether `name` can be one of `Action`'s options in Veer: a name, and
/// not one of Veer's own words. Veer's translator decides, so the engine
/// never keeps a list of its own that could fall behind. The same goes
/// for the game's clips', looks' and frame events' names.
pub fn usable_action(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && veer::translate(&format!("state Action = [{name}];\nend\n")).is_ok()
}

/// The game's own names from its clips files, each sorted and named once:
/// its clips', looks' and frame events'.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ClipNames {
    /// Every clip's name.
    pub clips: Vec<String>,
    /// Every clips file's looks' names.
    pub looks: Vec<String>,
    /// Every frame event's name.
    pub events: Vec<String>,
}

impl ClipNames {
    /// The names in `files`.
    pub fn of<'a>(files: impl IntoIterator<Item = &'a Clips>) -> Self {
        let mut clips = BTreeSet::new();
        let mut looks = BTreeSet::new();
        let mut events = BTreeSet::new();
        for file in files {
            for clip in &file.clips {
                clips.insert(clip.name.clone());
                events.extend(clip.events.iter().map(|e| e.name.clone()));
            }
            looks.extend(file.looks.iter().map(|l| l.name.clone()));
        }
        Self {
            clips: clips.into_iter().collect(),
            looks: looks.into_iter().collect(),
            events: events.into_iter().collect(),
        }
    }
}

/// The options of a state of the game's `names`: those Veer can use
/// ([`usable_action`]), or `none` standing in when there are none, so the
/// state is always there.
fn options<'a>(names: &'a [String], none: &'a str) -> String {
    let mut usable: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| usable_action(n))
        .collect();
    if usable.is_empty() {
        usable.push(none);
    }
    usable.join(", ")
}

/// The facings, as `Facing`'s options name them.
fn facing_word(facing: Facing) -> String {
    format!("{facing:?}")
}

/// The facing `word` names, if it's one.
fn facing_named(word: &str) -> Option<Facing> {
    Facing::of(Ways::Eight)
        .iter()
        .copied()
        .find(|f| facing_word(*f) == word)
}

/// Game code's library, `game.vr`, for a game with these `actions`, these
/// names from its clips files and these `tiles` (the pieces of its tile
/// maps' pictures, by name): an entity's parts (its place, and the clip
/// its look plays, the look it's shown in and the way it faces, the frame
/// events it heard, and its tile map's tiles and cells), the game's
/// actions, clips, looks, frame events and tiles as states, the ways to
/// face, what blocks at a point (`Collider`, `Colliders`), and `Input`.
/// Its methods
/// are stand-ins for running outside the engine; the engine's own take
/// their place (`host.luau`). Names Veer can't use ([`usable_action`])
/// are left out; every state and `Input` are there even when none is
/// left.
pub fn library(actions: &[String], clips: &ClipNames, tiles: &[String]) -> String {
    let facings: Vec<String> = Facing::of(Ways::Eight)
        .iter()
        .map(|f| facing_word(*f))
        .collect();
    format!(
        "-- Game code's library, made by the engine (docs/game-code.md).\n\
         \n\
         -- The game's clips, their looks and their frame events, as named in\n\
         -- its clips files, and the ways a clip can face.\n\
         export state Clip = [{}];\n\
         export state Look = [{}];\n\
         export state FrameEvent = [{}];\n\
         export state Facing = [{}];\n\
         \n\
         -- The game's tiles: the pieces of its tile maps' pictures, by name.\n\
         export state Tile = [{}];\n\
         \n\
         -- The entity a module is put on: every module's `entity`.\n\
         export module Entity {{\n\
         \x20   has {{\n\
         \x20       Vector2 position: [0, 0];\n\
         \x20       float turn: 0;\n\
         \x20       float size: 1;\n\
         \x20       bool mirrored: false;\n\
         \x20       Clip clip: nothing;\n\
         \x20       Look look: nothing;\n\
         \x20       Facing facing: Facing.Right;\n\
         \x20       Array(int) layers: [1];\n\
         \x20   }}\n\
         \x20   method bool heard(FrameEvent frameEvent) {{ return false; }}\n\
         \x20   method Tile tileAt(Vector2 cell) {{ return nothing; }}\n\
         \x20   method setTile(Vector2 cell, Tile tile) {{ }}\n\
         \x20   method Vector2 cellAt(Vector2 point) {{ return [0, 0]; }}\n\
         \x20   method move(Vector2 distance) {{ }}\n\
         \x20   method bool isOnGround() {{ return false; }}\n\
         \x20   method bool hitWall() {{ return false; }}\n\
         \x20   method bool hitCeiling() {{ return false; }}\n\
         \x20   method dropDown() {{ }}\n\
         \x20   method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) {{ return nothing; }}\n\
         }}\n\
         \n\
         -- What blocks at a point: solid from every side, or one-way (solid\n\
         -- only from above).\n\
         export state Collider = [Solid, OneWay];\n\
         \n\
         -- How a line trace meets one-way platforms and lines of ground.\n\
         export state TraceOneWay = [FromAbove, Always, Never];\n\
         \n\
         -- What a line trace hit first: where, which way the surface faces, and\n\
         -- how far along; its `entity` is the one whose collider it hit.\n\
         export module Hit {{\n\
         \x20   has {{\n\
         \x20       Vector2 point: [0, 0];\n\
         \x20       Vector2 normal: [0, 0];\n\
         \x20       float distance: 0;\n\
         \x20   }}\n\
         }}\n\
         \n\
         -- The game's camera: what it looks through.\n\
         export single module Camera {{\n\
         \x20   method shake(float intensity, float seconds, Entity camera: nothing) {{ }}\n\
         }}\n\
         \n\
         export single module Colliders {{\n\
         \x20   method Collider at(Vector2 point) {{ return nothing; }}\n\
         \x20   method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) {{ return nothing; }}\n\
         }}\n\
         \n\
         -- The game's actions, as named in the editor.\n\
         export state Action = [{}];\n\
         \n\
         export single module Input {{\n\
         \x20   method bool isPressed(Action action) {{ return false; }}\n\
         \x20   method bool isHeld(Action action) {{ return false; }}\n\
         \x20   method bool isReleased(Action action) {{ return false; }}\n\
         \x20   method Vector2 axis(Action action) {{ return [0, 0]; }}\n\
         }}\n\
         end\n",
        options(&clips.clips, NO_CLIPS),
        options(&clips.looks, NO_LOOKS),
        options(&clips.events, NO_EVENTS),
        facings.join(", "),
        options(tiles, NO_TILES),
        options(actions, NO_ACTIONS),
    )
}

/// The names game code's library already has, which no table's rows may
/// be named (nor its data block).
const LIBRARY_NAMES: &[&str] = &[
    "Clip",
    "Look",
    "FrameEvent",
    "Facing",
    "Tile",
    "Entity",
    "Collider",
    "TraceOneWay",
    "Hit",
    "Camera",
    "Colliders",
    "Action",
    "Input",
];

/// Game code's library ([`library`]) with the game's data `tables` (each
/// with its file's name) in it too, each as a state of its rows' IDs with
/// its columns attached ([`crate::tables::code`]), and the notes saying
/// what was left out: a table named as another, or as one of the
/// library's own names, or whose code Veer can't read (each said, with
/// why), and clip cells naming clips the game doesn't have.
pub fn library_with_tables(
    actions: &[String],
    clips: &ClipNames,
    tiles: &[String],
    tables: &[(String, crate::tables::Table)],
) -> (String, Vec<String>) {
    let mut text = library(actions, clips, tiles);
    let mut notes = Vec::new();
    if tables.is_empty() {
        return (text, notes);
    }
    let known: Vec<String> = clips
        .clips
        .iter()
        .filter(|c| usable_action(c))
        .cloned()
        .collect();
    let clip_state = format!("state Clip = [{}];\n", options(&clips.clips, NO_CLIPS));
    let mut taken: BTreeSet<String> = LIBRARY_NAMES.iter().map(|n| n.to_string()).collect();
    let mut code = String::from("\n-- The game's data tables.\n");
    for (file, table) in tables {
        let names = [table.row_name.clone(), table.block_name()];
        if let Some(clash) = names.iter().find(|n| taken.contains(*n)) {
            notes.push(format!(
                "The table {file} is left out of game code: {clash} is already a name there \
                 (another table's, or the engine's). Change what each row is in the table."
            ));
            continue;
        }
        let (piece, said) = crate::tables::code(file, table, &known);
        if let Err(mistakes) = veer::translate(&format!("{clip_state}{piece}end\n")) {
            notes.push(format!(
                "The table {file} is left out of game code: {}",
                mistakes
                    .first()
                    .map_or("Veer can't read it.".to_string(), |m| m.message.clone())
            ));
            continue;
        }
        notes.extend(said);
        taken.extend(names);
        code.push_str(&piece);
    }
    let at = text.rfind("end\n").unwrap_or(text.len());
    text.insert_str(at, &format!("{code}\n"));
    (text, notes)
}

/// Options standing in for the game's clips, looks and frame events when
/// it has none Veer can use.
const NO_CLIPS: &str = "NoClipsYet";
const NO_LOOKS: &str = "NoLooksYet";
const NO_EVENTS: &str = "NoFrameEventsYet";
/// The option standing in for the game's tiles when it has none Veer can
/// use.
const NO_TILES: &str = "NoTilesYet";

/// Veer's side of the bridge, for game code written in Veer.
struct Veer {
    /// The program, run by Veer's host tools on the engine's Luau.
    game: veer::host::Hosted,
    /// Its files' names as shown, by number.
    names: Vec<String>,
    /// Game code's library it was translated with, for new code.
    library: String,
    /// The code running: the first file's text and the others, each named
    /// as Veer imports it, with its text.
    running: (String, Vec<(String, String)>),
    /// Puts a module on an entity (`host.luau`).
    put_on: Function,
    /// Modules waiting to be put on entities, at the next tick, with the
    /// values chosen for their fields.
    waiting: Vec<(EntityId, String, Vec<Given>)>,
}

/// What came of putting new code into a running game ([`Bridge::reload`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reloaded {
    /// The new code is in from the next tick: Veer's one line for it, then
    /// a line for each thing changed, started again or taken out.
    In {
        /// The reload in one line.
        summary: String,
        /// What happened to each thing, in Veer's words.
        lines: Vec<String>,
    },
    /// The new code has mistakes, so the game goes on with the code it had.
    Mistakes {
        /// Veer's message saying so.
        message: String,
        /// Each mistake, with its file and line.
        mistakes: Vec<String>,
    },
}

/// Game code, read and ready to run.
pub struct Bridge {
    lua: Lua,
    started: bool,
    deadline: Rc<Cell<Option<Instant>>>,
    /// Veer's side, for game code written in Veer.
    veer: Option<Veer>,
    /// What game code printed, and the problems it carried on past, not
    /// yet taken.
    printed: Rc<RefCell<String>>,
}

impl std::fmt::Debug for Bridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bridge")
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

impl Bridge {
    /// Reads game code from `source` (Luau), named `name` in its errors,
    /// its random numbers starting from `seed`. Nothing runs yet beyond
    /// the code's top level.
    pub fn new(source: &str, name: &str, seed: u64) -> Result<Self, ScriptError> {
        let bridge = Self::ready(seed)?;
        bridge.timed(|lua| lua.load(source).set_name(format!("={name}")).exec())?;
        Ok(bridge)
    }

    /// Reads game code written in Veer, from `source`, named `name` in its
    /// errors (`player.vr`), its random numbers starting from `seed`, with
    /// the game's `actions` (by name) in its library. Its mistakes are found
    /// before anything runs, all of them; then its top of the file runs.
    ///
    /// The Veer language stays apart from the engine: the engine gives it a
    /// library, `game.vr` ([`library`]), and every module `entity`, filled
    /// in when a module is put on an entity ([`Bridge::put_on`]); see
    /// docs/game-code.md.
    pub fn veer(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
    ) -> Result<Self, ScriptError> {
        Self::veer_with_clips(source, name, seed, actions, BTreeMap::new())
    }

    /// As [`Bridge::veer`], for a game with these clips files (by ID): their
    /// clips', looks' and frame events' names are in game code's library,
    /// and looks playing their clips are heard to show frames.
    pub fn veer_with_clips(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
    ) -> Result<Self, ScriptError> {
        Self::veer_with_tiles(source, name, seed, actions, clips, &[])
    }

    /// As [`Bridge::veer_with_clips`], for a game with these `tiles`: the
    /// names of its tile maps' pictures' pieces, each once, which are in
    /// game code's library as `Tile`.
    pub fn veer_with_tiles(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
        tiles: &[String],
    ) -> Result<Self, ScriptError> {
        Self::veer_with_tables(source, name, seed, actions, clips, tiles, &[], &[])
    }

    /// As [`Bridge::veer_with_tiles`], for a game with these data `tables`
    /// (each with its file's name), read in game code through the states
    /// and data blocks they give the library ([`library_with_tables`]);
    /// what's left out of them is said before the program runs. `others`
    /// are the game's other `.vr` files, each named as Veer imports it
    /// (`enemies/goblin`) with its text: a project's code is a hidden first
    /// file importing each ([`crate::code::root`]).
    #[allow(clippy::too_many_arguments)]
    pub fn veer_with_tables(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
        tiles: &[String],
        tables: &[(String, crate::tables::Table)],
        others: &[(String, String)],
    ) -> Result<Self, ScriptError> {
        let names = ClipNames::of(clips.values());
        let mut files = veer::project::InMemory::default();
        let (library, table_notes) = library_with_tables(actions, &names, tiles, tables);
        let library_text = library.clone();
        files.files.insert(LIBRARY.to_string(), library);
        for (file, text) in others {
            files.files.insert(file.clone(), text.clone());
        }
        let left_out: Vec<&String> = actions.iter().filter(|a| !usable_action(a)).collect();
        let host = host();
        let module_name = crate::code::veer_main_name(name);
        // Translated for an editor's session, so new code can be put in
        // while the game runs ([`Bridge::reload`]).
        let editing = veer::luau::Editing {
            debug: None,
            reload: false,
        };
        let built = veer::project::translate_hosted_for_editor(
            name,
            module_name,
            source,
            &mut files,
            &host,
            &editing,
        );
        let translated = built.result.map_err(|mistakes| {
            ScriptError(
                mistakes
                    .iter()
                    .map(|m| {
                        let file = built.names.get(m.pos.file).map_or(name, |n| n.as_str());
                        format!("{file}, line {}: {}", m.pos.line, m.message)
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        })?;
        let mut bridge = Self::ready(seed)?;
        for action in left_out {
            bridge.printed.borrow_mut().push_str(&format!(
                "The action `{action}` is left out of game code: Veer can't use it as a name \
                 (it has a space or sign in it, or is one of Veer's own words). Rename it to \
                 use it.\n"
            ));
        }
        let unusable = [
            ("clip", names.clips.as_slice()),
            ("look", names.looks.as_slice()),
            ("frame event", names.events.as_slice()),
            ("tile", tiles),
        ];
        for (what, all) in unusable {
            for one in all.iter().filter(|n| !usable_action(n)) {
                bridge.printed.borrow_mut().push_str(&format!(
                    "The {what} `{one}` is left out of game code: Veer can't use it as a name \
                     (it has a space or sign in it, or is one of Veer's own words). Rename it \
                     to use it.\n"
                ));
            }
        }
        for note in table_notes {
            bridge.printed.borrow_mut().push_str(&format!("{note}\n"));
        }
        if let Some(mut context) = bridge.lua.app_data_mut::<Context>() {
            context.clips = clips;
        }
        // Veer's runtime, loaded by Veer's own host tools into the engine's
        // Luau: what's printed and the problems game code carries on past
        // are kept to be taken, and its random numbers are the engine's.
        let printed = Rc::clone(&bridge.printed);
        let shown = Rc::clone(&bridge.printed);
        let files = built.names.clone();
        let main = name.to_string();
        let options = veer::host::Options {
            print: Box::new(move |text| printed.borrow_mut().push_str(text)),
            problem: Some(Box::new(move |stop| {
                let mut printed = shown.borrow_mut();
                if !printed.is_empty() && !printed.ends_with('\n') {
                    printed.push('\n');
                }
                printed.push_str(&stopped(&stop, &files, &main));
                printed.push('\n');
            })),
            chance: Some(Box::new(Chance(bridge.lua.weak()))),
            ..veer::host::Options::default()
        };
        let shown = built.names.clone();
        let shown_name = |stop: veer::run::Stop| ScriptError(stopped(&stop, &shown, name));
        let mut game = veer::host::Hosted::new(bridge.lua.clone(), &translated, &shown, options)
            .map_err(shown_name)?;
        let put_on: Function = bridge.timed(|lua| {
            lua.load(HOST)
                .set_name("=engine")
                .call::<Function>(game.helpers())
        })?;
        // The top of the file, within the time limit.
        bridge.deadline.set(Some(Instant::now() + TIME_LIMIT));
        let started = game.start();
        bridge.deadline.set(None);
        started.map_err(shown_name)?;
        bridge.veer = Some(Veer {
            game,
            names: built.names.clone(),
            library: library_text,
            running: (source.to_string(), others.to_vec()),
            put_on,
            waiting: Vec::new(),
        });
        Ok(bridge)
    }

    /// Puts a new module of the template `module` on `entity`, with
    /// `entity` filled in: game code written in Veer only. It's made at the
    /// start of the next tick, before game code runs.
    pub fn put_on(&mut self, entity: EntityId, module: &str) {
        self.put_on_with(entity, module, Vec::new());
    }

    /// As [`Bridge::put_on`], with `values` given to its fields before its
    /// `init` runs: each field's name, what it holds and the value chosen,
    /// which must fit it ([`crate::code::Type::fits`]); a field whose type
    /// the editor doesn't set is passed over.
    pub fn put_on_with(
        &mut self,
        entity: EntityId,
        module: &str,
        values: Vec<(String, crate::code::Type, crate::code::Saved)>,
    ) {
        if let Some(veer) = &mut self.veer {
            let given = values
                .into_iter()
                .filter(|(_, ty, saved)| ty.fits(saved))
                .filter_map(|(name, ty, saved)| Given::of(name, &ty, saved))
                .collect();
            veer.waiting.push((entity, module.to_string(), given));
        }
    }

    /// Puts new code into the game while it runs, between two ticks, as
    /// Veer's host tools do: `source` (named `name`) and `others` as
    /// [`Bridge::veer_with_tables`] takes them, with the library the game
    /// started with. Every module keeps its fields' values; new fields get
    /// their starting values; the top of the file doesn't run again. With
    /// mistakes, nothing changes and the game goes on with the code it had.
    pub fn reload(
        &mut self,
        source: &str,
        name: &str,
        others: &[(String, String)],
    ) -> Result<Reloaded, ScriptError> {
        let Some(veer) = &mut self.veer else {
            return Err(ScriptError(
                "only game code written in Veer can take new code".to_string(),
            ));
        };
        let mut files = veer::project::InMemory::default();
        files
            .files
            .insert(LIBRARY.to_string(), veer.library.clone());
        for (file, text) in others {
            files.files.insert(file.clone(), text.clone());
        }
        let built = veer::project::translate_hosted_for_editor(
            name,
            crate::code::veer_main_name(name),
            source,
            &mut files,
            &host(),
            &veer.game.reload_editing(),
        );
        self.deadline.set(Some(Instant::now() + TIME_LIMIT));
        let done = veer.game.reload(&built);
        self.deadline.set(None);
        let names = built.names.clone();
        match done.map_err(|stop| ScriptError(stopped(&stop, &names, name)))? {
            veer::host::Reload::In { report, .. } => {
                veer.names = names;
                veer.running = (source.to_string(), others.to_vec());
                let lines = report
                    .changed
                    .iter()
                    .chain(&report.reset)
                    .chain(&report.dropped)
                    .map(|entry| entry.message.clone())
                    .collect();
                Ok(Reloaded::In {
                    summary: report.summary(),
                    lines,
                })
            }
            veer::host::Reload::Mistakes {
                mistakes, message, ..
            } => Ok(Reloaded::Mistakes {
                message,
                mistakes: mistakes
                    .iter()
                    .map(|m| {
                        let file = names.get(m.pos.file).map_or(name, String::as_str);
                        format!("{file}, line {}: {}", m.pos.line, m.message)
                    })
                    .collect(),
            }),
        }
    }

    /// Whether the code running is `source` with `others`, as given when
    /// the game started or new code last went in.
    pub fn runs(&self, source: &str, others: &[(String, String)]) -> bool {
        self.veer
            .as_ref()
            .is_some_and(|v| v.running.0 == source && v.running.1 == others)
    }

    /// Luau with only what game code may use, its time limit, and the
    /// engine table, locked.
    fn ready(seed: u64) -> Result<Self, ScriptError> {
        // Veer's runtime needs coroutines (for waiting code) and `debug`
        // (for the line a problem is on); neither reaches the computer.
        let lua = Lua::new_with(
            StdLib::TABLE
                | StdLib::STRING
                | StdLib::MATH
                | StdLib::UTF8
                | StdLib::BIT
                | StdLib::COROUTINE
                | StdLib::DEBUG,
            LuaOptions::default(),
        )?;
        lua.set_memory_limit(MEMORY_LIMIT)?;
        let globals = lua.globals();
        // What would let the same game run differently: the computer's
        // own random numbers, memory counts.
        for name in ["collectgarbage", "gcinfo", "print", "require"] {
            globals.set(name, Value::Nil)?;
        }
        let math: mlua::Table = globals.get("math")?;
        math.set("random", Value::Nil)?;
        math.set("randomseed", Value::Nil)?;
        globals.set("engine", engine_table(&lua)?)?;
        lua.set_app_data(Context {
            world: World::default(),
            frame: Frame::default(),
            tick: 0,
            random: Random::new(seed),
            changed: BTreeSet::new(),
            ticks_per_second: TICKS_PER_SECOND,
            clips: BTreeMap::new(),
            heard: BTreeMap::new(),
            per_unit: PIXELS_PER_UNIT,
        });
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let watch = Rc::clone(&deadline);
        // Luau stops here at every call and loop round. Reading the clock
        // each time cost more than the game code itself, so it's read once
        // every `CLOCK_EVERY` stops: a loop that never ends is still stopped
        // a hair after its second.
        // Once the time is up, it stays up until the tick ends, so game code
        // that catches the stop (as Veer does a problem) can't carry on.
        let stops = Cell::new(0u32);
        let late = Cell::new(None::<Instant>);
        lua.set_interrupt(move |_| {
            let Some(at) = watch.get() else {
                return Ok(VmState::Continue);
            };
            let n = stops.get().wrapping_add(1);
            stops.set(n);
            if late.get() != Some(at) && n.is_multiple_of(CLOCK_EVERY) && Instant::now() > at {
                late.set(Some(at));
            }
            if late.get() == Some(at) {
                return Err(mlua::Error::runtime(
                    "game code took longer than a second in one tick: does a loop never end?",
                ));
            }
            Ok(VmState::Continue)
        });
        // From here, the libraries and the engine table can't be changed.
        lua.sandbox(true)?;
        Ok(Self {
            lua,
            started: false,
            deadline,
            veer: None,
            printed: Rc::default(),
        })
    }

    /// Runs the game at `ticks_per_second` ticks a second (60 unless the
    /// game's settings say otherwise, kept within
    /// [`crate::TICKS_A_SECOND_RANGE`]): one tick's length, `delta`, and
    /// the game's time follow it.
    pub fn set_ticks_per_second(&mut self, ticks_per_second: u32) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.ticks_per_second = crate::ticks_a_second(ticks_per_second);
        }
    }

    /// Measures tile maps' cells at `per_unit` of the game's pixels a world
    /// unit (16 unless the game's settings say otherwise, kept from 1 to
    /// 256), as they're drawn, so a world point finds the cell it's in.
    pub fn set_pixels_per_unit(&mut self, per_unit: f32) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.per_unit = if per_unit.is_finite() {
                per_unit.clamp(1.0, 256.0)
            } else {
                PIXELS_PER_UNIT
            };
        }
    }

    /// The lines game code finished printing since this was last asked; a
    /// line not yet finished waits for its end.
    pub fn take_printed(&mut self) -> Vec<String> {
        let mut printed = self.printed.borrow_mut();
        let Some(end) = printed.rfind('\n') else {
            return Vec::new();
        };
        let finished: String = printed.drain(..=end).collect();
        finished.lines().map(str::to_string).collect()
    }

    /// Runs one tick of game code on `world`, with the input's `frame`,
    /// the tick being number `tick` (the first is 1). Runs `start()` first
    /// if it hasn't run. Gives the entities game code changed, in order.
    /// The world is handed back whatever happens, as the code left it.
    pub fn tick(
        &mut self,
        world: &mut World,
        frame: &Frame,
        tick: u64,
    ) -> Result<Vec<EntityId>, ScriptError> {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.world = std::mem::take(world);
            context.frame = frame.clone();
            context.tick = tick;
            context.changed.clear();
            context.hear();
        }
        let ran = self.run_tick();
        let changed = match self.lua.app_data_mut::<Context>() {
            Some(mut context) => {
                *world = std::mem::take(&mut context.world);
                std::mem::take(&mut context.changed)
            }
            None => BTreeSet::new(),
        };
        ran?;
        Ok(changed.into_iter().collect())
    }

    fn run_tick(&mut self) -> Result<(), ScriptError> {
        if let Some(veer) = &mut self.veer {
            let waiting = std::mem::take(&mut veer.waiting);
            for (entity, module, given) in waiting {
                let put_on = &veer.put_on;
                let chosen = given_table(&self.lua, &given)?;
                self.deadline.set(Some(Instant::now() + TIME_LIMIT));
                let put = put_on.call::<()>((module.as_str(), to_number(entity), chosen));
                self.deadline.set(None);
                put.map_err(|e| {
                    ScriptError(format!(
                        "putting {module} on an entity: {}",
                        ScriptError::from(e)
                    ))
                })?;
            }
        }
        let delta = self
            .lua
            .app_data_ref::<Context>()
            .map_or(1.0 / f64::from(TICKS_PER_SECOND), |c| c.delta());
        if let Some(veer) = &mut self.veer {
            self.deadline.set(Some(Instant::now() + TIME_LIMIT));
            let ran = veer.game.frame(delta);
            self.deadline.set(None);
            let shown = |stop| ScriptError(stopped(&stop, &veer.names, ""));
            ran.map_err(shown)?;
            return match veer.game.status().map_err(shown)? {
                veer::host::Status::Quit => Err(ScriptError("the game ended (quit)".to_string())),
                _ => Ok(()),
            };
        }
        if !self.started {
            self.started = true;
            self.call("start")?;
        }
        self.call("tick")
    }

    /// Calls game code's function `name`, if it has one.
    fn call(&self, name: &str) -> Result<(), ScriptError> {
        let Some(function) = self.lua.globals().get::<Option<Function>>(name)? else {
            return Ok(());
        };
        self.timed(|_| function.call::<()>(()))
    }

    /// Runs `run` with the time limit set.
    fn timed<T>(&self, run: impl FnOnce(&Lua) -> mlua::Result<T>) -> Result<T, ScriptError> {
        self.deadline.set(Some(Instant::now() + TIME_LIMIT));
        let result = run(&self.lua);
        self.deadline.set(None);
        Ok(result?)
    }
}

/// A problem in game code as the engine shows it: `player.vr:12: what
/// happened`, its file named as shown (`main` when it has no name of its
/// own), or a program's mistakes a line each.
fn stopped(stop: &veer::run::Stop, names: &[String], main: &str) -> String {
    match stop {
        veer::run::Stop::Problem {
            file,
            line,
            message,
        } => {
            let file = names.get(*file).map_or(main, String::as_str);
            match line {
                Some(line) if !file.is_empty() => format!("{file}:{line}: {message}"),
                _ => message.clone(),
            }
        }
        veer::run::Stop::Mistakes(mistakes) => mistakes
            .iter()
            .map(|m| {
                let file = names.get(m.pos.file).map_or(main, String::as_str);
                format!("{file}, line {}: {}", m.pos.line, m.message)
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// A value chosen in the editor for a field, ready for `host.luau`: the
/// field's name, what it holds as Veer names it, and the value.
#[derive(Debug, Clone)]
struct Given {
    name: String,
    kind: String,
    value: GivenValue,
}

#[derive(Debug, Clone)]
enum GivenValue {
    Number(f64),
    Bool(bool),
    Text(String),
    Numbers(Vec<f64>),
}

impl Given {
    /// `saved` for the field `name` of type `ty`, or `None` for a type the
    /// editor doesn't set.
    fn of(name: String, ty: &crate::code::Type, saved: crate::code::Saved) -> Option<Self> {
        use crate::code::{Saved, Type};
        let kind = match ty {
            Type::Int => "int",
            Type::Float => "float",
            Type::Bool => "bool",
            Type::Text => "string",
            Type::Vector2 => "Vector2",
            Type::Colour => "Colour",
            Type::Option { state, .. } => state.as_str(),
            Type::Other(_) => return None,
        }
        .to_string();
        let value = match saved {
            Saved::Int(n) => GivenValue::Number(n as f64),
            Saved::Float(x) => GivenValue::Number(x),
            Saved::Bool(b) => GivenValue::Bool(b),
            Saved::Text(t) => GivenValue::Text(t),
            Saved::Numbers(list) => GivenValue::Numbers(list),
        };
        Some(Self { name, kind, value })
    }
}

/// The values chosen for a module's fields, as `host.luau`'s `put_on`
/// takes them: `{ { name, kind, value }, … }`.
fn given_table(lua: &Lua, given: &[Given]) -> Result<mlua::Table, ScriptError> {
    let made = (|| -> mlua::Result<mlua::Table> {
        let all = lua.create_table()?;
        for one in given {
            let value = match &one.value {
                GivenValue::Number(x) => Value::Number(*x),
                GivenValue::Bool(b) => Value::Boolean(*b),
                GivenValue::Text(t) => Value::String(lua.create_string(t)?),
                GivenValue::Numbers(list) => {
                    Value::Table(lua.create_sequence_from(list.iter().copied())?)
                }
            };
            all.push(lua.create_sequence_from([
                Value::String(lua.create_string(&one.name)?),
                Value::String(lua.create_string(&one.kind)?),
                value,
            ])?)?;
        }
        Ok(all)
    })();
    Ok(made?)
}

/// The engine's seeded random numbers, for Veer's `Random`.
struct Chance(mlua::WeakLua);

impl veer::host::Chance for Chance {
    fn float(&mut self) -> f64 {
        self.0
            .try_upgrade()
            .and_then(|lua| context(&lua, |c| c.random.float()).ok())
            .unwrap_or(0.0)
    }

    fn seed(&mut self, seed: f64) {
        if let Some(lua) = self.0.try_upgrade() {
            let _ = context(&lua, |c| c.random = Random::new(seed as u64));
        }
    }
}

/// An entity's number as game code sees it.
fn to_number(id: EntityId) -> f64 {
    let bits = id.to_bits();
    let slot = bits & 0xffff_ffff;
    let generation = (bits >> 32) % GENERATION_MODULO;
    (generation * (1 << SLOT_BITS) + slot) as f64
}

/// The entity game code means by `number`, if it's in the world.
fn from_number(world: &World, number: f64) -> Option<EntityId> {
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number >= 9.0e15 {
        return None;
    }
    let number = number as u64;
    let slot = number % (1 << SLOT_BITS);
    let generation = number >> SLOT_BITS;
    let real = world.slots.get(slot as usize)?.generation;
    if u64::from(real) % GENERATION_MODULO != generation {
        return None;
    }
    let id = EntityId::from_bits((u64::from(real) << 32) | slot);
    world.get(id).map(|_| id)
}

/// Runs `with` on the tick's context.
fn context<T>(lua: &Lua, with: impl FnOnce(&mut Context) -> T) -> mlua::Result<T> {
    let mut context = lua
        .app_data_mut::<Context>()
        .ok_or_else(|| mlua::Error::runtime("the engine isn't ready"))?;
    Ok(with(&mut context))
}

/// Runs `with` on entity `number`'s parts, if it's there; nil otherwise.
fn on_entity<T>(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(&mut crate::world::Entity) -> T,
) -> mlua::Result<Option<T>> {
    context(lua, |c| {
        let id = from_number(&c.world, number)?;
        c.world.get_mut(id).map(with)
    })
}

/// Changes entity `number` with `with`, noting it changed; nothing if it
/// isn't there.
fn change_entity(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(&mut crate::world::Entity),
) -> mlua::Result<()> {
    context(lua, |c| {
        if let Some(id) = from_number(&c.world, number)
            && let Some(entity) = c.world.get_mut(id)
        {
            with(entity);
            c.changed.insert(id);
        }
    })
}

/// The cell `[x, y]` names, for the call `call`: the one the numbers fall
/// in, or a plain problem for numbers that aren't real.
fn cell(call: &str, [x, y]: [f64; 2]) -> mlua::Result<(i32, i32)> {
    let [x, y] = real(call, [x, y])?;
    let whole = |n: f64| n.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    Ok((whole(x), whole(y)))
}

/// The clips entity `e`'s look plays, if any.
fn playing(e: &crate::world::Entity) -> Option<&crate::clips::Playing> {
    e.look.as_ref()?.clips.as_ref()
}

/// The clips entity `e`'s look plays, to change, if any.
fn playing_mut(e: &mut crate::world::Entity) -> Option<&mut crate::clips::Playing> {
    e.look.as_mut()?.clips.as_mut()
}

/// `numbers`, if each is a real number: game code that hands the engine
/// 0/0 or an endless number is told so, by the call's name, rather than
/// leaving a level that can't be drawn or opened again.
fn real<const N: usize>(call: &str, numbers: [f64; N]) -> mlua::Result<[f64; N]> {
    if numbers.iter().all(|n| n.is_finite()) {
        Ok(numbers)
    } else {
        Err(mlua::Error::runtime(format!(
            "{call} was given something that isn't a number (0/0 or endless)"
        )))
    }
}

/// The `engine` table: each of [`CALLS`], made.
fn engine_table(lua: &Lua) -> mlua::Result<mlua::Table> {
    let engine = lua.create_table()?;
    macro_rules! call {
        ($name:literal, $f:expr) => {
            engine.set($name, lua.create_function($f)?)?;
        };
    }

    // Entities.
    call!("entities", |lua, ()| {
        context(lua, |c| {
            c.world
                .iter()
                .map(|(id, _)| to_number(id))
                .collect::<Vec<_>>()
        })
    });
    call!("find", |lua, name: String| {
        context(lua, |c| {
            c.world
                .iter()
                .find(|(_, e)| e.name == name)
                .map(|(id, _)| to_number(id))
        })
    });
    call!("exists", |lua, id: f64| {
        context(lua, |c| from_number(&c.world, id).is_some())
    });
    call!("name", |lua, id: f64| on_entity(lua, id, |e| e
        .name
        .clone()));
    call!("parent", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.parent().map(to_number))?.flatten())
    });
    call!("children", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            e.children()
                .iter()
                .map(|c| to_number(*c))
                .collect::<Vec<_>>()
        })?
        .unwrap_or_default())
    });

    // Transforms.
    call!("position", |lua, id: f64| {
        Ok(match on_entity(lua, id, |e| e.local.position)? {
            Some([x, y]) => (Some(f64::from(x)), Some(f64::from(y))),
            None => (None, None),
        })
    });
    call!("set_position", |lua, (id, x, y): (f64, f64, f64)| {
        let [x, y] = real("set_position", [x, y])?;
        change_entity(lua, id, |e| e.local.position = [x as f32, y as f32])
    });
    call!("rotation", |lua, id: f64| {
        on_entity(lua, id, |e| f64::from(e.local.rotation))
    });
    call!("set_rotation", |lua, (id, turn): (f64, f64)| {
        let [turn] = real("set_rotation", [turn])?;
        change_entity(lua, id, |e| e.local.rotation = turn as f32)
    });
    call!("scale", |lua, id: f64| {
        on_entity(lua, id, |e| f64::from(e.local.scale))
    });
    call!("set_scale", |lua, (id, scale): (f64, f64)| {
        let [scale] = real("set_scale", [scale])?;
        change_entity(lua, id, |e| {
            e.local.scale = (scale as f32).clamp(0.01, 100.0)
        })
    });
    call!("flipped", |lua, id: f64| on_entity(lua, id, |e| e
        .local
        .flip_x));
    call!("set_flipped", |lua, (id, flipped): (f64, bool)| {
        change_entity(lua, id, |e| e.local.flip_x = flipped)
    });

    // Looks.
    call!("tint", |lua, id: f64| {
        let tint = on_entity(lua, id, |e| e.look.as_ref().map(|l| l.tint))?.flatten();
        Ok(match tint {
            Some([r, g, b, a]) => (
                Some(f64::from(r)),
                Some(f64::from(g)),
                Some(f64::from(b)),
                Some(f64::from(a)),
            ),
            None => (None, None, None, None),
        })
    });
    call!("set_tint", |lua,
                       (id, r, g, b, a): (
        f64,
        f64,
        f64,
        f64,
        Option<f64>
    )| {
        let [r, g, b, a] = real("set_tint", [r, g, b, a.unwrap_or(1.0)])?;
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                look.tint = [r, g, b, a].map(|n| (n as f32).clamp(0.0, 1.0));
            }
        })
    });
    call!("piece", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.look.as_ref().and_then(|l| l.piece.clone()))?.flatten())
    });
    call!("set_piece", |lua, (id, piece): (f64, Option<String>)| {
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                look.piece = piece;
            }
        })
    });

    // Clips a look plays. A clip, look or facing that isn't a name of
    // the look's clips file shows the placeholder, as a missing one does.
    call!("clip", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).map(|p| p.clip.clone()))?.flatten())
    });
    call!("set_clip", |lua, (id, clip): (f64, String)| {
        let now = context(lua, |c| c.time())?;
        change_entity(lua, id, |e| {
            // The clip playing carries on; another starts from its first frame.
            if let Some(p) = playing_mut(e)
                && p.clip != clip
            {
                p.clip = clip;
                p.started = now;
            }
        })
    });
    call!("clip_look", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).and_then(|p| p.look.clone()))?.flatten())
    });
    call!("set_clip_look", |lua, (id, look): (f64, Option<String>)| {
        change_entity(lua, id, |e| {
            if let Some(p) = playing_mut(e) {
                p.look = look;
            }
        })
    });
    call!("facing", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).map(|p| facing_word(p.facing)))?.flatten())
    });
    call!("set_facing", |lua, (id, facing): (f64, String)| {
        let Some(facing) = facing_named(&facing) else {
            return Err(mlua::Error::runtime(format!(
                "set_facing was given {facing}, which isn't a way to face"
            )));
        };
        change_entity(lua, id, |e| {
            if let Some(p) = playing_mut(e) {
                p.facing = facing;
            }
        })
    });
    call!("heard", |lua, (id, event): (f64, String)| {
        context(lua, |c| {
            from_number(&c.world, id)
                .and_then(|id| c.heard.get(&id))
                .is_some_and(|names| names.contains(&event))
        })
    });

    // Tile maps. Cells are whole numbers across and up from the map's
    // place; a cell given in fractions is the one they fall in.
    call!("tile", |lua, (id, x, y): (f64, f64, f64)| {
        let at = cell("tile", [x, y])?;
        Ok(on_entity(lua, id, |e| {
            e.tiles.as_ref().and_then(|m| m.get(at)).map(str::to_string)
        })?
        .flatten())
    });
    call!("set_tile", |lua,
                       (id, x, y, tile): (
        f64,
        f64,
        f64,
        Option<String>
    )| {
        let at = cell("set_tile", [x, y])?;
        context(lua, |c| {
            // A cell painted as it already is changes nothing, so the
            // entity isn't marked for the grids of what's where again.
            if let Some(id) = from_number(&c.world, id)
                && c.world
                    .get(id)
                    .and_then(|e| e.tiles.as_ref())
                    .is_some_and(|m| m.get(at) != tile.as_deref())
                && let Some(map) = c.world.get_mut(id).and_then(|e| e.tiles.as_mut())
                && map.set(at, tile.as_deref())
            {
                c.changed.insert(id);
            }
        })
    });
    call!("cell_at", |lua, (id, x, y): (f64, f64, f64)| {
        let [x, y] = real("cell_at", [x, y])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let map = c.world.get(id)?.tiles.as_ref()?;
            let seen = c.world.world_transform(id)?;
            let size = map.cell.map(|n| n as f32 / c.per_unit);
            let (cx, cy) = crate::tiles::cell_at(&seen, size, [x as f32, y as f32]);
            Some((f64::from(cx), f64::from(cy)))
        })
        .map(|cell| match cell {
            Some((x, y)) => (Some(x), Some(y)),
            None => (None, None),
        })
    });

    // Colliders. A tile map's cells are measured at the game's pixels a
    // unit, as they're drawn.
    call!("collider_at", |lua, (x, y): (f64, f64)| {
        let [x, y] = real("collider_at", [x, y])?;
        context(lua, |c| {
            let point = [x as f32, y as f32];
            // A line counts within touching distance of the point, as a
            // point on a slope is seldom exactly on it.
            let t = crate::moving::TOUCHING;
            let near = [[point[0] - t, point[1] - t], [point[0] + t, point[1] + t]];
            let found: Vec<_> = c
                .world
                .blocks_in(near, c.per_unit)
                .into_iter()
                .filter(|b| b.line.is_some() || crate::grid::meet(&b.area, &[point, point]))
                .collect();
            if found.iter().any(|b| !b.one_way) {
                Some("Solid")
            } else if found.is_empty() {
                None
            } else {
                Some("OneWay")
            }
        })
    });

    // Moving an entity by a world distance as far as colliders let it,
    // saying what it touched: on the ground, against a wall, under a
    // ceiling (nothing for an entity that isn't there).
    call!("move_by", |lua, (id, x, y): (f64, f64, f64)| {
        let [x, y] = real("move_by", [x, y])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let touched = c.world.move_by(id, [x as f32, y as f32], c.per_unit)?;
            c.changed.insert(id);
            Some(touched)
        })
        .map(|touched| match touched {
            Some(t) => (Some(t.ground), Some(t.wall), Some(t.ceiling)),
            None => (None, None, None),
        })
    });

    // Letting an entity drop down through the one-way platforms it
    // stands on, until it has fallen clear of them.
    // The first collider along a line from one point to another: whose,
    // where, the surface's normal and how far, or nothing. `caster`, an
    // entity's number or nothing, is ignored with its family, its layers
    // seen unless `layers` (one bit each) says which; `one_way` is how
    // one-way platforms and lines are met; `infinite` goes on past `to`.
    call!("ray", |lua,
                  (
        caster,
        fx,
        fy,
        tx,
        ty,
        layers,
        one_way,
        infinite,
    ): (
        Option<f64>,
        f64,
        f64,
        f64,
        f64,
        Option<f64>,
        String,
        bool
    )| {
        let [fx, fy, tx, ty] = real("ray", [fx, fy, tx, ty])?;
        context(lua, |c| {
            let caster = caster.and_then(|n| from_number(&c.world, n));
            let own = caster
                .and_then(|id| c.world.get(id)?.collider.as_ref().map(|k| k.layers))
                .unwrap_or(crate::colliders::FIRST_LAYER);
            let layers = match (layers, caster) {
                (Some(bits), _) => bits as u16,
                (None, Some(_)) => own,
                (None, None) => u16::MAX,
            };
            let one_way = match one_way.as_str() {
                "Always" => crate::rays::OneWay::Always,
                "Never" => crate::rays::OneWay::Never,
                _ => crate::rays::OneWay::FromAbove,
            };
            let ray = crate::rays::Ray {
                from: [fx as f32, fy as f32],
                to: [tx as f32, ty as f32],
                layers,
                one_way,
                caster,
                infinite,
            };
            c.world.ray(ray, c.per_unit).map(|hit| {
                (
                    to_number(hit.entity),
                    hit.point.map(f64::from),
                    hit.normal.map(f64::from),
                    f64::from(hit.distance),
                )
            })
        })
        .map(|hit| match hit {
            Some((id, p, n, d)) => (
                Some(id),
                Some(p[0]),
                Some(p[1]),
                Some(n[0]),
                Some(n[1]),
                Some(d),
            ),
            None => (None, None, None, None, None, None),
        })
    });

    // Shakes a camera (the active one, for nothing) by up to `intensity`
    // units, dying away over `seconds`: whether there was one to shake.
    call!("shake", |lua,
                    (intensity, seconds, camera): (
        f64,
        f64,
        Option<f64>
    )| {
        let [intensity, seconds] = real("shake", [intensity, seconds])?;
        context(lua, |c| {
            let camera = camera.and_then(|n| from_number(&c.world, n));
            let ticks = (seconds.max(0.0) * f64::from(c.ticks_per_second)).round() as u64;
            let tick = c.tick;
            c.world.shake(camera, intensity as f32, ticks, tick)
        })
    });

    call!("drop_down", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id).is_some_and(|id| c.world.drop_down(id, c.per_unit))
        })
    });

    // A collider's layers, one bit each, layer 1 the lowest: nothing for
    // an entity with no collider. Setting them says whether it had one.
    call!("layers", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            e.collider.as_ref().map(|c| f64::from(c.layers))
        })?
        .flatten())
    });
    call!("set_layers", |lua, (id, bits): (f64, f64)| {
        if !(0.0..=f64::from(u16::MAX)).contains(&bits) || bits.fract() != 0.0 {
            return Err(mlua::Error::runtime(format!(
                "set_layers was given {bits}, which isn't a set of layers"
            )));
        }
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(collider) = &mut e.collider {
                collider.layers = bits as u16;
                had = true;
            }
        })?;
        Ok(had)
    });

    // Input actions.
    call!("held", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).held)
    });
    call!("pressed", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).pressed)
    });
    call!("released", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).released)
    });
    call!("axis", |lua, action: String| {
        context(lua, |c| {
            let [x, y] = c.frame.get(&action).axis;
            (f64::from(x), f64::from(y))
        })
    });

    // The game's clock.
    call!("time", |lua, ()| context(lua, |c| c.time()));
    call!("delta", |lua, ()| context(lua, |c| c.delta()));
    call!("tick", |lua, ()| context(lua, |c| c.tick as f64));

    // Random numbers.
    call!("random", |lua, ()| context(lua, |c| c.random.float()));
    call!("random_int", |lua, (low, high): (f64, f64)| {
        if !low.is_finite() || !high.is_finite() {
            return Err(mlua::Error::runtime("random_int needs two whole numbers"));
        }
        context(lua, |c| c.random.int(low as i64, high as i64) as f64)
    });

    Ok(engine)
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
