use super::*;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::tiles::TileMap;
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;

/// A world with ground: a tile map, solid, its cells a unit each, painted
/// from -10 to 10 across at row -1 (its top at 0), and a wall at x = 5
/// two cells high.
fn ground() -> World {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -10..=10 {
        map.set((x, -1), Some("Grass"));
    }
    map.set((5, 0), Some("Grass"));
    map.set((5, 1), Some("Grass"));
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(map);
    entity.collider = Some(Collider::solid(Shape::Tiles));
    world
}

/// A character, a unit square standing on its feet at `at`.
fn character(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1.0e-4 && (a[1] - b[1]).abs() < 1.0e-4
}

#[test]
fn it_lands_on_the_ground_however_fast_it_falls() {
    for fall in [0.5, 3.0, 1_000.0] {
        let mut world = ground();
        let hero = character(&mut world, [0.0, 2.0]);
        let touched = world.move_by(hero, [0.0, -fall], PER_UNIT).unwrap();
        let expected = if fall < 2.0 { 2.0 - fall } else { 0.0 };
        assert!(near(place(&world, hero), [0.0, expected]), "{fall}");
        assert_eq!(touched.ground, fall >= 2.0, "{fall}");
        assert!(!touched.wall && !touched.ceiling);
    }
}

#[test]
fn standing_still_on_the_ground_is_on_the_ground() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    let touched = world.move_by(hero, [0.0, 0.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
}

#[test]
fn walking_along_tiles_isnt_stopped_by_their_seams() {
    let mut world = ground();
    let hero = character(&mut world, [-3.0, 0.0]);
    for _ in 0..60 {
        let touched = world.move_by(hero, [0.05, -0.01], PER_UNIT).unwrap();
        assert!(touched.ground && !touched.wall);
    }
    assert!(near(place(&world, hero), [0.0, 0.0]));
}

#[test]
fn a_wall_stops_it_going_across() {
    let mut world = ground();
    let hero = character(&mut world, [3.0, 0.0]);
    let touched = world.move_by(hero, [10.0, 0.0], PER_UNIT).unwrap();
    assert!(touched.wall && touched.ground);
    // The wall's left side is at 5; the hero is half a unit wide each way.
    assert!(near(place(&world, hero), [4.5, 0.0]));
    // Leaving the wall isn't stopped.
    let touched = world.move_by(hero, [-1.0, 0.0], PER_UNIT).unwrap();
    assert!(!touched.wall);
    assert!(near(place(&world, hero), [3.5, 0.0]));
}

#[test]
fn a_ceiling_stops_it_going_up() {
    let mut world = ground();
    let roof = world.spawn("Roof", Transform::at([0.0, 3.0]));
    world.get_mut(roof).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [4.0, 1.0],
        offset: [0.0, 0.5],
    }));
    let hero = character(&mut world, [0.0, 0.0]);
    let touched = world.move_by(hero, [0.0, 5.0], PER_UNIT).unwrap();
    assert!(touched.ceiling && !touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
}

#[test]
fn one_way_platforms_block_only_from_above() {
    let mut world = World::default();
    let shelf = world.spawn("Shelf", Transform::at([0.0, 2.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [4.0, 0.25],
            offset: [0.0, -0.125],
        })
    });
    let hero = character(&mut world, [0.0, 0.0]);
    // Jumping up through it from below.
    let touched = world.move_by(hero, [0.0, 2.5], PER_UNIT).unwrap();
    assert!(!touched.ceiling && !touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.5]));
    // Coming down onto it.
    let touched = world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
    // Walking off its side isn't a wall.
    let touched = world.move_by(hero, [5.0, 0.0], PER_UNIT).unwrap();
    assert!(!touched.wall && !touched.ground);
}

/// A one-way shelf four units wide, its top at 2, over `world`.
fn shelf(world: &mut World) -> EntityId {
    let shelf = world.spawn("Shelf", Transform::at([0.0, 2.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [4.0, 0.25],
            offset: [0.0, -0.125],
        })
    });
    shelf
}

