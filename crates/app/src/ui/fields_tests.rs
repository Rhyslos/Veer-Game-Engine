use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};
use proptest::prelude::*;
use std::cell::Cell;

/// A window with no screen: frames are run with made-up input, and what
/// a field drew is found by its rectangle.
struct Window {
    ctx: Context,
    time: f64,
}

impl Window {
    fn new() -> Self {
        let ctx = Context::default();
        super::super::theme::apply(&ctx);
        let mut window = Self { ctx, time: 0.0 };
        // The fonts are taken in on the first frame.
        window.frame(vec![], |_| {});
        window
    }

    /// Runs one frame of `draw` with `events`.
    fn frame(&mut self, events: Vec<Event>, mut draw: impl FnMut(&mut Ui)) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| draw(ui));
        output.textures_delta.clear();
    }
}

fn press(at: Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]
}

fn release(at: Pos2) -> Vec<Event> {
    vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]
}

fn key(key: egui::Key) -> Vec<Event> {
    vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}

/// Clicks at `at`: a press, then a release, a frame each.
fn click(window: &mut Window, at: Pos2, draw: &mut impl FnMut(&mut Ui)) {
    window.frame(press(at), &mut *draw);
    window.frame(release(at), &mut *draw);
}

#[test]
fn typed_numbers_are_read_leniently() {
    assert_eq!(read_number("16"), Some(16.0));
    assert_eq!(read_number(" 2,5 "), Some(2.5));
    assert_eq!(read_number("16 px"), Some(16.0));
    assert_eq!(read_number("-0.75"), Some(-0.75));
    assert_eq!(read_number("1 000"), Some(1000.0));
    assert_eq!(read_number("35°"), Some(35.0));
    assert_eq!(read_number(""), None);
    assert_eq!(read_number("px"), None);
    assert_eq!(read_number("twelve"), None);
    assert_eq!(read_number("1e400"), None);
    assert_eq!(read_number("NaN"), None);
    assert_eq!(read_number("inf"), None);
}

#[test]
fn a_choice_matches_every_word_typed_in_any_case() {
    assert!(matches("Pixel-perfect", "pixel"));
    assert!(matches("Pixel-perfect", "PERF pix"));
    assert!(matches("Anything", ""));
    assert!(!matches("Smooth", "pixel"));
    assert!(!matches("Walk down", "walk up"));
}

#[test]
fn a_rename_keeps_only_a_new_name_that_isn_t_empty() {
    assert_eq!(
        kept_name("Slime", "  Hero "),
        Renamed::Keep("Hero".to_string())
    );
    assert_eq!(kept_name("Slime", "Slime"), Renamed::Leave);
    assert_eq!(kept_name("Slime", "   "), Renamed::Leave);
    assert_eq!(kept_name("Slime", ""), Renamed::Leave);
}

#[test]
fn shares_of_a_row_leave_a_gap_between_and_never_go_below_nothing() {
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        let whole = ui.available_width();
        let two = share_of(ui, 2);
        assert!((two * 2.0 + size::GAP - whole).abs() < 0.01);
        assert_eq!(share_of(ui, 0), whole);
        ui.set_max_width(1.0);
        assert!(share_of(ui, 5) >= 0.0);
    });
}

