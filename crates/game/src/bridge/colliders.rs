//! Colliders: what blocks at a point in the world (solid, one-way or
//! nothing), moving an entity against them and saying what it touched,
//! dropping through one-way platforms, a collider's layers (one bit
//! each), and line traces. In game code, `entity.move`, `isOnGround`,
//! `hitWall`, `hitCeiling`, `dropDown`, `layers` and `lineTrace`,
//! `Colliders.at` and `Colliders.lineTrace`, and `Collider`,
//! `TraceOneWay` and `Hit`.

use super::context::{change_entity, context, from_number, on_entity, real, to_number};
use veer::mlua::{self, Lua};

/// Its states and modules in game code's library.
pub(super) const LIBRARY: &str = "-- What blocks at a point: solid from every side, or one-way (solid
-- only from above).
export state Collider = [Solid, OneWay];

-- How a line trace meets one-way platforms and lines of ground.
export state TraceOneWay = [FromAbove, Always, Never];

-- What a line trace hit first: where, which way the surface faces, and
-- how far along; its `entity` is the one whose collider it hit.
export module Hit {
    has {
        Vector2 point: [0, 0];
        Vector2 normal: [0, 0];
        float distance: 0;
    }
}

export single module Colliders {
    method Collider at(Vector2 point) { return nothing; }
    method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) { return nothing; }
}
";

/// Its events in game code's `Entity`, sent by its moves: `Landed`, as a
/// move comes down onto the ground after being in the air, and `HitWall`,
/// as a move starts touching a wall going across.
pub(super) const ENTITY_EVENTS: &str = "    event Landed();
    event HitWall();
";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        Array(int) layers: [1];
";

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    method move(Vector2 distance) { }
    method bool isOnGround() { return false; }
    method bool hitWall() { return false; }
    method bool hitCeiling() { return false; }
    method dropDown() { }
    method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) { return nothing; }
";

/// Its side of game code's library in Luau: `entity.move(distance)` and
/// what its last move touched (kept on the Luau side for each entity),
/// `entity.dropDown()`, `entity.layers` (a plain list of the layers'
/// numbers, lowest first; a plain mistake naming the entity for one with
/// no collider), line traces giving a `Hit`, and `Colliders`.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, option = E.ids, E.option

-- What each entity's last `move` touched, kept until its next one.
local touched = setmetatable({}, { __mode = "k" })

-- `entity.move(by)`: moves it by `by` in the world as far as colliders let it. It sends
-- `Landed` coming down onto the ground after a move in the air (not on its first move, which
-- only finds where it stands), and `HitWall` as it starts touching a wall, each heard when
-- the code that moved it ends.
local function move(e, by)
	if by == nil then
		V.stop("entity.move( … ) was given nothing: give it how far to go, like `[1, 0] * delta`.")
	end
	local ground, wall, ceiling = engine.move_by(ids[e], by.x, by.y)
	local last = touched[e]
	local now = { ground = ground == true, wall = wall == true, ceiling = ceiling == true }
	touched[e] = now
	if now.ground and last ~= nil and not last.ground then
		E.send(e, "Landed")
	end
	if now.wall and (last == nil or not last.wall) then
		E.send(e, "HitWall")
	end
end

-- `entity.isOnGround()`, `entity.hitWall()`, `entity.hitCeiling()`: what its last move
-- touched; false before it has moved.
local function toucher(what: string)
	return function(e)
		local last = touched[e]
		return last ~= nil and last[what]
	end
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
		E.v2(px, py),
		"v_normal",
		E.v2(nx, ny),
		"v_distance",
		distance,
		"v_entity",
		E.entity(id)
	)
end

return {
	get = { layers = layers },
	set = { layers = set_layers },
	entity = {
		move = move,
		isOnGround = toucher("ground"),
		hitWall = toucher("wall"),
		hitCeiling = toucher("ceiling"),
		-- `entity.dropDown()`: the one-way platforms it stands on stop holding it until it has
		-- fallen clear of them.
		dropDown = function(e)
			engine.drop_down(ids[e])
		end,
		-- `entity.lineTrace(from, to, layers, oneWay, infinite)`: as `Colliders.lineTrace`, but
		-- blind to the entity's own family (itself, its parents and children), and seeing its
		-- layers unless given others.
		lineTrace = function(e, from, to, layers, oneWay, infinite)
			return cast(ids[e], from, to, layers, oneWay, infinite, "entity.lineTrace( … )")
		end,
	},
	hosted = {
		Colliders = {
			-- `Colliders.lineTrace(from, to, layers, oneWay, infinite)`: the first collider along
			-- the line, on any layer unless given some, as a `Hit`; nothing if the way is clear.
			lineTrace = function(_, from, to, layers, oneWay, infinite)
				return cast(nil, from, to, layers, oneWay, infinite, "Colliders.lineTrace( … )")
			end,
			-- `Colliders.at(point)`: what blocks at a point in the world: `Collider.Solid` if
			-- anything solid is there, `Collider.OneWay` if only one-way colliders are, nothing if
			-- nothing is.
			at = function(_, point)
				if point == nil then
					V.stop("Colliders.at( … ) was given nothing: give it a point in the world, like `[3, 0]`.")
				end
				return option("Collider", engine.collider_at(point.x, point.y))
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Colliders. A tile map's cells are measured at the game's pixels a
    // unit, as they're drawn.
    call!(lua, engine, "collider_at", |lua, (x, y): (f64, f64)| {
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
    call!(
        lua,
        engine,
        "move_by",
        |lua, (id, x, y): (f64, f64, f64)| {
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
        }
    );

    // Letting an entity drop down through the one-way platforms it
    // stands on, until it has fallen clear of them.
    call!(lua, engine, "drop_down", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id).is_some_and(|id| c.world.drop_down(id, c.per_unit))
        })
    });

    // A collider's layers, one bit each, layer 1 the lowest: nothing for
    // an entity with no collider. Setting them says whether it had one.
    call!(lua, engine, "layers", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            e.collider.as_ref().map(|c| f64::from(c.layers))
        })?
        .flatten())
    });
    call!(lua, engine, "set_layers", |lua, (id, bits): (f64, f64)| {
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

    // The first collider along a line from one point to another: whose,
    // where, the surface's normal and how far, or nothing. `caster`, an
    // entity's number or nothing, is ignored with its family, its layers
    // seen unless `layers` (one bit each) says which; `one_way` is how
    // one-way platforms and lines are met; `infinite` goes on past `to`.
    call!(lua, engine, "ray", |lua,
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
    Ok(())
}