#[test]
fn dropping_down_falls_through_a_one_way_platform_until_clear_of_it() {
    let mut world = ground();
    shelf(&mut world);
    let hero = character(&mut world, [0.0, 2.0]);
    assert!(world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap().ground);
    assert!(world.drop_down(hero, PER_UNIT));
    // It no longer stands on the shelf, and falls a little at a time
    // through it onto the ground below.
    let mut on_ground = false;
    for _ in 0..200 {
        on_ground = world.move_by(hero, [0.0, -0.02], PER_UNIT).unwrap().ground;
        if on_ground {
            break;
        }
    }
    assert!(on_ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
    // Clear of it, the shelf holds again: jumping up through it, it lands
    // back on top.
    world.move_by(hero, [0.0, 2.5], PER_UNIT);
    let touched = world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
}

#[test]
fn dropping_down_is_nothing_on_solid_ground_or_in_the_air() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    assert!(!world.drop_down(hero, PER_UNIT));
    assert!(world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
    world.move_by(hero, [0.0, 1.0], PER_UNIT);
    assert!(!world.drop_down(hero, PER_UNIT));
}

/// A platform two units wide, its top at 1, on `world`, carrying what
/// stands on it if `carries`.
fn lift(world: &mut World, carries: bool) -> EntityId {
    let lift = world.spawn("Lift", Transform::at([0.0, 1.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider {
        carries,
        ..Collider::solid(Shape::Box {
            size: [2.0, 0.5],
            offset: [0.0, -0.25],
        })
    });
    lift
}

#[test]
fn a_platform_that_carries_takes_what_stands_on_it_along() {
    let mut world = World::default();
    let lift = lift(&mut world, true);
    let hero = character(&mut world, [0.5, 1.0]);
    assert!(world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap().ground);
    // Across, up and down, however it's moved: the hero goes with it,
    // still standing on it, on top of its own move.
    for (shift, own) in [
        ([1.0, 0.0], [0.0, -0.01]),
        ([0.0, 0.5], [0.25, -0.01]),
        ([-0.5, -0.75], [0.0, -0.01]),
    ] {
        let was = place(&world, hero);
        let at = world.get(lift).unwrap().local.position;
        world.get_mut(lift).unwrap().local.position = [at[0] + shift[0], at[1] + shift[1]];
        assert!(
            world.move_by(hero, own, PER_UNIT).unwrap().ground,
            "{shift:?}"
        );
        let to = [was[0] + shift[0] + own[0], was[1] + shift[1]];
        assert!(
            near(place(&world, hero), to),
            "{shift:?}: {:?}",
            place(&world, hero)
        );
    }
}

#[test]
fn a_platform_that_doesnt_carry_leaves_what_stands_on_it_behind() {
    let mut world = World::default();
    let lift = lift(&mut world, false);
    let hero = character(&mut world, [0.5, 1.0]);
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    world.get_mut(lift).unwrap().local.position = [1.0, 1.0];
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    assert!(near(place(&world, hero), [0.5, 1.0]));
}

#[test]
fn a_platform_moved_by_its_parent_carries_too_and_walls_still_stop() {
    let mut world = World::default();
    let mover = world.spawn("Mover", Transform::default());
    let lift = world.spawn_child(mover, "Lift", Transform::at([0.0, 1.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider {
        carries: true,
        ..Collider::solid(Shape::Box {
            size: [2.0, 0.5],
            offset: [0.0, -0.25],
        })
    });
    let wall = world.spawn("Wall", Transform::at([2.0, 1.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 3.0],
        offset: [0.5, 0.0],
    }));
    let hero = character(&mut world, [0.5, 1.0]);
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    world.get_mut(mover).unwrap().local.position = [3.0, 0.0];
    let touched = world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap();
    // The wall's left side is at 2; the hero is half a unit wide.
    assert!(
        near(place(&world, hero), [1.5, 0.99]),
        "{:?}",
        place(&world, hero)
    );
    assert!(!touched.ground, "the lift went on without it");
}

#[test]
fn half_off_a_ledge_is_still_on_the_ground() {
    let mut world = ground();
    // The ground ends at 11 (cell 10's right side); the hero's left side
    // is a sliver inside it.
    let hero = character(&mut world, [11.45, 0.0]);
    assert!(world.move_by(hero, [0.0, -0.1], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, hero), [11.45, 0.0]));
    // Fully past it, it falls.
    let touched = world.move_by(hero, [0.1, -0.1], PER_UNIT).unwrap();
    assert!(!touched.ground);
    assert!(near(place(&world, hero), [11.55, -0.1]));
}

#[test]
fn only_colliders_on_a_shared_layer_block() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    let ghost = character(&mut world, [2.0, 0.0]);
    // On the same layer, they block each other.
    assert!(world.move_by(hero, [3.0, 0.0], PER_UNIT).unwrap().wall);
    assert!(near(place(&world, hero), [1.0, 0.0]));
    // The other on layer 2 alone: the hero walks through it, and it
    // falls through the ground, which is on layer 1.
    world
        .get_mut(ghost)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 0b10;
    assert!(!world.move_by(hero, [3.0, 0.0], PER_UNIT).unwrap().wall);
    assert!(near(place(&world, hero), [4.0, 0.0]));
    assert!(!world.move_by(ghost, [0.0, -1.0], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, ghost), [2.0, -1.0]));
}

#[test]
fn its_own_children_dont_block_it_and_a_child_moves_in_its_parents_terms() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 2.0]);
    let sword = world.spawn_child(hero, "Sword", Transform::at([0.0, -0.5]));
    world.get_mut(sword).unwrap().collider = Some(Collider::solid(NEW_BOX));
    // The sword under the hero doesn't hold it up.
    world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(near(place(&world, hero), [0.0, 1.0]));

    let mut world = ground();
    let parent = world.spawn(
        "Big",
        Transform {
            scale: 2.0,
            flip_x: true,
            ..Transform::at([1.0, 5.0])
        },
    );
    let child = world.spawn_child(parent, "Small", Transform::default());
    world.get_mut(child).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let touched = world.move_by(child, [0.0, -100.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    // Its box is grown with its parent: two units, standing on the ground.
    assert!(near(place(&world, child), [1.0, 0.0]));
}

#[test]
fn parents_and_grandparents_never_block_it_but_brothers_and_sisters_do() {
    let mut world = World::default();
    // A grandparent and a parent, each a big solid box round the child.
    let grandparent = world.spawn("Ship", Transform::default());
    let parent = world.spawn_child(grandparent, "Deck", Transform::default());
    for id in [grandparent, parent] {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
            size: [10.0, 0.5],
            offset: [0.0, -0.25],
        }));
    }
    let child = world.spawn_child(parent, "Sailor", Transform::at([0.0, 1.0]));
    world.get_mut(child).unwrap().collider = Some(Collider::solid(NEW_BOX));
    // Falling, neither its parent's box nor its grandparent's stops it.
    let touched = world.move_by(child, [0.0, -3.0], PER_UNIT).unwrap();
    assert!(!touched.ground);
    assert!(near(place(&world, child), [0.0, -2.0]));
    // Nor does it stop them: its grandparent moves down through it.
    world.get_mut(child).unwrap().local.position = [0.0, -2.0];
    let touched = world.move_by(grandparent, [0.0, -5.0], PER_UNIT).unwrap();
    assert!(!touched.ground);

    // A brother still stands on his sister.
    let mut world = World::default();
    let parent = world.spawn("Family", Transform::default());
    let sister = world.spawn_child(parent, "Sister", Transform::default());
    let brother = world.spawn_child(parent, "Brother", Transform::at([0.0, 3.0]));
    for id in [sister, brother] {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let touched = world.move_by(brother, [0.0, -5.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, brother), [0.0, 1.0]));
}

