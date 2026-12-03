use super::viewport::game_time;
use super::*;

#[test]
fn game_time_reads_as_minutes_seconds_and_tenths() {
    assert_eq!(game_time(0.0), "0:00.0");
    assert_eq!(game_time(65.34), "1:05.3");
    assert_eq!(game_time(-3.0), "0:00.0");
}

#[test]
fn a_ribbon_hint_names_the_step_and_its_key() {
    assert_eq!(
        hint("Undo", Some("Add a slime"), "Ctrl + Z"),
        "Undo: Add a slime (Ctrl + Z)"
    );
    assert_eq!(hint("Redo", None, "Ctrl + Y"), "Nothing to redo (Ctrl + Y)");
}

#[test]
fn framing_centres_on_what_s_picked_at_the_closest_step_that_shows_it_all() {
    // One slime, a unit square: 0.6 of 180 pixels is 108, so 6× (96
    // pixels) is the closest step that fits; 8× (128) is too close.
    let slime = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    assert_eq!(framing(&slime, 16.0, [320, 180]), Some(([0.5, 0.5], 6.0)));
    // A crowd 18 units across needs the view's 1× or less.
    let crowd = [[-9.0, -5.0], [9.0, 5.0]];
    assert_eq!(framing(&crowd, 16.0, [320, 180]), Some(([0.0, 0.0], 0.5)));
    // Farther than the farthest step still frames, at that step.
    let far = [[-500.0, 0.0], [500.0, 0.0]];
    assert_eq!(framing(&far, 16.0, [320, 180]).unwrap().1, render::ZOOMS[0]);
    // A single point (something without a look) is framed closest.
    assert_eq!(
        framing(&[[2.0, 3.0]], 16.0, [320, 180]),
        Some(([2.0, 3.0], 8.0))
    );
    assert_eq!(framing(&[], 16.0, [320, 180]), None);
}

#[test]
fn a_new_entity_takes_the_first_name_free() {
    let mut world = World::default();
    assert_eq!(free_name(&world, "Entity"), "Entity");
    world.spawn("Entity", Transform::default());
    world.spawn("Entity 2", Transform::default());
    assert_eq!(free_name(&world, "Entity"), "Entity 3");
    assert_eq!(free_name(&world, "Sprite"), "Sprite");
}
