use super::*;
use crate::editor::Editor;

#[test]
fn clicks_place_points_and_the_first_closes_once_there_are_three() {
    let mut points = Vec::new();
    assert_eq!(
        clicked(&points, [0.0, 0.0], false),
        Click::Place([0.0, 0.0])
    );
    points.push([0.0, 0.0]);
    points.push([2.0, 0.0]);
    // Two placed: the first point can't close it yet.
    let Click::Refused(why) = clicked(&points, [0.0, 0.0], true) else {
        panic!("two points can't go round");
    };
    assert!(why.contains("Enter"), "{why}");
    points.push([2.0, 2.0]);
    assert_eq!(clicked(&points, [0.0, 0.0], true), Click::Close);
}

#[test]
fn a_path_has_at_most_its_most_points() {
    let points = vec![[0.0, 0.0]; MOST_POINTS];
    assert!(matches!(
        clicked(&points, [1.0, 1.0], false),
        Click::Refused(_)
    ));
}

#[test]
fn a_click_near_a_stretch_is_on_it() {
    let (a, b) = (egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0));
    assert_eq!(near_segment(a, b, egui::pos2(5.0, 3.0)), 3.0);
    assert_eq!(near_segment(a, b, egui::pos2(-4.0, 0.0)), 4.0);
    // A stretch of no length is its point.
    assert_eq!(near_segment(a, a, egui::pos2(0.0, 2.0)), 2.0);
}

/// An editor with a new path picked, its points `placed` in the world.
fn drawing(placed: &[[f32; 2]]) -> (Editor, EntityId) {
    let mut editor = Editor::headless();
    editor.add_path([5.0, 5.0]);
    let id = editor.selection.ids()[0];
    let (drawn, _) = editor.path_drawn().unwrap();
    assert_eq!(drawn, id);
    editor.path_points.drawing.as_mut().unwrap().1 = placed.to_vec();
    (editor, id)
}

#[test]
fn a_drawn_path_ends_open_or_round_with_its_place_on_its_first_point() {
    let (mut editor, id) = drawing(&[[1.0, 1.0], [4.0, 1.0], [4.0, 3.0]]);
    editor.end_path(false);
    let entity = editor.world.get(id).unwrap();
    assert_eq!(editor.world.local(id).unwrap().position, [1.0, 1.0]);
    let path = entity.path.as_ref().unwrap();
    assert_eq!(path.points, vec![[0.0, 0.0], [3.0, 0.0], [3.0, 2.0]]);
    assert!(!path.closed);
    assert_eq!(editor.message.as_deref(), Some("Draw Path"));
    // Drawn going round.
    let (mut editor, id) = drawing(&[[1.0, 1.0], [4.0, 1.0], [4.0, 3.0]]);
    editor.end_path(true);
    assert!(editor.world.get(id).unwrap().path.as_ref().unwrap().closed);
}

#[test]
fn a_path_of_one_point_isnt_ended_and_undo_takes_a_drawn_one_back() {
    let (mut editor, id) = drawing(&[[1.0, 1.0]]);
    editor.end_path(false);
    assert!(
        editor
            .world
            .get(id)
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .points
            .is_empty()
    );
    assert!(editor.message.as_deref().unwrap().contains("at least 2"));
    editor
        .path_points
        .drawing
        .as_mut()
        .unwrap()
        .1
        .push([3.0, 1.0]);
    editor.end_path(false);
    assert_eq!(
        editor
            .world
            .get(id)
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .points
            .len(),
        2
    );
    editor.step(true);
    let path = editor.world.get(id).unwrap().path.as_ref().unwrap();
    assert!(path.points.is_empty(), "undone, it waits to be drawn again");
}

#[test]
fn a_path_inside_a_parent_keeps_its_points_where_they_were_drawn() {
    let mut editor = Editor::headless();
    let parent = editor
        .world
        .spawn("Lift", game::world::Transform::at([10.0, 0.0]));
    let (mut editor, id) = {
        editor.add_path([0.0, 0.0]);
        let id = editor.selection.ids()[0];
        editor.world.set_parent(id, Some(parent)).unwrap();
        editor.path_drawn();
        editor.path_points.drawing.as_mut().unwrap().1 = vec![[12.0, 1.0], [14.0, 1.0]];
        (editor, id)
    };
    editor.end_path(false);
    let placed = editor.world.world_transform(id).unwrap();
    assert_eq!(placed.position, [12.0, 1.0]);
    let path = editor.world.get(id).unwrap().path.clone().unwrap();
    assert_eq!(
        game::paths::world_points(&path, &placed, false),
        vec![[12.0, 1.0], [14.0, 1.0]]
    );
}

#[test]
fn only_a_path_picked_alone_is_drawn_or_edited() {
    let (mut editor, path) = drawing(&[]);
    assert_eq!(editor.path_to_edit(), Some(path));
    let other = editor
        .world
        .spawn("Crate", game::world::Transform::default());
    editor.selection.only(other);
    assert_eq!(editor.path_to_edit(), None);
    assert!(
        editor.path_drawn().is_none(),
        "the points placed are forgotten"
    );
    editor.selection.only(path);
    editor.selection.add(other);
    assert_eq!(editor.path_to_edit(), None);
}

#[test]
fn an_undo_in_the_middle_of_a_drag_lets_go_of_it() {
    let (mut editor, id) = drawing(&[[1.0, 1.0], [4.0, 1.0]]);
    editor.end_path(false);
    let before = editor.world.get(id).unwrap().path.clone().unwrap().points;
    editor.path_points.drag = Some(PointDrag {
        index: 1,
        added: false,
        before: before.clone(),
    });
    editor.step(true);
    assert!(editor.path_points.drag.is_none());
    // Undone, the path waits to be drawn again: the drag doesn't put its
    // points back.
    assert!(
        editor
            .world
            .get(id)
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .points
            .is_empty()
    );
}
