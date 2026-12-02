use super::*;

#[test]
fn game_time_reads_as_minutes_seconds_and_tenths() {
    assert_eq!(game_time(0.0), "0:00.0");
    assert_eq!(game_time(65.34), "1:05.3");
    assert_eq!(game_time(-3.0), "0:00.0");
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
fn the_golden_slime_walks_a_unit_a_quarter_second() {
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
fn the_golden_slime_jumps_and_lands_and_cant_jump_in_the_air() {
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
fn the_lime_slime_leans_into_its_walk_and_straightens_up() {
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
