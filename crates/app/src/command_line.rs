//! The command line: what the program was asked to do. Nothing, a level,
//! a project or `--test-scene` opens a window (`editor_window::started`
//! says which); `--check-project <folder>` checks a project with no
//! window and exits; `--help` says how to use it.

use crate::editor::Editor;
use crate::editor_window::{self, Started};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// A window: the launcher, or the editor on something.
    Window(Started),
    /// Check the project at this folder or file, and exit.
    CheckProject(PathBuf),
    /// Say how to use the program, and exit.
    Help,
    /// Something it can't do: why.
    Wrong(String),
}

/// Reads the program's arguments (after its own name).
pub(crate) fn read(args: impl IntoIterator<Item = OsString>) -> Asked {
    let args: Vec<OsString> = args.into_iter().collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--help" | "-h") => Asked::Help,
        Some("--check-project") => match &args[1..] {
            [folder] => Asked::CheckProject(PathBuf::from(folder)),
            [] => Asked::Wrong("--check-project needs a project's folder after it.".to_string()),
            [_, extra, ..] => Asked::Wrong(format!(
                "--check-project takes one folder, not {}.",
                extra.to_string_lossy()
            )),
        },
        Some(other) if other.starts_with("--") && !editor_window::is_flag(other) => {
            Asked::Wrong(format!("{other} isn't something Veer knows."))
        }
        _ => Asked::Window(editor_window::started(args)),
    }
}

/// How to use the program, for `--help`.
pub(crate) fn usage() -> String {
    let program = crate::branding::APP_ID;
    format!(
        "Usage: {program} [<project folder or file> | <level file> | --test-scene]\n       \
         {program} --check-project <project folder or file>\n\n\
         With nothing, opens the launcher; with a project or a level, the editor on it.\n\n  \
         --check-project <folder>\n      \
         Checks a project without a window, as the editor's Problems would: every\n      \
         level, entity file, clips file and screen, the game's code and its tags.\n      \
         The report is printed and kept in the project as {REPORT}.\n      \
         Exits 1 if there's an error (warnings don't fail it).\n  \
         -h, --help\n      \
         Says this.\n"
    )
}

/// Where the report is kept in a project's folder: hidden from the
/// Library, as it starts with a dot.
pub(crate) const REPORT: &str = ".reports/check-project.txt";

/// Checks the project at `path`, printing the report and keeping it in
/// the project; the program's exit code: 0 if it checks out, 1 if not, 2
/// if it can't be opened.
pub(crate) fn check_project(path: &Path) -> i32 {
    let report = match Editor::check_project(path) {
        Ok(report) => report,
        Err(why) => {
            eprintln!("That project can't be opened: {why}.");
            return 2;
        }
    };
    let text = report.text();
    print!("{text}");
    if let Ok(project) = crate::project::open(path) {
        let kept = project.root.join(REPORT);
        let written = kept
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&kept, &text));
        if let Err(why) = written {
            eprintln!("The report couldn't be kept in {}: {why}.", kept.display());
        }
    }
    i32::from(report.errors() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_words(words: &[&str]) -> Asked {
        read(words.iter().map(OsString::from))
    }

    #[test]
    fn nothing_opens_the_launcher() {
        assert_eq!(read_words(&[]), Asked::Window(Started::default()));
        assert!(matches!(read_words(&["--test-scene"]), Asked::Window(_)));
    }

    #[test]
    fn check_project_takes_one_folder() {
        assert_eq!(
            read_words(&["--check-project", "Farm"]),
            Asked::CheckProject(PathBuf::from("Farm"))
        );
        assert!(matches!(read_words(&["--check-project"]), Asked::Wrong(_)));
        assert!(matches!(
            read_words(&["--check-project", "a", "b"]),
            Asked::Wrong(_)
        ));
    }

    #[test]
    fn unknown_options_are_explained() {
        assert_eq!(read_words(&["-h"]), Asked::Help);
        let Asked::Wrong(why) = read_words(&["--fly"]) else {
            panic!("--fly isn't known");
        };
        assert!(why.contains("--fly"));
        assert!(usage().contains("--check-project"));
    }

    #[test]
    fn a_check_keeps_its_report_in_the_project() {
        let folder = std::env::temp_dir().join(format!("veer-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let root = crate::project::create(&folder, "Farm")
            .expect("a project")
            .root;
        assert_eq!(check_project(&root), 0);
        let kept = std::fs::read_to_string(root.join(REPORT)).expect("the report");
        assert!(kept.starts_with("Checking Farm"));
        assert_eq!(check_project(&folder.join("nothing here")), 2);
    }
}
