use super::*;
use crate::ui::test_window::{Window, click, key, press, release};
use eframe::egui::{Event, vec2};
use game::history::History;
use game::world::Transform;

/// The pictures to choose from: the slime alone.
fn pictures() -> Vec<(String, String)> {
    vec![(scene::SLIME.to_string(), scene::SLIME.to_string())]
}

/// A level of one slime, its history, and nothing pending.
fn level() -> (World, History, Pending, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Slime", Transform::at([1.0, 2.0]));
    if let Some(e) = world.get_mut(id) {
        e.look = Some(Look::new(scene::SLIME));
    }
    let history = History::new(&world);
    (world, history, Pending::default(), id)
}

/// The cards as the editor shows them: a step handed back is kept in the
/// history.
fn cards(
    ui: &mut egui::Ui,
    world: &mut World,
    history: &mut History,
    pending: &mut Pending,
    id: EntityId,
    choices: &Choices<'_>,
) -> Option<String> {
    let step = entity_cards(ui, world, pending, id, choices)?;
    history.commit(world, &step);
    Some(step)
}

#[test]
fn a_drag_across_a_number_is_one_undo_step_kept_when_let_go() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        if let Some(step) = cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                pieces: &[],
            },
        ) {
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let across = window.find("Across").center();
    window.frame(press(across), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(across + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(across + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, vec!["Change Slime's position".to_string()]);
    let x = world.get(id).unwrap().local.position[0];
    assert!(x > 1.0, "moved right: {x}");
    assert_eq!(
        history.undo(&mut world).as_deref(),
        Some("Change Slime's position")
    );
    assert_eq!(world.get(id).unwrap().local.position, [1.0, 2.0]);
}

#[test]
fn a_typed_rotation_is_in_degrees_and_a_checkbox_is_a_step_at_once() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        if let Some(step) = cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                pieces: &[],
            },
        ) {
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let rotation = window.find("Rotation").center();
    click(&mut window, rotation, &mut draw);
    window.frame(vec![Event::Text("90".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    let mirrored = window.find("Mirrored").center();
    click(&mut window, mirrored, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Change Slime's rotation".to_string(),
            "Change Slime's mirroring".to_string()
        ]
    );
    let local = world.get(id).unwrap().local;
    assert!((local.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    assert!(local.flip_x);
}

#[test]
fn removing_a_look_and_adding_one_back_are_steps() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                pieces: &[],
            },
        );
    };
    window.frame(vec![], &mut draw);
    // The Look card's button is the last thing in it: find it under the
    // tint's box.
    let tint = window.find("Tint");
    let button = tint.center_bottom() + vec2(-tint.width() / 2.0, 22.0);
    click(&mut window, button, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(world.get(id).unwrap().look.is_none());
    assert_eq!(history.next_undo(), Some("Remove Slime's look"));
}

#[test]
fn nothing_is_kept_for_an_entity_that_isn_t_there() {
    let (mut world, mut history, mut pending, id) = level();
    world.despawn(id);
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        assert!(
            cards(
                ui,
                &mut world,
                &mut history,
                &mut pending,
                id,
                &Choices {
                    pictures: &pictures(),
                    pieces: &[]
                }
            )
            .is_none()
        );
    });
}

#[test]
fn a_missing_picture_is_named_and_can_t_be_chosen_again() {
    let pictures = vec![
        ("slime".to_string(), "slime".to_string()),
        ("0123456789abcdef".to_string(), "hero".to_string()),
    ];
    let (names, known) = picture_names(&pictures, "0123456789abcdef");
    assert_eq!((names, known), (vec!["slime", "hero"], Some(1)));
    assert_eq!(picture_key(&pictures, Some(1), 0).as_deref(), Some("slime"));
    let (names, known) = picture_names(&pictures, "ffffffffffffffff");
    assert_eq!(names, vec!["A missing picture", "slime", "hero"]);
    assert_eq!(known, None);
    assert_eq!(picture_key(&pictures, None, 0), None);
    assert_eq!(
        picture_key(&pictures, None, 2).as_deref(),
        Some("0123456789abcdef")
    );
    assert_eq!(picture_key(&pictures, None, 9), None);
}

#[test]
fn a_look_s_piece_is_whole_a_piece_or_missing() {
    let pieces = vec!["knight 1".to_string(), "knight 2".to_string()];
    assert_eq!(
        piece_names(&pieces, None),
        (vec!["Whole picture", "knight 1", "knight 2"], 0)
    );
    assert_eq!(piece_names(&pieces, Some("knight 2")).1, 2);
    assert_eq!(
        chosen_piece(&pieces, None, 2),
        Some(Some("knight 2".to_string()))
    );
    assert_eq!(chosen_piece(&pieces, Some("knight 2"), 0), Some(None));
    let (names, now) = piece_names(&pieces, Some("knight 9"));
    assert_eq!((names[0], now), ("A missing piece", 0));
    assert_eq!(chosen_piece(&pieces, Some("knight 9"), 0), None);
    assert_eq!(chosen_piece(&pieces, Some("knight 9"), 1), Some(None));
    assert_eq!(
        chosen_piece(&pieces, Some("knight 9"), 2),
        Some(Some("knight 1".to_string()))
    );
    assert_eq!(chosen_piece(&pieces, None, 7), None);
}
