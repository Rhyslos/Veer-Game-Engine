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

-- An action's name (an option's path is its name), or a plain problem when it's nothing.
local function named(action, tool: string): string
	if action == nil then
		V.stop(
			"Input." .. tool .. "( … ) was given nothing: give it one of the game's actions, like `Action.Jump`."
		)
	end
	return action.path
end

-- `Input`: the game's actions.
V.hosted = {
	Input = {
		isPressed = function(_, action)
			return engine.pressed(named(action, "isPressed"))
		end,
		isHeld = function(_, action)
			return engine.held(named(action, "isHeld"))
		end,
		isReleased = function(_, action)
			return engine.released(named(action, "isReleased"))
		end,
		axis = function(_, action)
			local x, y = engine.axis(named(action, "axis"))
			return V.v2(x, y)
		end,
	},
}

return function(module: string, id: number)
	V.attach(module, { entity = entity(id) })
end
