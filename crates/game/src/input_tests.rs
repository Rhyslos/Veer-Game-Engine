use crate::input::*;

fn tick(devices: &mut Devices) -> Frame {
    devices.sample(&Actions::default())
}

#[test]
fn a_held_key_is_pressed_once_then_held_then_released() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    let first = tick(&mut devices).get("Jump");
    assert!(first.held && first.pressed && !first.released);
    let second = tick(&mut devices).get("Jump");
    assert!(second.held && !second.pressed);
    devices.set("Space", false);
    let third = tick(&mut devices).get("Jump");
    assert!(!third.held && third.released);
    assert_eq!(tick(&mut devices).get("Jump"), ActionState::default());
}

#[test]
fn a_tap_between_ticks_is_still_a_press() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    devices.set("Space", false);
    let jump = tick(&mut devices).get("Jump");
    assert!(jump.pressed && jump.released && !jump.held);
}

#[test]
fn keys_and_the_gamepad_set_off_the_same_action() {
    let mut devices = Devices::default();
    devices.set("Pad A", true);
    assert!(tick(&mut devices).get("Jump").pressed);
    devices.set("Pad A", false);
    devices.set("D", true);
    assert_eq!(tick(&mut devices).get("Move").axis, [1.0, 0.0]);
}

#[test]
fn diagonals_are_no_faster() {
    let mut devices = Devices::default();
    devices.set("W", true);
    devices.set("D", true);
    let [x, y] = tick(&mut devices).get("Move").axis;
    assert!((x.hypot(y) - 1.0).abs() < 1e-6);
    assert!(x > 0.0 && y > 0.0);
}

#[test]
fn opposite_keys_cancel() {
    let mut devices = Devices::default();
    devices.set("A", true);
    devices.set("Right", true);
    let moving = tick(&mut devices).get("Move");
    assert_eq!(moving.axis, [0.0, 0.0]);
    assert!(!moving.held);
}

#[test]
fn a_stick_resting_near_the_middle_counts_as_still() {
    let mut devices = Devices::default();
    devices.set_sticks(Sticks {
        left: [0.1, -0.05],
        ..Sticks::default()
    });
    assert!(!tick(&mut devices).get("Move").held);
    devices.set_sticks(Sticks {
        left: [1.0, 0.0],
        ..Sticks::default()
    });
    assert_eq!(tick(&mut devices).get("Move").axis, [1.0, 0.0]);
    devices.set_sticks(Sticks {
        left: [f32::NAN, 0.5],
        ..Sticks::default()
    });
    assert!(!tick(&mut devices).get("Move").held);
}

#[test]
fn letting_everything_go_releases_held_actions() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    tick(&mut devices);
    devices.release_all();
    assert!(tick(&mut devices).get("Jump").released);
}

#[test]
fn an_unknown_action_is_at_rest() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    assert_eq!(tick(&mut devices).get("Fly"), ActionState::default());
}
