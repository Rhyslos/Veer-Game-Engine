use super::*;
use game::bridge::Bridge;
use game::input::{Actions, Devices};

/// The test level after `ticks` ticks of its game code, with `keys` held
/// for the first `held` of them.
fn played(ticks: u64, keys: &[&str], held: u64) -> World {
    let mut world = test_level();
    let mut bridge = Bridge::new(GAME_CODE, "test scene", SEED).unwrap();
    let mut devices = Devices::default();
    for tick in 1..=ticks {
        for key in keys {
            devices.set(key, tick <= held);
        }
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    world
}

fn player(world: &World) -> &game::world::Entity {
    world.iter().find(|(_, e)| e.name == PLAYER).unwrap().1
}

#[test]
fn the_player_walks_a_unit_a_quarter_second() {
    let world = played(15, &["D"], 15);
    let [x, y] = player(&world).local.position;
    assert!((x - 1.0).abs() < 1e-4, "{x}");
    assert!((y + 0.5).abs() < 1e-5);
    assert!(!player(&world).local.flip_x);
    let world = played(15, &["A"], 15);
    assert!(player(&world).local.flip_x, "faces the way it walks");
}

#[test]
fn the_player_jumps_and_lands_and_cant_jump_in_the_air() {
    let up = played(10, &["Space"], 10);
    assert!(player(&up).local.position[1] > 0.0, "in the air");
    let down = played(120, &["Space"], 1);
    assert!(
        (player(&down).local.position[1] + 0.5).abs() < 1e-5,
        "landed"
    );
    // Held all along: one jump, landing, then (pressed only once) no more.
    let held = played(120, &["Space"], 120);
    assert!((player(&held).local.position[1] + 0.5).abs() < 1e-5);
}

#[test]
fn the_player_leans_into_its_walk_and_straightens_up() {
    let leaning = played(30, &["D"], 30);
    assert!((player(&leaning).local.rotation + 0.2).abs() < 0.01);
    let straight = played(90, &["D"], 30);
    assert!(player(&straight).local.rotation.abs() < 0.001);
}

#[test]
fn slimes_hop_off_the_ground_and_land() {
    let level = test_level();
    let mut world = test_level();
    let mut bridge = Bridge::new(GAME_CODE, "test scene", SEED).unwrap();
    let mut highest = vec![0.0f32; world.len()];
    let mut landed = vec![false; world.len()];
    for tick in 1..=180 {
        bridge.tick(&mut world, &Default::default(), tick).unwrap();
        for (n, ((_, now), (_, was))) in world.iter().zip(level.iter()).enumerate() {
            if was.name.starts_with("Slime") {
                let up = now.local.position[1] - was.local.position[1];
                assert!((-1e-5..=0.40001).contains(&up), "{} at {up}", was.name);
                assert_eq!(now.local.position[0], was.local.position[0]);
                highest[n] = highest[n].max(up);
                landed[n] |= up.abs() < 1e-5;
            }
        }
    }
    for (n, (_, e)) in level.iter().enumerate() {
        if e.name.starts_with("Slime") {
            assert!(highest[n] > 0.3, "{} never leaves the ground", e.name);
            assert!(landed[n], "{} never lands", e.name);
        }
    }
}

#[test]
fn every_play_runs_the_same() {
    let once = || game::level::write(&played(200, &["D", "Space"], 90));
    assert_eq!(once(), once());
}

#[test]
fn the_test_level_has_a_crowd_a_player_and_its_rider() {
    let world = test_level();
    assert_eq!(world.len(), CROWD as usize + 2);
    let rider = player(&world).children()[0];
    assert_eq!(world.get(rider).unwrap().name, "Rider");
}

#[test]
fn every_entity_with_a_known_picture_gets_a_sprite_children_in_front() {
    let world = test_level();
    let picture = |name: &str, _: Option<&str>| (name == SLIME).then(|| (render_picture(), None));
    let shown = sprites(&world, 16.0, picture);
    assert_eq!(shown.len(), world.len());
    let player_id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    assert!(shown.iter().any(|(id, _)| *id == player_id));
    let sprites: Vec<Sprite> = shown.into_iter().map(|(_, s)| s).collect();
    let rider = sprites.last().unwrap();
    let player = &sprites[sprites.len() - 2];
    assert!(rider.depth > player.depth);
    assert_eq!(rider.scale, 0.5);
    let unknown = sprites_of_unknown(&world);
    assert!(unknown.is_empty());
}

#[test]
fn a_child_is_drawn_with_its_parent() {
    let mut world = test_level();
    let id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    world.get_mut(id).unwrap().local.position = [0.0, 0.5];
    let sprites: Vec<Sprite> = sprites(&world, 16.0, |_, _| Some((render_picture(), None)))
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    assert_eq!(sprites[sprites.len() - 2].position, [0.0, 0.5]);
    assert!((sprites.last().unwrap().position[1] - 1.25).abs() < 1e-5);
}

fn render_picture() -> PictureId {
    PictureId::nth(0)
}

fn sprites_of_unknown(world: &World) -> Vec<(EntityId, Sprite)> {
    sprites(world, 16.0, |_, _| None)
}

#[test]
fn a_tile_map_s_cells_are_sprites_on_the_ground_layer_where_their_cells_are() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::at([10.0, 5.0]));
    let mut map = game::tiles::TileMap::new("tiles", [16, 16]);
    map.set((0, 0), Some("grass"));
    map.set((-2, 1), Some("stone"));
    map.set((3, 3), Some("lost"));
    world.get_mut(id).unwrap().tiles = Some(map);
    let shown = sprites(&world, 16.0, |name, piece| {
        (name == "tiles" && piece != Some("lost")).then(|| (render_picture(), Some([0, 0, 16, 16])))
    });
    assert_eq!(shown.len(), 2, "a tile whose piece isn't known isn't drawn");
    assert!(
        shown
            .iter()
            .all(|(owner, s)| *owner == id && s.layer == TILE_LAYER)
    );
    let places: Vec<[f32; 2]> = shown.iter().map(|(_, s)| s.position).collect();
    assert!(places.contains(&[10.5, 5.0]));
    assert!(places.contains(&[8.5, 6.0]));
}
