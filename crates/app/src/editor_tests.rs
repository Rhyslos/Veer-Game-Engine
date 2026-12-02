use super::*;

#[test]
fn game_time_reads_as_minutes_seconds_and_tenths() {
    assert_eq!(game_time(0.0), "0:00.0");
    assert_eq!(game_time(65.34), "1:05.3");
    assert_eq!(game_time(-3.0), "0:00.0");
}
