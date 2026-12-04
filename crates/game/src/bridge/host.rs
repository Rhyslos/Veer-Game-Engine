//! The engine's side of game code's library put together: the `engine`
//! table of calls, made by each area, and the Luau that gives Veer code its
//! `entity` and the library's modules (`V.hosted`), made from each area's
//! Luau part. Veer's language stays apart from the engine (its rulebook's
//! section 18): the engine gives it a library, `game.vr` (`library.rs`),
//! whose stand-in methods are replaced here by the engine's own.

use super::{camera, clock, colliders, entity, input, looks, tiles};
use veer::mlua::{self, Function, Lua};

/// Each area's Luau part, in the order they're put together.
const PARTS: &[&str] = &[
    entity::LUAU,
    looks::LUAU,
    tiles::LUAU,
    colliders::LUAU,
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
    camera::calls(lua, &engine)?;
    input::calls(lua, &engine)?;
    clock::calls(lua, &engine)?;
    Ok(engine)
}

/// Loads the engine's side of game code's library into `lua`, given Veer's
/// helpers (`V`), once Veer's runtime is loaded and before the program
/// runs. Gives back `put_on(module, id, chosen)`, which puts a new module
/// of that template on entity `id`.
pub(super) fn load(lua: &Lua, helpers: mlua::Table) -> mlua::Result<Function> {
    let parts = lua.create_table()?;
    for part in PARTS {
        parts.push(lua.load(*part).set_name("=engine").into_function()?)?;
    }
    lua.load(HOST)
        .set_name("=engine")
        .call::<Function>((helpers, parts))
}

/// The core, in Luau. Run given Veer's helpers (`V`) and each area's part,
/// a function given `V` and `E` (the shared helpers below) that gives back
/// what it adds: `get` and `set` (an entity's fields, by name, each given
/// the entity's number), `entity` (its methods, each given the entity), and
/// `hosted` (the library's other modules, each a table of methods).
///
/// Every use of Veer's runtime values made by hand (`V.v2`, `V.colour`,
/// `V.states`) is in "Veer's own values" below, so they're easy to swap
/// for host tools of Veer's own later.
const HOST: &str = r#"
local V, parts = ...

-- Veer's own values, as the engine makes them. Kept together here.

-- A `Vector2`.
local function v2(x, y)
	return V.v2(x, y)
end

-- The option of the library's state `state` (`Clip`, `Look`, `Facing`) named `name`, or
-- nothing when there's no name, or it's one Veer can't use (left out of the state).
local function option(state: string, name)
	if name == nil then
		return nil
	end
	local options = V.states[state]
	return if options == nil then nil else options[name]
end

-- A value chosen in the editor for a field, as Veer code holds it: `kind` is what the field
-- holds ("int", "float", "bool", "string", "Vector2", "Colour", or a state's name for one of
-- its options, `value` the option's path, `Combat.Melee`). The engine checked it fits first.
local function given_value(kind: string, value)
	if kind == "int" or kind == "float" or kind == "bool" or kind == "string" then
		return value
	elseif kind == "Vector2" then
		return V.v2(value[1], value[2])
	elseif kind == "Colour" then
		return V.colour(value[1], value[2], value[3], value[4])
	end
	-- A state keeps each option by its whole path (`Combat.Melee`).
	local state = V.states[kind]
	local at = if state == nil then nil else state[value]
	if at == nil or at.group then
		error("There's no option `" .. tostring(value) .. "` in `" .. kind .. "` to give this.", 0)
	end
	return at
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

local E = { ids = ids, entity = entity, v2 = v2, option = option, named = named }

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

-- Puts a new module of the template `module` on entity `id`, with `entity` filled in and the
-- values chosen in the editor (`{ { name, kind, value }, … }`) given before its `init` runs.
return function(module: string, id: number, chosen)
	local fields = { entity = entity(id) }
	for _, one in chosen or {} do
		fields[one[1]] = given_value(one[2], one[3])
	end
	V.attach(module, fields)
end
"#;
