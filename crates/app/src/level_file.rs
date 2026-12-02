//! Level files on disk: reading and saving them, and the system's Open and
//! Save windows, shown on a thread of their own so the editor keeps
//! drawing while one is open.

use game::World;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// The extension of level files.
pub(crate) const EXTENSION: &str = "vlevel";

/// What a file window was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Opening a level.
    Open,
    /// Saving the level under a name.
    Save,
    /// Choosing a folder for the Library.
    Folder,
}

/// The Open, Save or folder window, while one is open.
#[derive(Debug, Default)]
pub(crate) struct FileWindow {
    open: Option<(Purpose, Receiver<Option<PathBuf>>)>,
}

impl FileWindow {
    /// Shows the system's Open or Save window, suggesting `name` to save
    /// as. The choice comes back from [`Self::chosen`]. Nothing happens if
    /// one is open already.
    pub(crate) fn ask(&mut self, purpose: Purpose, name: &str) {
        if self.open.is_some() {
            return;
        }
        let (sender, receiver) = channel();
        let name = format!("{name}.{EXTENSION}");
        std::thread::spawn(move || {
            let window = rfd::FileDialog::new().add_filter("Level", &[EXTENSION]);
            let choice = match purpose {
                Purpose::Open => window.set_title("Open level").pick_file(),
                Purpose::Save => window
                    .set_title("Save level")
                    .set_file_name(name)
                    .save_file(),
                Purpose::Folder => rfd::FileDialog::new()
                    .set_title("Choose a folder for the Library")
                    .pick_folder(),
            };
            let _ = sender.send(choice);
        });
        self.open = Some((purpose, receiver));
    }

    /// The file chosen, and what for, once the window closes: `None` as the
    /// file if it was cancelled.
    pub(crate) fn chosen(&mut self) -> Option<(Purpose, Option<PathBuf>)> {
        let (purpose, receiver) = self.open.as_ref()?;
        let purpose = *purpose;
        let choice = match receiver.try_recv() {
            Ok(choice) => choice,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            // The window's thread ended without an answer.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        self.open = None;
        let choice = choice.map(|path| match purpose {
            Purpose::Save => with_extension(&path),
            Purpose::Open | Purpose::Folder => path,
        });
        Some((purpose, choice))
    }
}

/// `path` ending in `.vlevel`.
pub(crate) fn with_extension(path: &Path) -> PathBuf {
    let has = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
    if has {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{EXTENSION}"));
        PathBuf::from(name)
    }
}

/// The level in the file at `path`, or why it can't be opened.
pub(crate) fn read(path: &Path) -> Result<World, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(game::level::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > game::level::MAX_BYTES {
        return Err(format!(
            "it's bigger than {} MB",
            game::level::MAX_BYTES >> 20
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_string())?;
    game::level::read(&text).map_err(|e| e.to_string())
}

/// Saves `world` to `path`: written beside it first, then swapped in, so a
/// save cut short never leaves half a level.
pub(crate) fn save(path: &Path, world: &World) -> Result<(), String> {
    let text = game::level::write(world);
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".saving");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, path).map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        e.to_string()
    })
}

#[cfg(test)]
#[path = "level_file_tests.rs"]
mod tests;