#[test]
fn something_already_overlapped_lets_it_out_and_nonsense_moves_nothing() {
    let mut world = ground();
    let hero = character(&mut world, [5.0, 0.5]);
    world.move_by(hero, [-3.0, 0.0], PER_UNIT).unwrap();
    assert!(near(place(&world, hero), [2.0, 0.5]));
    world
        .move_by(hero, [f32::NAN, f32::INFINITY], PER_UNIT)
        .unwrap();
    assert!(near(place(&world, hero), [2.0, 0.5]));
    world.despawn(hero);
    assert_eq!(world.move_by(hero, [1.0, 0.0], PER_UNIT), None);
}

#[test]
fn a_point_without_a_box_moves_and_lands_too() {
    let mut world = ground();
    let dot = world.spawn("Dot", Transform::at([0.5, 3.0]));
    let touched = world.move_by(dot, [0.0, -10.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, dot), [0.5, 0.0]));
}

#[test]
fn a_turned_character_doesn_t_sink_into_the_ground() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    world.get_mut(hero).unwrap().local.rotation = 0.3;
    for _ in 0..10 {
        let touched = world.move_by(hero, [0.1, -0.01], PER_UNIT).unwrap();
        assert!(touched.ground);
    }
    assert!(near(place(&world, hero), [1.0, 0.0]));
}
