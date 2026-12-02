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