#[test]
fn a_text_box_takes_what_is_typed_once_clicked() {
    let mut window = Window::new();
    let mut value = String::from("Slime");
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        rect.set(text_box(ui, "Name", &mut value, "A name", 200.0).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(key(egui::Key::End), &mut draw);
    window.frame(vec![Event::Text("s".into())], &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(value, "Slimes");
}

#[test]
fn a_number_box_changes_when_dragged_across_and_stays_in_its_range() {
    let mut window = Window::new();
    let mut value = 10.0_f32;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(0.0, 20.0);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Width", &mut value, &number, 120.0).rect);
    };
    window.frame(vec![], &mut draw);
    let start = rect.get().center();
    window.frame(press(start), &mut draw);
    for step in 1..=20 {
        window.frame(
            vec![Event::PointerMoved(start + vec2(step as f32 * 10.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(start + vec2(200.0, 0.0)), &mut draw);
    assert_eq!(value, 20.0, "dragged far right, kept at the most");
}

#[test]
fn a_number_box_takes_a_typed_number_and_ignores_words() {
    let mut window = Window::new();
    let mut value = 16.0_f64;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(1.0, 256.0);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Pixels a unit", &mut value, &number, 120.0).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("32".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("lots".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(value, 32.0);
}

#[test]
fn a_checkbox_turns_on_and_off_with_clicks() {
    let mut window = Window::new();
    let mut on = false;
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        rect.set(checkbox(ui, "Flip", &mut on).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(on);
    let mut draw = |ui: &mut Ui| {
        rect.set(checkbox(ui, "Flip", &mut on).rect);
    };
    click(&mut window, at, &mut draw);
    assert!(!on);
}

#[test]
fn a_dropdown_opens_and_a_picked_row_changes_the_choice() {
    let mut window = Window::new();
    let mut chosen = 0;
    let rect = Cell::new(Rect::NOTHING);
    let choices = ["Pixel-perfect", "Smooth"];
    let mut draw = |ui: &mut Ui| {
        ui.add_space(10.0);
        let before = ui.cursor().min;
        dropdown(ui, "Scaling", &mut chosen, &choices, 200.0);
        rect.set(Rect::from_min_size(before, vec2(200.0, size::FIELD_H)));
    };
    window.frame(vec![], &mut draw);
    let field = rect.get();
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    // The list opens under the field: its second row.
    let second = pos2(
        field.center().x,
        field.bottom() + size::MENU_PAD + size::MENU_ROW_H * 1.5,
    );
    click(&mut window, second, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen, 1);
}

#[test]
fn a_long_dropdown_opens_with_a_box_that_finds_a_choice() {
    let mut window = Window::new();
    let names: Vec<String> = (1..=20).map(|n| format!("Clip {n}")).collect();
    let choices: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut chosen = 0;
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        let before = ui.cursor().min;
        dropdown(ui, "Clip", &mut chosen, &choices, 200.0);
        rect.set(Rect::from_min_size(before, vec2(200.0, size::FIELD_H)));
    };
    window.frame(vec![], &mut draw);
    let field = rect.get();
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    // The find box has the keyboard: typing narrows the list to Clip 17.
    window.frame(vec![Event::Text("17".into())], &mut draw);
    window.frame(vec![], &mut draw);
    // Its one row sits under the find box.
    let row = pos2(
        field.center().x,
        field.bottom() + size::MENU_PAD + size::FIELD_H + size::MENU_PAD + size::MENU_ROW_H / 2.0,
    );
    click(&mut window, row, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen, 16);
}

#[test]
fn a_rename_keeps_with_enter_and_leaves_with_escape() {
    for (finish, wanted) in [
        (egui::Key::Enter, Renamed::Keep("Hero".to_string())),
        (egui::Key::Escape, Renamed::Leave),
    ] {
        let mut window = Window::new();
        let mut typed = String::from("Slime");
        let mut answer = Renamed::Typing;
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(160.0, size::FIELD_H));
        let id = Id::new("rename");
        let mut first = true;
        let mut draw = |ui: &mut Ui| {
            answer = rename_in(ui, rect, id, "Slime", &mut typed, first);
            first = false;
        };
        window.frame(vec![], &mut draw);
        // All of the name is chosen at first, so typing replaces it.
        window.frame(vec![Event::Text("Hero".into())], &mut draw);
        window.frame(key(finish), &mut draw);
        assert_eq!(answer, wanted);
        assert_eq!(typed, "Hero");
    }
}

proptest! {
    #[test]
    fn any_typed_number_reads_as_a_finite_number_or_nothing(typed in ".{0,80}") {
        if let Some(n) = read_number(&typed) {
            prop_assert!(n.is_finite());
        }
    }

    #[test]
    fn a_number_typed_plainly_reads_back_as_itself(n in -1.0e6f64..1.0e6) {
        let typed = format!("{n}");
        prop_assert_eq!(read_number(&typed), Some(n));
    }
}
