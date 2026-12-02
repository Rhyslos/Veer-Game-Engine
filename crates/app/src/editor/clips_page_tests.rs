use super::*;

fn page() -> OpenClips {
    let mut clips = Clips::new("0123456789abcdef");
    clips.clips.push(Clip::new("Walk", vec!["k 1".to_string()]));
    OpenClips::new(
        "art/k.vclips",
        AssetId::parse("fedcba9876543210").unwrap(),
        clips,
        String::new(),
    )
}

#[test]
fn a_frame_is_added_facing_the_way_shown() {
    let mut page = page();
    add_frame(&mut page, "k 2");
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
    page.clips.clips[0].set_ways(Ways::Four);
    page.facing = Facing::Left;
    add_frame(&mut page, "k 3");
    assert_eq!(
        page.clips.clips[0].frames(Facing::Left),
        ["k 1", "k 2", "k 3"]
    );
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
    page.picked = 9;
    add_frame(&mut page, "k 4");
}

#[test]
fn changes_undo_and_redo_in_order_and_a_new_change_clears_redo() {
    let mut page = page();
    assert!(!page.step(true), "nothing yet");
    let was = page.clips.clone();
    page.clips.clips[0].fps = 12.0;
    page.before_change(was);
    let was = page.clips.clone();
    page.clips.clips.push(Clip::new("Jump", Vec::new()));
    page.picked = 1;
    page.before_change(was);
    assert!(page.step(true));
    assert_eq!(page.clips.clips.len(), 1);
    assert_eq!(page.picked, 0, "the picked clip stays in the list");
    assert!(page.step(true));
    assert_eq!(page.clips.clips[0].fps, 8.0);
    assert!(page.step(false));
    assert_eq!(page.clips.clips[0].fps, 12.0);
    let was = page.clips.clone();
    page.clips.clips[0].looping = false;
    page.before_change(was);
    assert!(
        !page.step(false),
        "a new change clears what could be redone"
    );
}

#[test]
fn at_most_so_many_steps_are_kept() {
    let mut page = page();
    for n in 0..(MOST_UNDO + 20) {
        let was = page.clips.clone();
        page.clips.clips[0].fps = 1.0 + n as f32 * 0.1;
        page.before_change(was);
    }
    assert_eq!(page.undo.len(), MOST_UNDO);
    assert_eq!(page.name(), "k.vclips");
}

#[test]
fn the_columns_give_way_so_the_frames_always_show() {
    let wide = column_widths(1200.0);
    assert_eq!(wide, (size::CLIPS_LIST_W, size::CLIPS_SETTINGS_W));
    // The editor's first size leaves the centre about 530 points wide.
    let (list, settings) = column_widths(530.0);
    assert!(530.0 - list - settings >= 189.0, "{list} {settings}");
    assert!(list >= size::CLIPS_LIST_MIN_W && settings >= size::CLIPS_SETTINGS_MIN_W);
    // Narrower still, the columns stop at their narrowest.
    assert_eq!(
        column_widths(100.0),
        (size::CLIPS_LIST_MIN_W, size::CLIPS_SETTINGS_MIN_W)
    );
    // In between, they shrink smoothly.
    let mut last = column_widths(400.0);
    for width in (401..1200).step_by(10) {
        let now = column_widths(width as f32);
        assert!(now.0 >= last.0 && now.1 >= last.1);
        last = now;
    }
}
