use super::*;
use crate::scene;
use game::world::Transform;

#[test]
fn stopping_gives_back_the_level_exactly_as_it_was_when_play_was_pressed() {
    let mut world = scene::test_level();
    let before = game::level::write(&world);
    let mut play = PlayState::default();
    assert!(!play.running());
    assert!(play.stop().is_none(), "nothing to stop");
    play.start(&world);
    assert!(play.running());
    // The game moves things, adds and removes them.
    let player = world
        .iter()
        .find(|(_, e)| e.name == scene::PLAYER)
        .unwrap()
        .0;
    world.get_mut(player).unwrap().local = Transform::at([9.0, 9.0]);
    world.spawn("Made by the game", Transform::default());
    let first = world.iter().next().unwrap().0;
    world.despawn(first);
    let back = play.stop().unwrap();
    assert!(!play.running());
    assert_eq!(game::level::write(&back), before);
}

#[test]
fn a_stopped_clock_is_held_at_its_start() {
    let mut clock = stopped_clock();
    assert!(clock.paused);
    assert_eq!(clock.ticks(), 0);
    assert_eq!(clock.advance(1.0), 0, "nothing runs while stopped");
}
