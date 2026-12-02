use super::*;
use crate::ui::test_window::{Window, click, key};
use proptest::prelude::*;

#[test]
fn colours_turn_into_hue_shade_and_brightness_and_back() {
    for rgba in [
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 0.5],
        [0.0, 0.0, 1.0, 0.0],
        [0.36, 0.61, 1.0, 1.0],
        [0.5, 0.5, 0.5, 1.0],
        [0.0, 0.0, 0.0, 1.0],
    ] {
        assert!(close(to_rgba(to_hsva(rgba)), rgba), "{rgba:?}");
    }
    let red = to_hsva([1.0, 0.0, 0.0, 1.0]);
    assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
}

#[test]
fn hex_is_read_long_short_and_without_its_hash() {
    assert_eq!(read_hex("#FF8000"), Some([1.0, 128.0 / 255.0, 0.0]));
    assert_eq!(read_hex("f80"), Some([1.0, 136.0 / 255.0, 0.0]));
    assert_eq!(read_hex("  #ffffff "), Some([1.0, 1.0, 1.0]));
    for wrong in ["", "#", "#12", "#12345", "#GGGGGG", "#1234567", "red"] {
        assert_eq!(read_hex(wrong), None, "{wrong}");
    }
    assert_eq!(hex_of([1.0, 0.5, 0.0, 1.0]), "#FF8000");
}

#[test]
fn a_swatch_and_typed_hex_change_the_colour_keeping_its_see_through() {
    let mut window = Window::new();
    let rgba = std::cell::Cell::new([1.0, 1.0, 1.0, 0.5]);
    let mut draw = |ui: &mut egui::Ui| {
        let mut now = rgba.get();
        picker(ui, egui::Id::new("test picker"), &mut now);
        rgba.set(now);
    };
    window.frame(vec![], &mut draw);
    let blue = window.find("#5C9CFF").center();
    click(&mut window, blue, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(hex_of(rgba.get()), "#5C9CFF");
    assert_eq!(rgba.get()[3], 0.5);
    let hex = window.find("Hex").center();
    click(&mut window, hex, &mut draw);
    window.frame(
        vec![egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(vec![egui::Event::Text("#204060".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(hex_of(rgba.get()), "#204060");
    assert_eq!(rgba.get()[3], 0.5);
}

#[test]
fn a_grey_keeps_its_hue_while_its_shade_is_dragged_to_nothing() {
    let id = egui::Id::new("grey picker");
    let mut window = Window::new();
    let mut rgba = [1.0, 0.0, 0.0, 1.0];
    window.frame(vec![], |ui| {
        picker(ui, id, &mut rgba);
    });
    // As if the shade were dragged to the left edge: the colour turns
    // white, and the kept hue is still red.
    window.frame(vec![], |ui| {
        let mut kept = ui.data(|d| d.get_temp::<Hsva>(id.with("hsva"))).unwrap();
        kept.s = 0.0;
        ui.data_mut(|d| d.insert_temp(id.with("hsva"), kept));
        rgba = to_rgba(kept);
        picker(ui, id, &mut rgba);
        let after = ui.data(|d| d.get_temp::<Hsva>(id.with("hsva"))).unwrap();
        assert_eq!(after.h, 0.0);
        assert_eq!(hex_of(rgba), "#FFFFFF");
    });
}

proptest! {
    #[test]
    fn any_colour_goes_round_to_the_same_bytes(r in 0u8..=255, g in 0u8..=255, b in 0u8..=255, a in 0u8..=255) {
        let rgba = [r, g, b, a].map(|c| f32::from(c) / 255.0);
        prop_assert!(close(to_rgba(to_hsva(rgba)), rgba));
    }

    #[test]
    fn any_typed_text_is_read_or_refused(typed in ".{0,12}") {
        let _ = read_hex(&typed);
    }
}
