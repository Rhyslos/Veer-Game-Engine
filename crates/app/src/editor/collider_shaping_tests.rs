use super::*;

#[test]
fn a_box_edge_moves_with_its_opposite_edge_staying() {
    let placed = Transform::at([10.0, 0.0]);
    // A box 2 across and 2 up, its middle 1 up: 9 to 11 across, 0 to 2 up.
    let before = ([2.0, 2.0], [0.0, 1.0]);
    let (size, offset) = edge_moved(&placed, before, Edge::Right, [14.0, 0.5]);
    assert_eq!(size, [5.0, 2.0]);
    assert_eq!(offset, [1.5, 1.0]);
    let (size, offset) = edge_moved(&placed, before, Edge::Top, [0.0, 3.0]);
    assert_eq!(size, [2.0, 3.0]);
    assert_eq!(offset, [0.0, 1.5]);
    // An edge pulled past its opposite one leaves no height, never less.
    let (size, _) = edge_moved(&placed, before, Edge::Bottom, [0.0, 9.0]);
    assert_eq!(size[1], 0.0);
}

#[test]
fn a_box_edge_on_a_bigger_entity_keeps_its_size_at_size_one() {
    let mut placed = Transform::at([0.0, 0.0]);
    placed.scale = 2.0;
    // Drawn 4 across at size 2: -2 to 2.
    let (size, offset) = edge_moved(&placed, ([2.0, 1.0], [0.0, 0.0]), Edge::Left, [-4.0, 0.0]);
    assert_eq!(size, [3.0, 1.0]);
    assert_eq!(offset, [-0.5, 0.0]);
}

#[test]
fn a_line_has_a_plus_between_each_two_points() {
    let screen = [
        egui::pos2(0.0, 0.0),
        egui::pos2(10.0, 0.0),
        egui::pos2(10.0, 20.0),
    ];
    assert_eq!(
        middles(&screen),
        [egui::pos2(5.0, 0.0), egui::pos2(10.0, 10.0)]
    );
    assert!(middles(&screen[..1]).is_empty());
}
