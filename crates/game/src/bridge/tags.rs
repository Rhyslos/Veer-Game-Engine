//! Tags: labels on entities, from the project's list, that game code asks
//! about. In game code, the state `Tag`, `entity.hasTag`, `addTag` and
//! `removeTag`, and `World`: the entities with a tag (`tagged`), those
//! within a distance of a place (`within`), and the nearest (`nearest`).
//! Places are where entities are in the world, their parents' moves
//! included; distances are in world units.

use super::context::{change_entity, context, on_entity, real, to_number};
use super::library::options;
use crate::world::{EntityId, World};
use veer::mlua::{self, Lua};

/// An option standing in for the game's tags when it has none Veer can
/// use, so `Tag` is always there to import.
const NO_TAGS: &str = "NoTagsYet";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    method bool hasTag(Tag tag) { return false; }
    method addTag(Tag tag) { }
    method removeTag(Tag tag) { }
";

/// Its state and module in game code's library.
pub(super) fn library(tags: &[String]) -> String {
    format!(
        "-- The game's tags, as named in Project settings › Tags.
export state Tag = [{}];

-- Asking for things by tag, and near a place.
export single module World {{
    method Array(Entity) tagged(Tag tag) {{ return []; }}
    method Array(Entity) within(Vector2 at, float distance, Tag tag) {{ return []; }}
    method Entity nearest(Vector2 at, Tag tag) {{ return nothing; }}
}}
",
        options(tags, NO_TAGS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, named = E.ids, E.named
local LIKE = "tags, like `Tag.Enemy`"

local function entities(numbers)
	local found = {}
	for _, n in numbers do
		table.insert(found, E.entity(n))
	end
	return V.list(found, "Entity")
end

local function place(at, tool: string)
	if at == nil then
		V.stop(tool .. " was given nothing: give it a place, like `entity.position`.")
	end
	return at.x, at.y
end

return {
	entity = {
		hasTag = function(e, tag)
			return engine.has_tag(ids[e], named(tag, "entity.hasTag( … )", LIKE))
		end,
		addTag = function(e, tag)
			engine.add_tag(ids[e], named(tag, "entity.addTag( … )", LIKE))
		end,
		removeTag = function(e, tag)
			engine.remove_tag(ids[e], named(tag, "entity.removeTag( … )", LIKE))
		end,
	},
	hosted = {
		World = {
			tagged = function(_, tag)
				return entities(engine.tagged(named(tag, "World.tagged( … )", LIKE)))
			end,
			within = function(_, at, distance, tag)
				local x, y = place(at, "World.within( … )")
				local name = named(tag, "World.within( … )", LIKE)
				return entities(engine.within(x, y, distance, name))
			end,
			nearest = function(_, at, tag)
				local x, y = place(at, "World.nearest( … )")
				local found = engine.nearest(x, y, named(tag, "World.nearest( … )", LIKE))
				if found == nil then
					return nil
				end
				return E.entity(found)
			end,
		},
	},
}
"#;

/// The entities with `tag` in `world`, by their numbers' order, with how
/// far each is from `at` (where it is in the world).
fn tagged_at(world: &World, tag: &str, at: [f32; 2]) -> Vec<(EntityId, f32)> {
    world
        .iter()
        .filter(|(_, e)| e.tags.iter().any(|t| t == tag))
        .filter_map(|(id, _)| {
            let place = world.world_transform(id)?.position;
            Some((id, (place[0] - at[0]).hypot(place[1] - at[1])))
        })
        .collect()
}

/// The entities with `tag` within `distance` of `at`, nearest first (by
/// their numbers where two are as near).
pub fn within(world: &World, tag: &str, at: [f32; 2], distance: f32) -> Vec<EntityId> {
    let mut found: Vec<(EntityId, f32)> = tagged_at(world, tag, at)
        .into_iter()
        .filter(|(_, d)| *d <= distance)
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().map(|(id, _)| id).collect()
}

/// The entity with `tag` nearest `at`, if any has it.
pub fn nearest(world: &World, tag: &str, at: [f32; 2]) -> Option<EntityId> {
    tagged_at(world, tag, at)
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "has_tag", |lua, (id, tag): (f64, String)| {
        Ok(on_entity(lua, id, |e| e.tags.contains(&tag))?.unwrap_or(false))
    });
    call!(lua, engine, "add_tag", |lua, (id, tag): (f64, String)| {
        change_entity(lua, id, |e| {
            if !e.tags.contains(&tag) && e.tags.len() < crate::world::MOST_TAGS {
                e.tags.push(tag);
            }
        })
    });
    call!(
        lua,
        engine,
        "remove_tag",
        |lua, (id, tag): (f64, String)| {
            change_entity(lua, id, |e| e.tags.retain(|t| *t != tag))
        }
    );
    call!(lua, engine, "tagged", |lua, tag: String| {
        context(lua, |c| {
            c.world
                .iter()
                .filter(|(_, e)| e.tags.contains(&tag))
                .map(|(id, _)| to_number(id))
                .collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "within", |lua,
                                  (x, y, distance, tag): (
        f64,
        f64,
        f64,
        String
    )| {
        let [x, y, distance] = real("World.within", [x, y, distance])?;
        context(lua, |c| {
            within(&c.world, &tag, [x as f32, y as f32], distance as f32)
                .into_iter()
                .map(to_number)
                .collect::<Vec<f64>>()
        })
    });
    call!(
        lua,
        engine,
        "nearest",
        |lua, (x, y, tag): (f64, f64, String)| {
            let [x, y] = real("World.nearest", [x, y])?;
            context(lua, |c| {
                nearest(&c.world, &tag, [x as f32, y as f32]).map(to_number)
            })
        }
    );
    Ok(())
}
