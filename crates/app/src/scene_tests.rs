use super::*;
use game::input::{Actions, Devices};

fn frame_with(keys: &[&str], devices: &mut Devices) -> Frame {
    for key in keys {
        devices.set(key, true);
    }
    let frame = devices.sample(&Actions::default());
    for key in keys {
        devices.set(key, false);
    }
    frame
}

#[test]
fn slimes_hop_off_the_ground_and_land() {
    for n in 0..CROWD {
        let heights: Vec<f32> = (0..120).map(|t| hop(f64::from(t) / 60.0, n)).collect();
        assert!(heights.iter().all(|h| (0.0..=0.4).contains(h)), "{n}");
        assert!(
            heights.iter().any(|h| *h > 0.3),
            "slime {n} never leaves the ground"
        );
        assert!(heights.contains(&0.0), "slime {n} never lands");
    }
}

#[test]
fn the_player_walks_a_unit_a_quarter_second() {
    let mut devices = Devices::default();
    let mut player = Player::default();
    let start = player.ground;
    for _ in 0..15 {
        devices.set("D", true);
        let frame = devices.sample(&Actions::default());
        player.tick(&frame, 1.0 / 60.0);
    }
    assert!((player.ground[0] - start[0] - 1.0).abs() < 1e-4);
    assert_eq!(player.facing, Some(1.0));
}

#[test]
fn the_player_jumps_and_lands_and_cant_jump_in_the_air() {
    let mut devices = Devices::default();
    let mut player = Player::default();
    player.tick(&frame_with(&["Space"], &mut devices), 1.0 / 60.0);
    assert!(player.height > 0.0);
    let rising = player.rising;
    player.tick(&frame_with(&["Space"], &mut devices), 1.0 / 60.0);
    assert!(player.rising < rising, "no second jump in the air");
    for _ in 0..120 {
        player.tick(&frame_with(&[], &mut devices), 1.0 / 60.0);
    }
    assert_eq!(player.height, 0.0);
    assert_eq!(player.feet(), player.ground);
}

#[test]
fn the_player_leans_into_its_walk_and_straightens_up() {
    let mut devices = Devices::default();
    let mut player = Player::default();
    for _ in 0..30 {
        player.tick(&frame_with(&["D"], &mut devices), 1.0 / 60.0);
    }
    assert!(
        (player.lean + LEAN).abs() < 0.01,
        "leaning right: {}",
        player.lean
    );
    for _ in 0..60 {
        player.tick(&frame_with(&[], &mut devices), 1.0 / 60.0);
    }
    assert!(player.lean.abs() < 0.001);
}

#[test]
fn the_test_level_has_a_crowd_a_player_and_its_rider() {
    let world = test_level();
    assert_eq!(world.len(), CROWD as usize + 2);
    let player = find_player(&world).unwrap();
    let rider = world.get(player).unwrap().children()[0];
    assert_eq!(world.get(rider).unwrap().name, "Rider");
}

#[test]
fn the_player_stands_where_its_level_put_it_and_saves_where_it_went() {
    let mut local = Transform {
        flip_x: true,
        ..Transform::at([3.0, 1.0])
    };
    let mut player = Player::standing(&local);
    assert_eq!(player.ground, [3.0, 1.0]);
    assert_eq!(player.facing, Some(-1.0));
    player.ground = [4.0, 1.0];
    player.facing = Some(1.0);
    player.height = 2.0;
    player.write_into(&mut local);
    assert_eq!(local.position, [4.0, 1.0], "where it stands, not how high");
    assert!(!local.flip_x);
}

#[test]
fn every_entity_with_a_known_picture_gets_a_sprite_children_in_front() {
    let world = test_level();
    let picture = |name: &str, _: Option<&str>| (name == SLIME).then(|| (render_picture(), None));
    let shown = sprites(&world, None, 0.0, 16.0, picture);
    assert_eq!(shown.len(), world.len());
    let player_id = find_player(&world).unwrap();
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
fn the_player_is_drawn_as_high_as_it_jumped_with_its_rider() {
    let world = test_level();
    let id = find_player(&world).unwrap();
    let player = Player {
        ground: [0.0, -0.5],
        height: 1.0,
        ..Player::default()
    };
    let sprites: Vec<Sprite> = sprites(&world, Some((id, &player)), 0.0, 16.0, |_, _| {
        Some((render_picture(), None))
    })
    .into_iter()
    .map(|(_, s)| s)
    .collect();
    let drawn = &sprites[sprites.len() - 2];
    assert_eq!(drawn.position, [0.0, 0.5]);
    assert!((sprites.last().unwrap().position[1] - 1.25).abs() < 1e-5);
}

fn render_picture() -> PictureId {
    PictureId::nth(0)
}

fn sprites_of_unknown(world: &World) -> Vec<(EntityId, Sprite)> {
    sprites(world, None, 0.0, 16.0, |_, _| None)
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
    let shown = sprites(&world, None, 0.0, 16.0, |name, piece| {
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
