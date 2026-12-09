use super::*;

fn hud() -> Screen {
    let mut gold = Element::text("Gold");
    if let Shows::Text { words, .. } = &mut gold.shows {
        *words = "Gold {Score.coins}".to_string();
    }
    let mut health = Element::bar("Health");
    health.pin = Pin::TopRight;
    if let Shows::Bar { value, most, .. } = &mut health.shows {
        *value = "Player.hp".to_string();
        *most = "Player.maxHp".to_string();
    }
    let title = Element::text("Title");
    Screen {
        elements: vec![gold, health, title, Element::picture("Coin")],
    }
}

#[test]
fn a_screen_reads_back_as_it_was_written() {
    let screen = hud();
    let text = write(&screen);
    assert!(text.contains("[[element]]"), "{text}");
    assert!(text.contains("kind = \"bar\""), "{text}");
    assert_eq!(read(&text).unwrap(), screen);
}

#[test]
fn elements_keep_their_place_from_their_pin() {
    let mut e = Element::bar("Health");
    e.offset = [4.0, 2.0];
    e.size = [60.0, 6.0];
    let at = |pin, e: &mut Element| {
        e.pin = pin;
        e.placed([320, 180], [0.0, 0.0]).0
    };
    assert_eq!(at(Pin::TopLeft, &mut e), [4.0, 2.0]);
    assert_eq!(at(Pin::TopRight, &mut e), [320.0 - 4.0 - 60.0, 2.0]);
    assert_eq!(at(Pin::BottomRight, &mut e), [256.0, 180.0 - 2.0 - 6.0]);
    assert_eq!(
        at(Pin::Middle, &mut e),
        [160.0 + 4.0 - 30.0, 90.0 + 2.0 - 3.0]
    );
    // A text is placed by the size it's laid out at.
    let t = Element::text("Gold");
    assert_eq!(
        t.placed([320, 180], [30.0, 10.0]),
        ([8.0, 8.0], [30.0, 10.0])
    );
}

#[test]
fn bad_screens_are_refused_in_plain_words() {
    let good = write(&hud());
    for (bad, said) in [
        (
            good.replace("name = \"Gold\"", "name = \"Health\""),
            "two elements",
        ),
        (
            good.replace("name = \"Gold\"", "name = \"2Gold\""),
            "can't use",
        ),
        (good.replace("format = 1", "format = 9"), "newer"),
        (
            "format = 1\n[[element]]\nname = \"A\"\nkind = \"wheel\"\n".to_string(),
            "damaged",
        ),
        (
            good.replacen("offset = [8.0, 8.0]", "offset = [8.0, 1e9]", 1),
            "out of range",
        ),
    ] {
        let why = read(&bad).unwrap_err().0;
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(read(&"x".repeat(MAX_BYTES + 1)).is_err());
}

#[test]
fn the_code_reads_only_values_from_the_game() {
    let (text, lines) = code(&[("Hud".to_string(), hud())]);
    assert!(
        text.contains("Screens.setText(ScreenPart.Hud.Gold, \"Gold {Score.coins}\");"),
        "{text}"
    );
    assert!(
        text.contains("Screens.setBar(ScreenPart.Hud.Health, Player.hp, Player.maxHp);"),
        "{text}"
    );
    assert!(!text.contains("Title"), "plain words aren't set: {text}");
    assert_eq!(
        lines,
        [
            (5, "Hud".to_string(), "Gold".to_string()),
            (6, "Hud".to_string(), "Health".to_string())
        ]
    );
    let line_5 = text.lines().nth(4).unwrap();
    assert!(line_5.contains("Gold"), "{line_5}");
}

proptest::proptest! {
    #[test]
    fn any_text_reads_as_a_screen_or_says_why(text in ".{0,400}") {
        let _ = read(&text);
    }
}
