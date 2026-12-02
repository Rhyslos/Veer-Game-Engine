-- The test scene's game code, hand-written in Luau until the Veer language
-- arrives (step 24), when it's rewritten in Veer and this file is deleted.
-- It's never offered to game makers. It uses only the engine's fixed list
-- of calls (the `engine` table).
--
-- The player (a top-level entity named Player) walks with Move, leans into
-- its walk and jumps with Jump. What it adds to its place and turn (the
-- jump's height, the lean) is taken off again the next tick before
-- anything else, so a player moved by hand while playing keeps where it
-- was put.

local WALK = 4 -- units a second
local JUMP = 7 -- units a second, leaving the ground
local FALL = 28 -- units a second, each second
local LEAN = 0.2 -- radians, into the walk

local player = nil
local height, rising, lean = 0, 0, 0

function start()
	for _, id in engine.entities() do
		if engine.parent(id) == nil and engine.name(id) == "Player" then
			player = id
			return
		end
	end
end

function tick()
	if player == nil or not engine.exists(player) then
		return
	end
	local dt = engine.delta()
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
