use super::*;

#[test]
fn a_tab_is_named_after_its_file_or_what_it_is() {
    let level = PathBuf::from("levels/meadow.vlevel");
    let slime = PathBuf::from("slime.entity");
    assert_eq!(name_of(Some(&level), false), "meadow");
    assert_eq!(name_of(Some(&slime), true), "slime");
    assert_eq!(name_of(None, false), super::super::UNSAVED_NAME);
    assert_eq!(name_of(None, true), super::super::UNSAVED_ENTITY);
}

#[test]
fn closing_a_tab_brings_the_next_one_forward_or_the_one_before_the_last() {
    assert_eq!(next_front(0, 3), 1);
    assert_eq!(next_front(1, 3), 2);
    assert_eq!(next_front(2, 3), 1);
    assert_eq!(next_front(1, 2), 0);
}
