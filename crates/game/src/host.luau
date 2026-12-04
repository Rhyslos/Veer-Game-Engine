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

-- `entity.tileAt(cell)`: the tile its tile map shows at a cell, or nothing for an empty
-- cell or an entity with no tile map.
local function tileAt(e, cell)
	if cell == nil then
		V.stop("entity.tileAt( … ) was given nothing: give it a cell, like `[3, 0]`.")
	end
	return option("Tile", engine.tile(ids[e], cell.x, cell.y))
end

-- `entity.setTile(cell, tile)`: paints a cell of its tile map, or empties it with nothing.
local function setTile(e, cell, tile)
	if cell == nil then
		V.stop("entity.setTile( … ) was given nothing for its cell: give it one, like `[3, 0]`.")
	end
	engine.set_tile(ids[e], cell.x, cell.y, if tile == nil then nil else tile.path)
end

-- `entity.cellAt(point)`: the cell of its tile map a point in the world is in.
local function cellAt(e, point)
	if point == nil then
		V.stop("entity.cellAt( … ) was given nothing: give it a point in the world.")
	end
	local x, y = engine.cell_at(ids[e], point.x, point.y)
	if x == nil then
		V.stop("entity.cellAt( … ) is for an entity with a tile map, and this one has none.")
	end
	return V.v2(x, y)
end

-- What each entity's last `move` touched, kept until its next one.
local touched = setmetatable({}, { __mode = "k" })

-- `entity.move(by)`: moves it by `by` in the world as far as colliders let it.
local function move(e, by)
	if by == nil then
		V.stop("entity.move( … ) was given nothing: give it how far to go, like `[1, 0] * delta`.")
	end
	local ground, wall, ceiling = engine.move_by(ids[e], by.x, by.y)
	touched[e] = { ground = ground == true, wall = wall == true, ceiling = ceiling == true }
end

-- `entity.isOnGround()`, `entity.hitWall()`, `entity.hitCeiling()`: what its last move
-- touched; false before it has moved.
local function toucher(what: string)
	return function(e)
		local last = touched[e]
		return last ~= nil and last[what]
	end
end
local isOnGround, hitWall, hitCeiling = toucher("ground"), toucher("wall"), toucher("ceiling")

-- `entity.dropDown()`: the one-way platforms it stands on stop holding it until it has fallen
-- clear of them.
local function dropDown(e)
	engine.drop_down(ids[e])
end

-- `entity.layers`: its collider's layers, as a plain list of their numbers, from 1 to 16, so
-- `entity.layers.has(value: 2)` asks about layer 2. An entity with no collider has no layers:
-- a plain problem saying how to give it one.
local LAYERS = 16
local function no_collider(id)
	local name = engine.name(id) or "This entity"
	V.stop(
		"entity.layers is for an entity with a collider, and "
			.. name
			.. " has none: give it one in Properties, with + Component › Collider."
	)
end

local function layers(id)
	local bits = engine.layers(id)
	if bits == nil then
		if engine.exists(id) then
			no_collider(id)
		end
		return nil
	end
	local numbers = {}
	for n = 1, LAYERS do
		if bit32.btest(bits, bit32.lshift(1, n - 1)) then
			table.insert(numbers, n)
		end
	end
	return V.list(numbers, "int")
end

-- A list of layer numbers as one bit each, or a plain problem naming `tool` for a number
-- that isn't a layer.
local function layer_bits(list, tool: string)
	local bits = 0
	for _, n in V.each(list) do
		if type(n) ~= "number" or n ~= math.floor(n) or n < 1 or n > LAYERS then
			V.stop(tool .. " takes layer numbers from 1 to 16, and was given " .. tostring(n) .. ".")
		end
		bits = bit32.bor(bits, bit32.lshift(1, n - 1))
	end
	return bits
end

local function set_layers(id, list)
	if list == nil then
		V.stop("entity.layers was given nothing: give it a list of layer numbers, like `[1, 2]`.")
	end
	local bits = layer_bits(list, "entity.layers")
	if not engine.set_layers(id, bits) and engine.exists(id) then
		no_collider(id)
	end
end

-- The entity standing for the engine's entity numbered `id`: made below, once `meta` is whole.
local entity

