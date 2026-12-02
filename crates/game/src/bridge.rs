//! The bridge between game code and the engine. Game code runs on Luau,
//! the language Veer's compiler turns `.vr` files into, and reaches the
//! engine only through one fixed list of calls ([`CALLS`]), all in the
//! `engine` table: its entities, their transforms and looks, the input's
//! actions, the game's clock, and seeded random numbers.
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
use crate::input::Frame;
use crate::random::Random;
use crate::world::{EntityId, World};
use mlua::{Function, Lua, LuaOptions, StdLib, Value, VmState};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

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

/// The longest one tick's game code may take before it's stopped, so a
/// loop that never ends can't freeze Veer.
const TIME_LIMIT: Duration = Duration::from_secs(1);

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
}

impl Context {
    /// One tick's length, in seconds.
    fn delta(&self) -> f64 {
        1.0 / f64::from(self.ticks_per_second)
    }
}

/// Game code, read and ready to run.
pub struct Bridge {
    lua: Lua,
    started: bool,
    deadline: Rc<Cell<Option<Instant>>>,
    /// Veer's frame and status, for game code written in Veer.
    veer: Option<(Function, Function)>,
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
    /// errors (`player.vr`), its random numbers starting from `seed`. Its
    /// mistakes are found before anything runs, all of them; then its top
    /// of the file runs.
    pub fn veer(source: &str, name: &str, seed: u64) -> Result<Self, ScriptError> {
        let luau = veer::translate(source).map_err(|mistakes| {
            ScriptError(
                mistakes
                    .iter()
                    .map(|m| format!("{name}, line {}: {}", m.pos.line, m.message))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        })?;
        let mut bridge = Self::ready(seed)?;
        let helpers: mlua::Table = bridge.timed(|lua| {
            let printed = Rc::clone(&bridge.printed);
            let write = lua.create_function(move |_, text: String| {
                printed.borrow_mut().push_str(&text);
                Ok(())
            })?;
            let printed = Rc::clone(&bridge.printed);
            let problem = lua.create_function(move |_, text: String| {
                let mut printed = printed.borrow_mut();
                if !printed.is_empty() && !printed.ends_with('\n') {
                    printed.push('\n');
                }
                printed.push_str(&text);
                printed.push('\n');
                Ok(())
            })?;
            let chance = lua.create_table()?;
            chance.set(
                "float",
                lua.create_function(|lua, ()| context(lua, |c| c.random.float()))?,
            )?;
            chance.set(
                "seed",
                lua.create_function(|lua, n: f64| {
                    context(lua, |c| c.random = Random::new(n as u64))
                })?,
            )?;
            // Saves come with saving and loading a game (step 49): until
            // then, a save is never there.
            let store = lua.create_table()?;
            store.set("read", lua.create_function(|_, _: String| Ok(Value::Nil))?)?;
            store.set(
                "write",
                lua.create_function(|_, _: (String, String)| Ok(Value::Nil))?,
            )?;
            store.set("has", lua.create_function(|_, _: String| Ok(false))?)?;
            store.set(
                "delete",
                lua.create_function(|_, _: String| Ok(Value::Nil))?,
            )?;
            lua.load(veer::luau::RUNTIME)
                .set_name("=Veer")
                .call((write, store, problem, chance))
        })?;
        bridge.timed(|lua| {
            lua.load(&luau)
                .set_name(format!("={name}"))
                .call::<()>(&helpers)
        })?;
        bridge.veer = Some((helpers.get("frame")?, helpers.get("status")?));
        Ok(bridge)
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
        });
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let watch = Rc::clone(&deadline);
        lua.set_interrupt(move |_| match watch.get() {
            Some(at) if Instant::now() > at => Err(mlua::Error::runtime(
                "game code took longer than a second in one tick: does a loop never end?",
            )),
            _ => Ok(VmState::Continue),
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
        if let Some((frame, status)) = &self.veer {
            let delta = self
                .lua
                .app_data_ref::<Context>()
                .map_or(1.0 / f64::from(TICKS_PER_SECOND), |c| c.delta());
            self.timed(|_| frame.call::<()>(delta))?;
            let (state, message): (String, Option<String>) = status.call(())?;
            return match state.as_str() {
                "stuck" => Err(ScriptError(message.unwrap_or_else(|| {
                    "game code is waiting for something that can never happen".to_string()
                }))),
                "quit" => Err(ScriptError("the game ended (quit)".to_string())),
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
    call!("time", |lua, ()| context(lua, |c| c.tick as f64
        * c.delta()));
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
