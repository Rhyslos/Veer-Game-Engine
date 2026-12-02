use super::*;
use proptest::prelude::*;

fn grid(cell: [u32; 2], offset: [u32; 2], gap: [u32; 2]) -> Grid {
    Grid { cell, offset, gap }
}

fn rects(pieces: &[Piece]) -> Vec<[u32; 4]> {
    pieces.iter().map(Piece::rect).collect()
}

#[test]
fn a_grid_cuts_whole_cells_row_by_row_named_in_reading_order() {
    let pieces = grid_pieces([48, 32], &grid([16, 16], [0, 0], [0, 0]), "knight", |_| {
        false
    });
    assert_eq!(pieces.len(), 6);
    assert_eq!(pieces[0].name, "knight 1");
    assert_eq!(pieces[5].name, "knight 6");
    assert_eq!(
        rects(&pieces)[..4],
        [
            [0, 0, 16, 16],
            [16, 0, 16, 16],
            [32, 0, 16, 16],
            [0, 16, 16, 16]
        ]
    );
}

#[test]
fn a_start_and_a_gap_move_the_cells_and_part_cells_are_left_out() {
    let pieces = grid_pieces([40, 20], &grid([16, 16], [2, 2], [4, 0]), "tree", |_| false);
    assert_eq!(rects(&pieces), vec![[2, 2, 16, 16], [22, 2, 16, 16]]);
    assert!(grid_pieces([10, 10], &grid([16, 16], [0, 0], [0, 0]), "x", |_| false).is_empty());
}

#[test]
fn skipped_cells_don_t_take_a_number() {
    let pieces = grid_pieces([48, 16], &grid([16, 16], [0, 0], [0, 0]), "k", |r| {
        r[0] == 16
    });
    assert_eq!(rects(&pieces), vec![[0, 0, 16, 16], [32, 0, 16, 16]]);
    assert_eq!(pieces[1].name, "k 2");
}

#[test]
fn a_cell_of_no_size_cuts_nothing_and_too_many_stop_just_past_the_most() {
    assert!(grid_pieces([64, 64], &grid([0, 16], [0, 0], [0, 0]), "x", |_| false).is_empty());
    let many = grid_pieces([8192, 8192], &grid([1, 1], [0, 0], [0, 0]), "x", |_| false);
    assert_eq!(many.len(), MOST_PIECES + 1);
}

#[test]
fn the_first_grid_is_sixteen_pixels_where_it_fits_and_whole_otherwise() {
    assert_eq!(first_grid([64, 32]).cell, [16, 16]);
    assert_eq!(first_grid([20, 30]).cell, [20, 30]);
    assert_eq!(first_grid([0, 0]).cell, [1, 1]);
}

#[test]
fn a_cell_is_empty_only_when_every_pixel_is_see_through() {
    let mut picture = image::RgbaImage::new(4, 2);
    assert!(is_empty(&picture, [0, 0, 4, 2]));
    picture.put_pixel(3, 1, image::Rgba([0, 0, 0, 1]));
    assert!(is_empty(&picture, [0, 0, 2, 2]));
    assert!(!is_empty(&picture, [2, 0, 2, 2]));
    assert!(
        is_empty(&picture, [10, 10, 5, 5]),
        "outside the picture is empty"
    );
    assert!(!is_empty(&picture, [2, 0, u32::MAX, u32::MAX]));
}

proptest! {
    #[test]
    fn every_piece_lies_inside_the_picture_and_names_are_all_different(
        w in 0u32..300, h in 0u32..300,
        cw in 0u32..40, ch in 0u32..40,
        ox in 0u32..50, oy in 0u32..50,
        gx in 0u32..10, gy in 0u32..10,
    ) {
        let pieces = grid_pieces([w, h], &grid([cw, ch], [ox, oy], [gx, gy]), "p", |_| false);
        let mut names = std::collections::HashSet::new();
        for piece in &pieces {
            prop_assert!(piece.x + piece.w <= w && piece.y + piece.h <= h);
            prop_assert!(names.insert(piece.name.clone()));
        }
    }
}

#[test]
fn a_box_drawn_either_way_covers_both_corner_pixels() {
    assert_eq!(box_between([2, 3], [5, 7]), [2, 3, 4, 5]);
    assert_eq!(box_between([5, 7], [2, 3]), [2, 3, 4, 5]);
    assert_eq!(
        box_between([4, 4], [4, 4]),
        [4, 4, 1, 1],
        "a click is one pixel"
    );
}

#[test]
fn a_new_box_takes_the_next_name_not_taken() {
    let piece = |name: &str| Piece {
        name: name.to_string(),
        x: 0,
        y: 0,
        w: 1,
        h: 1,
    };
    assert_eq!(next_name(&[], "hero"), "hero 1");
    assert_eq!(
        next_name(&[piece("hero 1"), piece("hero 2")], "hero"),
        "hero 3"
    );
    // After one was removed, the names left stay theirs.
    assert_eq!(next_name(&[piece("hero 2")], "hero"), "hero 3");
    assert_eq!(next_name(&[piece("hero 3")], "hero"), "hero 2");
}

#[test]
fn the_board_s_points_become_the_picture_s_pixels_kept_inside_it() {
    let shown = Rect::from_min_size(egui::pos2(100.0, 50.0), vec2(64.0, 32.0));
    let last = [15, 7];
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(100.0, 50.0), false),
        [0, 0]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(111.0, 57.0), false),
        [2, 1]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(0.0, 0.0), false),
        [0, 0]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(900.0, 900.0), false),
        [15, 7]
    );
}
