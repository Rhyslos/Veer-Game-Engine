use super::*;

#[test]
fn at_one_times_and_closer_the_view_is_the_game_s_own_pixels() {
    for zoom in [1.0, 2.0, 8.0] {
        assert_eq!(detail(zoom, 3.0), 1);
    }
}

#[test]
fn zoomed_out_the_view_is_drawn_as_fine_as_the_screen_shows_it() {
    assert_eq!(detail(0.5, 3.0), 3);
    assert_eq!(detail(0.25, 2.4), 2);
    // A window showing the game smaller than its pixels has nothing finer.
    assert_eq!(detail(0.5, 0.7), 1);
    // Never more than 8 times, however big the screen.
    assert_eq!(detail(0.25, 40.0), 8);
    assert_eq!(detail(f32::NAN, 3.0), 1);
    assert_eq!(detail(0.5, f32::INFINITY), 1);
}
