-- The engine's side of game code's library (docs/game-code.md), for game code written in Veer.
-- Veer's language stays apart from the engine (its rulebook's section 18): the engine gives
-- it a library, `game.vr` (see `bridge.rs`, `library`), whose stand-in methods are replaced
-- here by the engine's own, and gives every module `entity`, filled in here.
--
-- Run once Veer's runtime is loaded, before the program, given Veer's helpers (`V`). It uses
-- only the engine's fixed list of calls, the `engine` table. It gives back `put_on(module,
-- id)`, which puts a new module of that template on entity `id`.

local V = ...

-- An entity, as Veer code sees it: a table standing for the engine's entity, its parts read
-- from and written to the engine as they're used. Turns are degrees in Veer and radians
-- in the engine. The same entity is always the same table, so `==` works.
local ids = setmetatable({}, { __mode = "k" })
local meta = { __shown = "Entity" }

-- The option of the library's state `state` (`Clip`, `Look`, `Facing`) named `name`, or
-- nothing when there's no name, or it's one Veer can't use (left out of the state).
local function option(state: string, name)
	if name == nil then
		return nil
	end
	local options = V.states[state]
	return if options == nil then nil else options[name]
end

-- A state's option given to the engine, or a plain problem when it's nothing.
local function named(value, tool: string, like: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it one of the game's " .. like .. ".")
	end
	return value.path
end

-- `entity.heard(event)`: whether the clip its look plays showed a frame with that event
-- since the last tick.
local function heard(e, event)
	return engine.heard(ids[e], named(event, "entity.heard( … )", "frame events, like `FrameEvent.Step`"))
end

meta.__index = function(e, key)
	local id = ids[e]
	if key == "__gone" then
		return not engine.exists(id)
	elseif key == "v_position" then
		local x, y = engine.position(id)
		if x == nil then
			return nil
		end
		return V.v2(x, y)
	elseif key == "v_turn" then
		local turn = engine.rotation(id)
		return if turn == nil then nil else math.deg(turn)
	elseif key == "v_size" then
		return engine.scale(id)
	elseif key == "v_mirrored" then
		return engine.flipped(id)
	elseif key == "v_clip" then
		return option("Clip", engine.clip(id))
	elseif key == "v_look" then
		return option("Look", engine.clip_look(id))
	elseif key == "v_facing" then
		return option("Facing", engine.facing(id))
	elseif key == "v_heard" then
		return heard
	end
	return nil
end

meta.__newindex = function(e, key, value)
	local id = ids[e]
	if key == "v_position" then
		engine.set_position(id, value.x, value.y)
	elseif key == "v_turn" then
		engine.set_rotation(id, math.rad(value))
	elseif key == "v_size" then
		engine.set_scale(id, value)
	elseif key == "v_mirrored" then
		engine.set_flipped(id, value)
	elseif key == "v_clip" then
		-- `nothing` changes nothing: the clip playing carries on.
		if value ~= nil then
			engine.set_clip(id, value.path)
		end
	elseif key == "v_look" then
		-- `nothing` is the clips' own picture.
		engine.set_clip_look(id, if value == nil then nil else value.path)
	elseif key == "v_facing" then
		if value ~= nil then
			engine.set_facing(id, value.path)
		end
	end
end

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

-- `Input`: the game's actions; and the entity's `heard`, for a module that's an `Entity`.
V.hosted = {
	Entity = { heard = heard },
	Input = {
		isPressed = function(_, action)
			return engine.pressed(named(action, "Input.isPressed( … )", "actions, like `Action.Jump`"))
		end,
		isHeld = function(_, action)
			return engine.held(named(action, "Input.isHeld( … )", "actions, like `Action.Jump`"))
		end,
		isReleased = function(_, action)
			return engine.released(named(action, "Input.isReleased( … )", "actions, like `Action.Jump`"))
		end,
		axis = function(_, action)
			local x, y = engine.axis(named(action, "Input.axis( … )", "actions, like `Action.Jump`"))
			return V.v2(x, y)
		end,
	},
}

return function(module: string, id: number)
	V.attach(module, { entity = entity(id) })
end
