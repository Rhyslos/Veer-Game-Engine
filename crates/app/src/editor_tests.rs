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
