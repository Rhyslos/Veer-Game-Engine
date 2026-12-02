-- The test scene's game code, until the Veer language arrives (step 24),
-- when it becomes a .vr file compiled to the same calls. It uses only the
-- engine's fixed list of calls (the `engine` table).
--
-- The player (a top-level entity named Player) walks with Move, leans into
-- its walk and jumps with Jump. Every other top-level entity with a look
-- hops now and then, each at its own pace, drawn from the engine's seeded
-- random numbers: the same every Play.
--
-- What it adds to a place (a hop's height, a lean) is taken off again the
-- next tick before anything else, so a thing moved by hand while playing
-- keeps where it was put.

local WALK = 4 -- units a second
local JUMP = 7 -- units a second, leaving the ground
local FALL = 28 -- units a second, each second
local LEAN = 0.2 -- radians, into the walk
local HOP = 0.4 -- units, a hop's height

local player = nil
local height, rising, lean = 0, 0, 0

-- Each hopper: its entity, how often it hops, when, and how high it is now.
local hoppers = {}

function start()
	for _, id in engine.entities() do
		if engine.parent(id) == nil then
			if player == nil and engine.name(id) == "Player" then
				player = id
			elseif engine.tint(id) ~= nil then
				table.insert(hoppers, {
					id = id,
					rate = 0.8 + 0.4 * engine.random(),
					phase = engine.random(),
					up = 0,
				})
			end
		end
	end
end

-- How high a hopper is at `time`: in the air for the first third of each hop.
local function hop_height(time, rate, phase)
	local along = (time * rate + phase) % 1
	local air = along * 3
	if air >= 1 then
		return 0
	end
	return HOP * math.sin(air * math.pi)
end

local function move_player(dt)
	if player == nil or not engine.exists(player) then
		return
	end
	local x, y = engine.position(player)
	local ground_x, ground_y = x, y - height
	local base_turn = engine.rotation(player) - lean

	local across, up = engine.axis("Move")
	ground_x += across * WALK * dt
	ground_y += up * WALK * dt
	if across ~= 0 then
		engine.set_flipped(player, across < 0)
	end
	lean += (-across * LEAN - lean) * math.min(12 * dt, 1)
	if engine.pressed("Jump") and height == 0 then
		rising = JUMP
	end
	rising -= FALL * dt
	height += rising * dt
	if height <= 0 then
		height, rising = 0, 0
	end

	engine.set_position(player, ground_x, ground_y + height)
	engine.set_rotation(player, base_turn + lean)
end

local function hop_all(time)
	for _, h in hoppers do
		if engine.exists(h.id) then
			local x, y = engine.position(h.id)
			local up = hop_height(time, h.rate, h.phase)
			if up ~= h.up then
				engine.set_position(h.id, x, y - h.up + up)
				h.up = up
			end
		end
	end
end

function tick()
	move_player(engine.delta())
	hop_all(engine.time())
end
