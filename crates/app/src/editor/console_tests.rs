use super::*;

#[test]
fn lines_are_kept_counted_and_shown_by_level_and_words() {
    let mut console = Console::default();
    console.add_at("03:24:29", Level::Info, "Opened arena.");
    console.add_at("03:24:30", Level::Warning, "A picture is missing");
    console.add_at("03:24:31", Level::Error, "Game code stopped: line 3");
    assert_eq!(
        [Level::Info, Level::Warning, Level::Error].map(|l| console.count(l)),
        [1, 1, 1]
    );
    assert_eq!(console.shown_lines().len(), 3);
    console.shown = [true, false, true];
    assert_eq!(console.shown_lines().len(), 2);
    console.search = "ARENA".to_string();
    let shown = console.shown_lines();
    assert_eq!(shown.len(), 1, "any case");
    assert_eq!(shown[0].words, "Opened arena.");
    assert_eq!(console.copied(), "03:24:29 INFO Opened arena.\n");
}

#[test]
fn each_line_of_words_is_its_own_and_blank_ones_are_left_out() {
    let mut console = Console::default();
    console.add_at("00:00:00", Level::Info, "one\n\ntwo\n");
    let words: Vec<_> = console
        .shown_lines()
        .iter()
        .map(|l| l.words.clone())
        .collect();
    assert_eq!(words, ["one", "two"]);
}

#[test]
fn only_the_newest_lines_are_kept_and_the_counts_follow() {
    let mut console = Console::default();
    console.add_at("00:00:00", Level::Error, "the oldest");
    for n in 0..KEEP {
        console.add_at("00:00:01", Level::Info, &format!("line {n}"));
    }
    assert_eq!(console.shown_lines().len(), KEEP);
    assert_eq!(console.count(Level::Error), 0, "the oldest went first");
    assert_eq!(console.count(Level::Info), KEEP);
    console.clear();
    assert!(console.shown_lines().is_empty());
    assert_eq!(console.count(Level::Info), 0);
}

#[test]
fn the_clock_reads_hours_minutes_and_seconds() {
    let when = now();
    assert_eq!(when.len(), 8, "{when}");
    assert_eq!(when.as_bytes()[2], b':');
}
