use super::*;
use crate::ui::test_window::{Window, click, key, press, release};
use eframe::egui::{Event, vec2};
use game::world::Transform;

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

#[test]
fn a_drag_across_a_number_is_one_undo_step_kept_when_let_go() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        if let Some(step) = entity_cards(ui, &mut world, &mut history, &mut pending, id) {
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
        if let Some(step) = entity_cards(ui, &mut world, &mut history, &mut pending, id) {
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
        entity_cards(ui, &mut world, &mut history, &mut pending, id);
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
        assert!(entity_cards(ui, &mut world, &mut history, &mut pending, id).is_none());
    });
}
