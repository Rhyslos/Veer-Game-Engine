use super::*;
use crate::history::History;
use crate::world::{EntityId, Transform, World};

/// A unit box standing on `at`.
fn standing(at: [f32; 2]) -> Area {
    [[at[0] - 0.5, at[1]], [at[0] + 0.5, at[1] + 1.0]]
}

/// Every entity's box: a unit box standing on its place.
fn unit(_: EntityId, _: &crate::world::Entity, placed: &Transform) -> Option<Area> {
    Some(standing(placed.position))
}

/// The entities whose unit box meets `area`, by looking at every one.
fn every(world: &World, area: Area) -> Vec<EntityId> {
    world
        .iter()
        .filter(|(id, _)| {
            meet(
                &standing(world.world_transform(*id).unwrap().position),
                &area,
            )
        })
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn finds_what_meets_a_box_and_nothing_else() {
    let mut world = World::default();
    let near = world.spawn("Near", Transform::at([1.0, 1.0]));
    let edge = world.spawn("Edge", Transform::at([5.0, 0.0]));
    let _far = world.spawn("Far", Transform::at([100.0, 100.0]));
    let found = world.seen_in([[0.0, 0.0], [4.5, 4.0]], 0, unit);
    assert_eq!(found, vec![near, edge], "touching the edge counts");
}

#[test]
fn what_is_found_is_in_the_order_of_its_numbers() {
    let mut grid = Grid::default();
    let mut world = World::default();
    let ids: Vec<_> = (0..20)
        .map(|n| world.spawn(&n.to_string(), Transform::default()))
        .collect();
    for id in ids.iter().rev() {
        grid.set(*id, [[0.0, 0.0], [9.0, 9.0]]);
    }
    assert_eq!(
        grid.find([[1.0, 1.0], [2.0, 2.0]]),
        ids,
        "each once, in order"
    );
}

#[test]
fn moving_removing_and_adding_keep_it_current() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let b = world.spawn("B", Transform::at([50.0, 0.0]));
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    world.get_mut(b).unwrap().local.position = [1.0, 0.0];
    assert_eq!(world.seen_in(here, 0, unit), vec![a, b], "moved in");
    world.get_mut(a).unwrap().local.position = [-40.0, 0.0];
    assert_eq!(world.seen_in(here, 0, unit), vec![b], "moved out");
    world.despawn(b);
    assert!(world.seen_in(here, 0, unit).is_empty(), "removed");
    let c = world.spawn("C", Transform::at([0.5, 0.5]));
    assert_eq!(c.slot(), b.slot(), "the slot is reused");
    assert_eq!(
        world.seen_in(here, 0, unit),
        vec![c],
        "the new one, not the old"
    );
}

#[test]
fn children_move_with_their_parent() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::at([0.0, 0.0]));
    let child = world.spawn_child(parent, "Child", Transform::at([0.0, 2.0]));
    let grandchild = world.spawn_child(child, "Grandchild", Transform::at([0.0, 2.0]));
    let far = [[98.0, -10.0], [102.0, 10.0]];
    assert!(world.seen_in(far, 0, unit).is_empty());
    world.get_mut(parent).unwrap().local.position = [100.0, 0.0];
    assert_eq!(world.seen_in(far, 0, unit), vec![parent, child, grandchild]);
}

#[test]
fn undo_and_redo_keep_it_current() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let mut history = History::new(&world);
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    world.get_mut(a).unwrap().local.position = [30.0, 0.0];
    let b = world.spawn("B", Transform::at([1.0, 0.0]));
    history.commit(&world, "Move and add");
    assert_eq!(world.seen_in(here, 0, unit), vec![b]);
    history.undo(&mut world);
    assert_eq!(world.seen_in(here, 0, unit), vec![a], "moved back, B gone");
    history.redo(&mut world);
    assert_eq!(world.seen_in(here, 0, unit), vec![b]);
}

#[test]
fn a_new_stamp_asks_every_entity_again() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let here = [[5.0, -1.0], [6.0, 1.0]];
    assert!(world.seen_in(here, 0, unit).is_empty());
    // The boxes are worked out differently now: everything is wider.
    let wide = |_: EntityId, _: &crate::world::Entity, placed: &Transform| {
        Some([
            [placed.position[0] - 10.0, placed.position[1]],
            [placed.position[0] + 10.0, placed.position[1] + 1.0],
        ])
    };
    assert!(
        world.seen_in(here, 0, wide).is_empty(),
        "same stamp: not asked"
    );
    assert_eq!(world.seen_in(here, 1, wide), vec![a], "a new stamp: asked");
}