-- A line trace from `from` to `to`, by entity `caster` (or nothing): the first collider along it
-- as a `Hit`, or nothing. `infinite` goes on past `to`, the same way. `tool` names the call in its problems.
local function cast(caster, from, to, layers, oneWay, infinite, tool: string)
	if from == nil or to == nil then
		V.stop(tool .. " was given nothing: give it two points in the world, like `entity.position` and `entity.position + [0, -2]`.")
	end
	local bits = if layers == nil then nil else layer_bits(layers, tool)
	local id, px, py, nx, ny, distance = engine.ray(
		caster,
		from.x,
		from.y,
		to.x,
		to.y,
		bits,
		if oneWay == nil then "FromAbove" else oneWay.path,
		infinite == true
	)
	if id == nil then
		return nil
	end
	local template = nil
	for _, m in V.modules or {} do
		if m.__shown == "Hit" then
			template = m
			break
		end
	end
	return V.new(
		template,
		"v_point",
		V.v2(px, py),
		"v_normal",
		V.v2(nx, ny),
		"v_distance",
		distance,
		"v_entity",
		entity(id)
	)
end

-- `entity.lineTrace(from, to, layers, oneWay, infinite)`: as `Colliders.lineTrace`, but blind to the entity's own
-- family (itself, its parents and children), and seeing its layers unless given others.
local function lineTrace(e, from, to, layers, oneWay, infinite)
	return cast(ids[e], from, to, layers, oneWay, infinite, "entity.lineTrace( … )")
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
	elseif key == "v_layers" then
		return layers(id)
	elseif key == "v_heard" then
		return heard
	elseif key == "v_tileAt" then
		return tileAt
	elseif key == "v_setTile" then
		return setTile
	elseif key == "v_cellAt" then
		return cellAt
	elseif key == "v_move" then
		return move
	elseif key == "v_isOnGround" then
		return isOnGround
	elseif key == "v_hitWall" then
		return hitWall
	elseif key == "v_hitCeiling" then
		return hitCeiling
	elseif key == "v_dropDown" then
		return dropDown
	elseif key == "v_lineTrace" then
		return lineTrace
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
	elseif key == "v_layers" then
		set_layers(id, value)
	end
end

local made = {}
function entity(id: number)
	local e = made[id]
	if e == nil then
		e = setmetatable({}, meta)
		ids[e] = id
		made[id] = e
	end
	return e
end

-- `Input`: the game's actions; `Colliders`: what blocks where; and the entity's methods, for a module that's an `Entity`.
V.hosted = {
	Entity = {
		heard = heard,
		tileAt = tileAt,
		setTile = setTile,
		cellAt = cellAt,
		move = move,
		isOnGround = isOnGround,
		hitWall = hitWall,
		hitCeiling = hitCeiling,
		dropDown = dropDown,
		lineTrace = lineTrace,
	},
	-- `Colliders.at(point)`: what blocks at a point in the world: `Collider.Solid` if anything
	-- solid is there, `Collider.OneWay` if only one-way colliders are, nothing if nothing is.
	-- `Camera.shake(intensity, seconds, camera)`: shakes the active camera, or the one given, by up
	-- to `intensity` units, dying away over `seconds`.
	Camera = {
		shake = function(_, intensity, seconds, camera)
			if intensity == nil or seconds == nil then
				V.stop("Camera.shake( … ) was given nothing: give it how strong and for how long, like `Camera.shake(0.3, 0.5)`.")
			end
			if not engine.shake(intensity, seconds, if camera == nil then nil else ids[camera]) then
				V.stop(
					"Camera.shake( … ) found no camera to shake: make one with Create › Camera and tick Active on its card, or give it a camera entity."
				)
			end
		end,
	},
	Colliders = {
		-- `Colliders.lineTrace(from, to, layers, oneWay, infinite)`: the first collider along the
		-- line, on any layer unless given some, as a `Hit`; nothing if the way is clear.
		lineTrace = function(_, from, to, layers, oneWay, infinite)
			return cast(nil, from, to, layers, oneWay, infinite, "Colliders.lineTrace( … )")
		end,
		at = function(_, point)
			if point == nil then
				V.stop("Colliders.at( … ) was given nothing: give it a point in the world, like `[3, 0]`.")
			end
			return option("Collider", engine.collider_at(point.x, point.y))
		end,
	},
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

-- Puts a new module of the template `module` on entity `id`, with `entity` filled in and the
-- values chosen in the editor (`{ { name, kind, value }, … }`) given before its `init` runs.
return function(module: string, id: number, chosen)
	local fields = { entity = entity(id) }
	for _, one in chosen or {} do
		fields[one[1]] = given_value(one[2], one[3])
	end
	V.attach(module, fields)
end
