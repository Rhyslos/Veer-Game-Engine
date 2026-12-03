use super::*;

#[test]
fn moves_land_on_whole_pixels_the_grid_or_anywhere() {
    let mut snapping = Snapping::default();
    assert_eq!(
        snapping.step(16.0),
        Some(1.0 / 16.0),
        "whole pixels at first"
    );
    snapping.snap = Snap::Grid;
    snapping.grid = 32;
    assert_eq!(snapping.step(16.0), Some(2.0), "a 32 px cell is two units");
    snapping.snap = Snap::Off;
    assert_eq!(snapping.step(16.0), None);
    snapping.snap = Snap::Grid;
    snapping.grid = 0;
    assert_eq!(
        snapping.step(16.0),
        Some(1.0 / 16.0),
        "never a cell of nothing"
    );
    assert!(snapping.step(0.0).is_some_and(f32::is_finite));
}

#[test]
fn a_locked_axis_keeps_its_place() {
    let mut snapping = Snapping::default();
    assert_eq!(snapping.locked([3.0, 4.0]), [3.0, 4.0]);
    snapping.lock = [true, false];
    assert_eq!(snapping.locked([3.0, 4.0]), [0.0, 4.0]);
    snapping.lock = [true, true];
    assert_eq!(snapping.locked([3.0, 4.0]), [0.0, 0.0]);
}

#[test]
fn every_snap_has_its_own_name() {
    let names: Vec<_> = Snap::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names, ["Off", "Whole pixels", "Grid"]);
}
