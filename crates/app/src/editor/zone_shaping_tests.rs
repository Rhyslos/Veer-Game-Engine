use super::*;
use eframe::egui::pos2;

/// A square's points on the screen, 10 points a side.
fn square() -> Vec<egui::Pos2> {
    vec![
        pos2(0.0, 0.0),
        pos2(10.0, 0.0),
        pos2(10.0, 10.0),
        pos2(0.0, 10.0),
    ]
}

#[test]
fn the_nearest_point_or_edge_within_reach_is_found() {
    let screen = square();
    assert_eq!(nearest_point(&screen, pos2(9.0, 1.0), POINT_REACH), Some(1));
    assert_eq!(nearest_point(&screen, pos2(5.0, 5.0), POINT_REACH), None);
    // The edge from the third point to the fourth, and the closing one
    // from the last back to the first.
    assert_eq!(nearest_edge(&screen, pos2(5.0, 12.0), EDGE_REACH), Some(2));
    assert_eq!(nearest_edge(&screen, pos2(-2.0, 5.0), EDGE_REACH), Some(3));
    assert_eq!(nearest_edge(&screen, pos2(5.0, 5.0), 3.0), None);
}

#[test]
fn a_shape_scales_from_the_corner_opposite_the_one_dragged() {
    let points = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]];
    let (corner, opposite) = corners(&points)[2];
    assert_eq!((corner, opposite), ([2.0, 1.0], [0.0, 0.0]));
    assert_eq!(
        scaled(&points, corner, opposite, [4.0, 3.0]),
        vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
    );
    // Dragged past the opposite corner, it doesn't turn inside out.
    let flat = scaled(&points, corner, opposite, [-1.0, -1.0]);
    assert!(flat.iter().all(|p| p[0] >= 0.0 && p[1] >= 0.0), "{flat:?}");
    assert_eq!(game::zones::outline_problem(&flat), None);
}

#[test]
fn a_point_is_deleted_but_never_below_three_nor_into_a_crossing() {
    let four = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
    assert_eq!(
        without_point(&four, 1),
        Ok(vec![[0.0, 0.0], [2.0, 2.0], [0.0, 2.0]])
    );
    let three = [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0]];
    assert!(without_point(&three, 0).unwrap_err().contains("at least 3"));
    // A C: without its corner, the edge closing it runs into the C's inner
    // corner.
    let c = [
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [1.0, 1.0],
        [1.0, 2.0],
        [3.0, 2.0],
        [3.0, 3.0],
        [0.0, 3.0],
    ];
    assert!(without_point(&c, 0).unwrap_err().contains("crosses"));
}
