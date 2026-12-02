use super::*;
use proptest::prelude::*;

fn family() -> (World, EntityId, EntityId, EntityId, EntityId) {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn("B", Transform::default());
    let child = world.spawn_child(a, "A's child", Transform::at([1.0, 0.0]));
    let grandchild = world.spawn_child(child, "Grandchild", Transform::at([0.0, 1.0]));
    (world, a, b, child, grandchild)
}

#[test]
fn rows_put_children_under_their_parents_deeper() {
    let (world, a, b, child, grandchild) = family();
    let rows = rows(&world, &HashSet::new());
    let order: Vec<(EntityId, usize, bool)> = rows
        .iter()
        .map(|r| (r.id, r.depth, r.has_children))
        .collect();
    assert_eq!(
        order,
        vec![
            (a, 0, true),
            (child, 1, true),
            (grandchild, 2, false),
            (b, 0, false)
        ]
    );
}

#[test]
fn a_folded_family_hides_its_children_but_not_itself() {
    let (world, a, b, child, _) = family();
    let folded: HashSet<EntityId> = [a].into();
    let ids: Vec<EntityId> = rows(&world, &folded).iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![a, b]);
    let folded: HashSet<EntityId> = [child].into();
    assert_eq!(rows(&world, &folded).len(), 3);
}

#[test]
fn an_empty_level_has_no_rows() {
    assert!(rows(&World::default(), &HashSet::new()).is_empty());
}

#[test]
fn reparenting_keeps_an_entity_where_it_is_in_the_world() {
    let (mut world, a, b, child, grandchild) = family();
    if let Some(e) = world.get_mut(b) {
        e.local = Transform {
            rotation: 0.5,
            scale: 2.0,
            flip_x: true,
            ..Transform::at([4.0, -1.0])
        };
    }
    let before = world.world_transform(grandchild).unwrap();
    assert!(reparent(&mut world, grandchild, Some(b)));
    assert_eq!(world.get(grandchild).unwrap().parent(), Some(b));
    assert!(world.get(child).unwrap().children().is_empty());
    let after = world.world_transform(grandchild).unwrap();
    assert!((before.position[0] - after.position[0]).abs() < 1e-4);
    assert!((before.position[1] - after.position[1]).abs() < 1e-4);
    assert!((before.rotation - after.rotation).abs() < 1e-4);
    assert!((before.scale - after.scale).abs() < 1e-4);
    assert_eq!(before.flip_x, after.flip_x);
    // Out of every parent: its world transform becomes its own.
    assert!(reparent(&mut world, grandchild, None));
    assert_eq!(world.get(grandchild).unwrap().parent(), None);
    let alone = world.get(grandchild).unwrap().local;
    assert!((alone.position[0] - before.position[0]).abs() < 1e-4);
    let _ = a;
}

#[test]
fn an_entity_never_goes_under_itself_or_its_own_children() {
    let (mut world, a, _, child, grandchild) = family();
    assert!(!reparent(&mut world, a, Some(grandchild)));
    assert!(!reparent(&mut world, a, Some(a)));
    assert_eq!(world.get(a).unwrap().parent(), None);
    assert!(!reparent(&mut world, child, Some(a)), "already its parent");
}

proptest! {
    #[test]
    fn any_reparenting_keeps_the_world_place(
        px in -5.0f32..5.0, py in -5.0f32..5.0, pturn in -3.2f32..3.2, pscale in 0.2f32..4.0, pflip: bool,
        cx in -5.0f32..5.0, cy in -5.0f32..5.0, cturn in -3.2f32..3.2, cscale in 0.2f32..4.0, cflip: bool,
    ) {
        let mut world = World::default();
        let parent = world.spawn("P", Transform { rotation: pturn, scale: pscale, flip_x: pflip, ..Transform::at([px, py]) });
        let moved = world.spawn("C", Transform { rotation: cturn, scale: cscale, flip_x: cflip, ..Transform::at([cx, cy]) });
        let before = world.world_transform(moved).unwrap();
        prop_assert!(reparent(&mut world, moved, Some(parent)));
        let after = world.world_transform(moved).unwrap();
        prop_assert!((before.position[0] - after.position[0]).abs() < 1e-3);
        prop_assert!((before.position[1] - after.position[1]).abs() < 1e-3);
        prop_assert!((before.scale - after.scale).abs() < 1e-3);
        let turn = (before.rotation - after.rotation).rem_euclid(std::f32::consts::TAU);
        prop_assert!(!(1e-3..=std::f32::consts::TAU - 1e-3).contains(&turn));
        prop_assert_eq!(before.flip_x, after.flip_x);
    }
}