#[test]
fn a_copy_makes_its_own_grid() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    let mut copy = world.clone();
    copy.get_mut(a).unwrap().local.position = [50.0, 0.0];
    assert!(copy.seen_in(here, 0, unit).is_empty());
    assert_eq!(
        world.seen_in(here, 0, unit),
        vec![a],
        "the first is untouched"
    );
}

#[test]
fn what_is_not_seen_is_never_found() {
    let mut world = World::default();
    let seen = world.spawn("Seen", Transform::default());
    world.spawn("Unseen", Transform::default());
    let only_seen = |id: EntityId, _: &crate::world::Entity, placed: &Transform| {
        (id == seen).then(|| standing(placed.position))
    };
    assert_eq!(
        world.seen_in([[-1.0, -1.0], [1.0, 1.0]], 0, only_seen),
        vec![seen]
    );
}

#[test]
fn big_boxes_and_nonsense_places() {
    let mut world = World::default();
    let ids: Vec<_> = (0..3)
        .map(|n| world.spawn(&n.to_string(), Transform::default()))
        .collect();
    let mut grid = Grid::default();
    grid.set(ids[0], [[-1.0e5, -1.0e5], [1.0e5, 1.0e5]]);
    grid.set(ids[1], [[f32::NAN, 0.0], [1.0, 1.0]]);
    grid.set(ids[2], [[1.0e30, 1.0e30], [1.0e30, 1.0e30]]);
    assert_eq!(grid.len(), 2, "a box that isn't real is left out");
    assert_eq!(
        grid.find([[0.0, 0.0], [1.0, 1.0]]),
        vec![ids[0]],
        "big, kept apart"
    );
    assert_eq!(
        grid.find([[1.0e30, 1.0e30], [1.0e30, 1.0e30]]),
        vec![ids[2]]
    );
    assert!(grid.find([[f32::NAN, 0.0], [1.0, 1.0]]).is_empty());
    assert_eq!(
        grid.find([[-1.0e30, -1.0e30], [1.0e30, 1.0e30]]),
        vec![ids[0], ids[2]],
        "a question bigger than the world"
    );
    grid.remove(ids[0]);
    grid.remove(ids[2]);
    assert!(grid.is_empty());
    assert!(grid.find([[-1.0e30, -1.0e30], [1.0e30, 1.0e30]]).is_empty());
}

mod random {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn the_grid_finds_what_looking_at_everything_finds(
            ops in prop::collection::vec((0u8..6, 0usize..12, -60.0f32..60.0, -60.0f32..60.0), 1..60),
            asks in prop::collection::vec((-60.0f32..60.0, -60.0f32..60.0, 0.0f32..30.0), 1..6),
        ) {
            let mut world = World::default();
            let mut history = History::new(&world);
            for (n, (op, pick, x, y)) in ops.iter().enumerate() {
                let living: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
                let target = living.get(pick % living.len().max(1)).copied();
                match (op, target) {
                    (0, _) | (_, None) => {
                        world.spawn(&n.to_string(), Transform::at([*x, *y]));
                    }
                    (1, Some(id)) => world.despawn(id),
                    (2, Some(id)) => {
                        world.spawn_child(id, &n.to_string(), Transform::at([*x / 4.0, *y / 4.0]));
                    }
                    (3, Some(_)) => {
                        history.commit(&world, "Step");
                        history.undo(&mut world);
                    }
                    (4, Some(id)) => world.get_mut(id).unwrap().local.rotation = *x,
                    (_, Some(id)) => world.get_mut(id).unwrap().local.position = [*x, *y],
                }
                // Asked now and then, so changes pile up between asks.
                if n % 3 == 0 {
                    world.seen_in([[0.0, 0.0], [1.0, 1.0]], 0, unit);
                }
            }
            for (x, y, side) in asks {
                let area = [[x, y], [x + side, y + side]];
                prop_assert_eq!(world.seen_in(area, 0, unit), every(&world, area));
            }
        }
    }
}
