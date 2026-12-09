//! The command line: what the program was asked to do. Nothing, a level,
//! a project or `--test-scene` opens a window (`editor_window::started`
//! says which); `--check-project <folder>` checks a project with no
//! window and exits; `--play <folder>` plays it with no window, on a
//! script of input, printing what the Console says; `--help` says how to
//! use it.

use crate::editor::{Editor, MOST_TICKS};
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
    /// Play the project at this folder or file with no window, and exit.
    Play(Play),
    /// Say how to use the program, and exit.
    Help,
    /// Something it can't do: why.
    Wrong(String),
}

/// What `--play` plays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Play {
    /// The project's folder or file.
    pub(crate) project: PathBuf,
    /// The level, by its place in the project: none plays its first.
    pub(crate) level: Option<String>,
    /// How many ticks to play: none plays the script to its end and a
    /// tick more, or ten seconds.
    pub(crate) ticks: Option<u64>,
    /// The script of input's file.
    pub(crate) inputs: Option<PathBuf>,
}

/// `--play <project>`, then what's after it: a level, `--ticks <n>` and
/// `--inputs <script>`, each once.
fn play(args: &[OsString]) -> Result<Play, String> {
    let wrong = |what: String| {
        format!(
            "--play takes a project, then a level, --ticks <n> and --inputs <script>, each once: {what}."
        )
    };
    let mut args = args.iter();
    let project = args
        .next()
        .ok_or_else(|| wrong("there's no project after it".to_string()))?;
    let mut asked = Play {
        project: PathBuf::from(project),
        ..Play::default()
    };
    while let Some(arg) = args.next() {
        let word = arg.to_string_lossy();
        match word.as_ref() {
            "--ticks" if asked.ticks.is_none() => {
                let ticks = args
                    .next()
                    .and_then(|t| t.to_str()?.parse::<u64>().ok())
                    .filter(|t| (1..=MOST_TICKS).contains(t))
                    .ok_or_else(|| {
                        wrong(format!("--ticks needs a number from 1 to {MOST_TICKS}"))
                    })?;
                asked.ticks = Some(ticks);
            }
            "--inputs" if asked.inputs.is_none() => {
                let file = args
                    .next()
                    .ok_or_else(|| wrong("--inputs needs a script's file".to_string()))?;
                asked.inputs = Some(PathBuf::from(file));
            }
            level if !level.starts_with('-') && asked.level.is_none() => {
                asked.level = Some(level.replace('\\', "/"));
            }
            other => return Err(wrong(format!("not {other}"))),
        }
    }
    Ok(asked)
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
        Some("--play") => match play(&args[1..]) {
            Ok(asked) => Asked::Play(asked),
            Err(why) => Asked::Wrong(why),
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
         {program} --check-project <project folder or file>\n       \
         {program} --play <project folder or file> [<level>] [--ticks <n>] [--inputs <script>]\n\n\
         With nothing, opens the launcher; with a project or a level, the editor on it.\n\n  \
         --check-project <folder>\n      \
         Checks a project without a window, as the editor's Problems would: every\n      \
         level, entity file, clips file and screen, the game's code and its tags.\n      \
         The report is printed and kept in the project as {REPORT}.\n      \
         Exits 1 if there's an error (warnings don't fail it).\n  \
         --play <folder> [<level>]\n      \
         Plays a level (the project's first when none is named) with no window, as\n      \
         Play would, printing what the Console says with its tick. --ticks <n> plays\n      \
         n ticks (ten seconds when not said); --inputs <script> plays a script of\n      \
         input, a line a step: `60 press Space`, `62 release Space`. Exits 1 if the\n      \
         Console says an error.\n  \
         -h, --help\n      \
         Says this.\n"
    )
}

/// Plays as `asked`, printing each line; the program's exit code: 0 if
/// no error was said, 1 if one was, 2 if it couldn't start.
pub(crate) fn play_project(asked: &Play) -> i32 {
    let script = match &asked.inputs {
        None => game::input_script::Script::default(),
        Some(file) => {
            let read = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|text| game::input_script::Script::read(&text));
            match read {
                Ok(script) => script,
                Err(why) => {
                    eprintln!("The script {} can't be read: {why}", file.display());
                    return 2;
                }
            }
        }
    };
    let playing = crate::editor::Playing {
        level: asked.level.clone(),
        ticks: asked.ticks,
        script,
    };
    match Editor::play_project(&asked.project, &playing, &mut |line| println!("{line}")) {
        Ok(played) => i32::from(played.errors > 0 || played.stopped),
        Err(why) => {
            eprintln!("That project can't be played: {why}.");
            2
        }
    }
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
    fn play_takes_a_project_a_level_ticks_and_a_script() {
        assert_eq!(
            read_words(&[
                "--play",
                "Farm",
                "caves\\deep.vlevel",
                "--ticks",
                "60",
                "--inputs",
                "jump.txt"
            ]),
            Asked::Play(Play {
                project: PathBuf::from("Farm"),
                level: Some("caves/deep.vlevel".to_string()),
                ticks: Some(60),
                inputs: Some(PathBuf::from("jump.txt")),
            })
        );
        for wrong in [
            &["--play"][..],
            &["--play", "Farm", "--ticks"],
            &["--play", "Farm", "--ticks", "0"],
            &["--play", "Farm", "--ticks", "ten"],
            &["--play", "Farm", "a.vlevel", "b.vlevel"],
            &["--play", "Farm", "--inputs"],
            &["--play", "Farm", "--fly"],
        ] {
            assert!(matches!(read_words(wrong), Asked::Wrong(_)), "{wrong:?}");
        }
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
