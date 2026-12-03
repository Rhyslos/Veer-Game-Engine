use super::*;
use crate::tiles::TileMap;
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;
const VIEW: [f32; 2] = [20.0, 11.25];
const TICK: f32 = 1.0 / 60.0;

/// A world with a hero at `hero` and a camera at the start, following it
/// with `camera`'s settings.
fn world(hero: [f32; 2], camera: Camera) -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::at(hero));
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Camera {
        follows: Some(hero),
        ..camera
    });
    (world, hero, cam)
}

fn at(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

#[test]
fn it_stays_put_while_what_it_follows_is_in_its_dead_zone() {
    let (mut world, _, cam) = world([0.9, -0.7], Camera::default());
    assert!(world.follow_cameras(TICK, VIEW, PER_UNIT).is_empty());
    assert_eq!(at(&world, cam), [0.0, 0.0]);
}

#[test]
fn with_no_smoothing_it_keeps_its_target_at_the_dead_zone_s_edge() {
    let camera = Camera {
        smoothing: 0.0,
        ..Camera::default()
    };
    let (mut world, _, cam) = world([5.0, -3.0], camera);
    assert_eq!(world.follow_cameras(TICK, VIEW, PER_UNIT), vec![cam]);
    let [x, y] = at(&world, cam);
    assert!((x - 4.0).abs() < 1e-5 && (y + 2.25).abs() < 1e-5, "{x} {y}");
}

#[test]
fn with_smoothing_it_eases_in_and_catches_up_in_about_that_long_never_going_past() {
    let camera = Camera {
        dead_zone: [0.0, 0.0],
        smoothing: 0.5,
        ..Camera::default()
    };
    let (mut world, _, cam) = world([10.0, 0.0], camera);
    let mut last = 0.0;
    for tick in 1..=60 {
        world.follow_cameras(TICK, VIEW, PER_UNIT);
        let x = at(&world, cam)[0];
        assert!(x > last && x <= 10.0, "tick {tick}: {x}");
        last = x;
        if tick == 30 {
            // Half a second: about 95% of the way.
            assert!((9.3..9.8).contains(&x), "{x}");
        }
    }
}

#[test]
fn staying_inside_a_map_it_never_shows_past_its_edges() {
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in 0..40 {
        map.set((x, 0), Some("Grass"));
    }
    map.set((0, 29), Some("Grass"));
    let camera = Camera {
        smoothing: 0.0,
        dead_zone: [0.0, 0.0],
        ..Camera::default()
    };
    let (mut world, hero, cam) = world([-5.0, 3.0], camera);
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().tiles = Some(map);
    world
        .get_mut(cam)
        .unwrap()
        .camera
        .as_mut()
        .unwrap()
        .stay_inside = Some(ground);
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    // The map runs from 0 to 40 across and 0 to 30 up: half the view in
    // from its left and bottom edges.
    assert_eq!(at(&world, cam), [10.0, 5.625]);
    world.get_mut(hero).unwrap().local.position = [100.0, 100.0];
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    assert_eq!(at(&world, cam), [30.0, 24.375]);
    // A map narrower than the view: its middle, across.
    let narrow = world.get_mut(ground).unwrap().tiles.as_mut().unwrap();
    for x in 10..40 {
        narrow.set((x, 0), None);
    }
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    assert_eq!(at(&world, cam)[0], 5.0);
}

#[test]
fn the_game_looks_through_the_first_active_camera() {
    let mut world = World::default();
    assert_eq!(world.active_camera(), None);
    let off = world.spawn("Off", Transform::at([1.0, 0.0]));
    world.get_mut(off).unwrap().camera = Some(Camera {
        active: false,
        ..Camera::default()
    });
    assert_eq!(world.looking_at(0), None);
    let first = world.spawn("First", Transform::at([2.0, 0.0]));
    world.get_mut(first).unwrap().camera = Some(Camera::default());
    let second = world.spawn("Second", Transform::at([3.0, 0.0]));
    world.get_mut(second).unwrap().camera = Some(Camera::default());
    assert_eq!(world.active_camera(), Some(first));
    assert_eq!(world.looking_at(0), Some([2.0, 0.0]));
}

#[test]
fn a_shake_moves_only_what_s_seen_dies_away_and_is_the_same_every_time() {
    let mut world = World::default();
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Camera::default());
    assert!(world.shake(None, 0.5, 30, 10));
    let mut seen = Vec::new();
    for tick in 10..40 {
        let [x, y] = world.looking_at(tick).unwrap();
        assert!(x.abs() <= 0.5 && y.abs() <= 0.5);
        seen.push([x, y]);
    }
    assert!(seen.iter().any(|p| p[0].abs() > 0.05));
    // Dying away: the last ticks move far less than the first.
    let early: f32 = seen[..5].iter().map(|p| p[0].abs() + p[1].abs()).sum();
    let late: f32 = seen[25..].iter().map(|p| p[0].abs() + p[1].abs()).sum();
    assert!(late < early / 4.0, "{early} {late}");
    // Over, and the camera's own place never moved.
    assert_eq!(world.looking_at(40), Some([0.0, 0.0]));
    assert_eq!(at(&world, cam), [0.0, 0.0]);
    // The same again on another world.
    let mut again = World::default();
    let other = again.spawn("Camera", Transform::default());
    again.get_mut(other).unwrap().camera = Some(Camera::default());
    again.shake(Some(other), 0.5, 30, 10);
    assert_eq!(again.looking_at(12), world.looking_at(12));
    // Nothing to shake: no camera.
    assert!(!World::default().shake(None, 0.5, 30, 0));
}
