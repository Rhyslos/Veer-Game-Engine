use super::*;
use proptest::prelude::*;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("veer-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_new_project_is_a_folder_with_its_file_and_an_empty_first_level() {
    let folder = Folder::new("new");
    let made = create(&folder.0, "  Meadow ").unwrap();
    assert_eq!(made.root, folder.0.join("Meadow"));
    assert!(
        made.root.join("Meadow.vge").is_file(),
        "named after the game"
    );
    assert_eq!(made.main_level(), made.root.join("main.vlevel"));
    let level = crate::level_file::read(&made.main_level()).unwrap();
    assert!(level.is_empty());
    let opened = open(&made.root).unwrap();
    assert_eq!(opened, made);
    assert_eq!(
        open(&made.root.join("Meadow.vge")).unwrap(),
        made,
        "the file opens it too"
    );
}

#[test]
fn a_project_is_never_made_over_another_or_with_a_bad_name() {
    let folder = Folder::new("refused");
    create(&folder.0, "Meadow").unwrap();
    assert!(
        create(&folder.0, "Meadow")
            .unwrap_err()
            .contains("there already")
    );
    for bad in ["", "a/b", "..", "what?"] {
        assert!(create(&folder.0, bad).is_err(), "{bad:?}");
    }
    assert!(create(&folder.0.join("not there"), "Farm").is_err());
}

#[test]
fn a_folder_without_a_project_file_isn_t_a_project() {
    let folder = Folder::new("none");
    assert!(open(&folder.0).unwrap_err().contains("isn't a project"));
}

#[test]
fn a_folder_with_two_project_files_is_refused_but_either_file_opens() {
    let folder = Folder::new("two");
    let made = create(&folder.0, "Farm").unwrap();
    std::fs::copy(made.root.join("Farm.vge"), made.root.join("Farm copy.vge")).unwrap();
    assert!(open(&made.root).unwrap_err().contains("more than one"));
    let copy = open(&made.root.join("Farm copy.vge")).unwrap();
    assert_eq!(copy.file_name, "Farm copy.vge");
    assert_eq!(copy.file.name, "Farm");
}

#[test]
fn the_game_s_pixels_are_kept_and_read_back_within_limits() {
    let folder = Folder::new("pixels");
    let mut made = create(&folder.0, "Farm").unwrap();
    let pixels = PixelSettings {
        resolution: [480, 270],
        per_unit: 32.0,
        scaling: Scaling::Smooth,
    };
    made.file.game = Game::from(&pixels);
    made.save().unwrap();
    assert_eq!(open(&made.root).unwrap().file.game.pixels(), pixels);
    let wild = Game {
        resolution: [1, 99_999],
        per_unit: f32::NAN,
        scaling: SavedScaling::PixelPerfect,
    };
    let kept = wild.pixels();
    assert_eq!(kept.resolution, [16, 3840]);
    assert_eq!(kept.per_unit, 16.0);
}

#[test]
fn damaged_and_doubtful_project_files_are_refused_saying_why() {
    for (text, why) in [
        ("name = ", "damaged"),
        ("name = \"A\"\nformat = 9", "newer"),
        ("name = \"  \"", "name"),
        ("name = \"A\"\nmain = \"../escape.vlevel\"", "inside"),
        ("name = \"A\"\nmain = \"C:/elsewhere.vlevel\"", "inside"),
        ("name = \"A\"\nsurprise = true", "damaged"),
    ] {
        let refused = read(text).unwrap_err();
        assert!(refused.contains(why), "{text:?}: {refused}");
    }
    let file = read("name = \"A\"").unwrap();
    assert_eq!(file.main, "main.vlevel");
    assert_eq!(file.game, Game::default());
}

#[test]
fn recent_projects_are_newest_first_each_once_and_at_most_a_dozen() {
    let mut recent = Recent::default();
    for n in 0..20 {
        recent.opened(Path::new(&format!("/p/{n}")));
    }
    recent.opened(Path::new("/p/15"));
    assert_eq!(recent.projects.len(), MOST_RECENT);
    assert_eq!(recent.projects[0], PathBuf::from("/p/15"));
    assert_eq!(
        recent
            .projects
            .iter()
            .filter(|p| **p == Path::new("/p/15"))
            .count(),
        1
    );
    recent.forget(Path::new("/p/15"));
    assert_eq!(recent.projects[0], PathBuf::from("/p/19"));
}

proptest! {
    #[test]
    fn any_text_reads_as_a_project_file_or_says_why(text in ".{0,300}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_project_file_never_crashes(cut in 0usize..400, junk in ".{0,10}") {
        let text = write(&ProjectFile { format: FORMAT, name: "Meadow".into(), main: "main.vlevel".into(), game: Game::default() });
        let cut = cut.min(text.len());
        let cut = (0..=cut).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
        let _ = read(&format!("{}{junk}{}", &text[..cut], &text[cut..]));
    }
}

#[test]
fn renaming_the_game_renames_its_file_unless_the_name_is_taken() {
    let folder = Folder::new("rename");
    let mut made = create(&folder.0, "Farm").unwrap();
    made.file.name = "Farm Days".into();
    made.save().unwrap();
    assert_eq!(made.file_name, "Farm Days.vge");
    assert!(made.root.join("Farm Days.vge").is_file());
    assert!(!made.root.join("Farm.vge").exists(), "the old file goes");
    assert_eq!(open(&made.root).unwrap(), made);

    std::fs::write(made.root.join("Taken.vge"), "not ours").unwrap();
    made.file.name = "Taken".into();
    made.save().unwrap();
    assert_eq!(
        made.file_name, "Farm Days.vge",
        "a taken name keeps the old file"
    );
    assert_eq!(
        std::fs::read_to_string(made.root.join("Taken.vge")).unwrap(),
        "not ours"
    );
    made.file.name = "What?".into();
    made.save().unwrap();
    assert_eq!(
        made.file_name, "Farm Days.vge",
        "a name no file can have keeps it too"
    );
}
