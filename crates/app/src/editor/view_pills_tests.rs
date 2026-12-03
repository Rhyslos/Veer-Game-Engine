use super::*;

#[test]
fn the_zoom_reads_as_a_whole_percent() {
    assert_eq!(zoom_words(1.0), "100%");
    assert_eq!(zoom_words(0.25), "25%");
    assert_eq!(zoom_words(8.0), "800%");
}
