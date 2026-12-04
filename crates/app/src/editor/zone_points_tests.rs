use super::*;
use game::world::Transform;

#[test]
fn clicks_place_points_and_the_first_closes_once_there_are_three() {
    let mut points = Vec::new();
    for at in [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]] {
        // The first point can't close a shape of fewer than three.
        match clicked(&points, at, !points.is_empty(), None) {
            Click::Place(p) => points.push(p),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(clicked(&points, [0.1, 0.1], true, None), Click::Close);
}

#[test]
fn a_point_lands_on_the_snapping_step_and_one_that_would_cross_is_refused() {
    let points = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]];
    assert_eq!(
        clicked(&points, [0.94, 2.6], false, Some(0.5)),
        Click::Place([1.0, 2.5])
    );
    let Click::Refused(why) = clicked(&points, [1.0, -1.0], false, None) else {
        panic!("crossing is refused");
    };
    assert!(why.starts_with("Can't place a point there"), "{why}");
}

#[test]
fn a_closed_shape_is_kept_from_its_entity_however_it_stands() {
    let points = [[11.0, 5.0], [13.0, 5.0], [13.0, 9.0]];
    let placed = Transform {
        scale: 2.0,
        ..Transform::at([11.0, 5.0])
    };
    assert_eq!(
        closed(&points, &placed),
        Ok(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 2.0]])
    );
    // Closing back to the first would cross: refused, saying why.
    let crossing = [[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]];
    let why = closed(&crossing, &Transform::default()).unwrap_err();
    assert!(why.contains("crosses"), "{why}");
}
