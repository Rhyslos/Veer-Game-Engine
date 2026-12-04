//! The engine's side of game code's library put together: the `engine`
//! table of calls, made by each area, and the Luau that gives Veer code its
//! `entity` and the library's modules (`V.hosted`), made from each area's
//! Luau part. Veer's language stays apart from the engine (its rulebook's
//! section 18): the engine gives it a library, `game.vr` (`library.rs`),
//! whose stand-in methods are replaced here by the engine's own.

use super::{camera, clock, colliders, entity, input, looks, tiles, zones};
use veer::mlua::{self, Function, Lua};

/// Each area's Luau part, in the order they're put together.
const PARTS: &[&str] = &[
    entity::LUAU,
    looks::LUAU,
    tiles::LUAU,
    colliders::LUAU,
    zones::LUAU,
    camera::LUAU,
    input::LUAU,
];

/// The `engine` table: each of [`super::CALLS`], made by its area.
pub(super) fn engine_table(lua: &Lua) -> mlua::Result<mlua::Table> {
    let engine = lua.create_table()?;
    entity::calls(lua, &engine)?;
    looks::calls(lua, &engine)?;
    tiles::calls(lua, &engine)?;
    colliders::calls(lua, &engine)?;
    zones::calls(lua, &engine)?;
    camera::calls(lua, &engine)?;
    input::calls(lua, &engine)?;
    clock::calls(lua, &engine)?;
    Ok(engine)
}

/// Loads the engine's side of game code's library into `lua`, given Veer's
/// helpers (`V`), once Veer's runtime is loaded and before the program
/// runs. Gives back `entity(id)`, the entity Veer code sees for an
/// entity's number, which a module put on it is given as `entity`, and
/// `tell(id, event, state, name, other)`, which sends the engine's events
/// on an entity (`Frame`, with a `FrameEvent`; `Entered`, with an entity).
pub(super) fn load(lua: &Lua, helpers: mlua::Table) -> mlua::Result<(Function, Function)> {
    let parts = lua.create_table()?;
    for part in PARTS {
        parts.push(lua.load(*part).set_name("=engine").into_function()?)?;
    }
    lua.load(HOST)
        .set_name("=engine")
        .call::<(Function, Function)>((helpers, parts))
}

/// The core, in Luau. Run given Veer's helpers (`V`) and each area's part,
/// a function given `V` and `E` (the shared helpers below) that gives back
/// what it adds: `get` and `set` (an entity's fields, by name, each given
/// the entity's number), `entity` (its methods, each given the entity), and
/// `hosted` (the library's other modules, each a table of methods).
///
/// Veer's values are made with Veer's stable helpers for hosts
/// (`V.vector2`, `V.option`), in "Veer's own values" below.
const HOST: &str = r#"
local V, parts = ...

-- Veer's own values, made with Veer's stable helpers for hosts (its docs/host-api.md).

-- A `Vector2`.
local v2 = V.vector2

-- The option of the library's state `state` (`Clip`, `Look`, `Facing`) named `name`, or
-- nothing when there's no name, or it's one Veer can't use (left out of the state).
local function option(state: string, name)
	if name == nil then
		return nil
	end
	local ok, found = pcall(V.option, state, name)
	return if ok then found else nil
end

-- A state's option given to the engine, or a plain problem when it's nothing.
local function named(value, tool: string, like: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it one of the game's " .. like .. ".")
	end
	return value.path
end

-- An entity, as Veer code sees it: a table standing for the engine's entity, its parts read
-- from and written to the engine's calls as they're used. The same entity is always the
-- same table, so `==` works; a removed one counts as `nothing`.
local ids = setmetatable({}, { __mode = "k" })
local meta = { __shown = "Entity" }
local made = {}
local function entity(id: number)
	local e = made[id]
	if e == nil then
		e = setmetatable({}, meta)
		ids[e] = id
		made[id] = e
	end
	return e
end

-- The engine's events, sent on an entity as if the entity had sent them itself, with Veer's
-- own `V.send_from`: from inside running Veer code (`entity.move`), heard when that code ends,
-- as Veer's own `send` is; between ticks, heard at once.
local function send(e, event: string, ...)
	V.send_from(e, event, ...)
end

local E = { ids = ids, entity = entity, v2 = v2, option = option, named = named, send = send }

-- Each area's part, put together.
local get, set, methods = {}, {}, {}
local hosted = { Entity = {} }
for _, part in parts do
	local adds = part(V, E)
	for name, f in adds.get or {} do
		get["v_" .. name] = f
	end
	for name, f in adds.set or {} do
		set["v_" .. name] = f
	end
	for name, f in adds.entity or {} do
		methods["v_" .. name] = f
		hosted.Entity[name] = f
	end
	for name, module in adds.hosted or {} do
		hosted[name] = module
	end
end

meta.__index = function(e, key)
	local id = ids[e]
	if key == "__gone" then
		return not engine.exists(id)
	end
	local read = get[key]
	if read ~= nil then
		return read(id)
	end
	return methods[key]
end

meta.__newindex = function(e, key, value)
	local write = set[key]
	if write ~= nil then
		write(ids[e], value)
	end
end

-- The library's modules, with the engine's methods in place of its stand-ins.
V.hosted = hosted

-- From the engine, between ticks (a clip's events, a zone's): `event` is the event's name
-- (`Frame`), with what it carries: one of a library state's options (`FrameEvent`, `Step`), or
-- an entity (`other`, its number). Each is heard by what's linked to it at once, as an event
-- sent at the top of a file is. Nothing is sent for an entity no Veer code has, nor for a name
-- the state leaves out.
local function tell(id: number, event: string, state, name, other)
	local e = made[id]
	if e == nil then
		return
	end
	if other ~= nil then
		-- Veer 0.20.3's `V.send_from` takes an engine's entity as the one sending, but not as a
		-- value an event carries (only a module Veer made), so an event carrying an entity (a
		-- zone's) uses Veer's runtime as before 0.20.3: docs/choices-to-review.md, step 38.
		local value = entity(other)
		V.begin(function()
			V.send(e, event, value)
		end)
		return
	end
	if state == nil then
		send(e, event)
		return
	end
	local value = option(state, name)
	if value ~= nil then
		send(e, event, value)
	end
end

-- The entity Veer code sees for the engine's entity numbered `id`, for the engine to put
-- modules on it with `entity` filled in; and `tell`, sending the engine's events.
return entity, tell
"#;
