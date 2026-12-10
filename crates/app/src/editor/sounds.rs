//! Sound in the editor: the sound card, opened on a worker as the editor
//! starts (opening one can take a moment), and sound files read on workers
//! too, then kept, so the frame never waits. A double-click on a sound in
//! the Library plays it ([`Editor::play_sound_file`]). With no sound card
//! the editor carries on silent.

use super::Editor;
use sound::{Clip, SoundDevice};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The sound card and the sound files read so far.
#[derive(Default)]
pub(super) struct Sounds {
    /// The device, once it's open: silent when there's no sound card, and
    /// none at all in an editor with no window.
    pub(super) device: Option<SoundDevice>,
    /// The device being opened.
    opening: Option<Receiver<SoundDevice>>,
    /// Sound files read, by their place in the project, each kept with
    /// when it last changed: read again once it changes.
    read: HashMap<String, (Option<std::time::SystemTime>, Result<Clip, String>)>,
    /// Sound files being read, by their place.
    reading: HashMap<String, Receiver<Result<Clip, String>>>,
    /// The sound to preview once it's read, by its place.
    waiting: Option<String>,
}

impl Sounds {
    /// Starts opening the sound card on a worker. A card that can't be
    /// opened gives a silent device.
    pub(super) fn open() -> Self {
        let (send, opened) = channel();
        std::thread::spawn(move || {
            let device = SoundDevice::open().unwrap_or_else(|_| SoundDevice::silent());
            let _ = send.send(device);
        });
        Self {
            opening: Some(opened),
            ..Self::default()
        }
    }

    /// The clip at `path` (its place in the project, `full` on disk), if
    /// it's read and unchanged; otherwise starts reading it, and none.
    pub(super) fn clip(&mut self, path: &str, full: PathBuf) -> Option<&Result<Clip, String>> {
        let changed = std::fs::metadata(&full).and_then(|m| m.modified()).ok();
        let fresh = self
            .read
            .get(path)
            .is_some_and(|(when, _)| *when == changed);
        if !fresh {
            self.read.remove(path);
            if !self.reading.contains_key(path) {
                let (send, read) = channel();
                std::thread::spawn(move || {
                    let _ = send.send(sound::read_file(&full).map_err(|why| why.to_string()));
                });
                self.reading.insert(path.to_string(), read);
            }
            return None;
        }
        self.read.get(path).map(|(_, clip)| clip)
    }

    /// Takes in what the workers finished: the device, and files read. Any
    /// words to show (a preview's file that can't be read).
    pub(super) fn take_in(&mut self, root: Option<&std::path::Path>) -> Option<String> {
        if let Some(opening) = &self.opening {
            match opening.try_recv() {
                Ok(device) => {
                    self.device = Some(device);
                    self.opening = None;
                }
                Err(TryRecvError::Disconnected) => self.opening = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let done: Vec<String> = self
            .reading
            .iter()
            .filter_map(|(path, read)| match read.try_recv() {
                Ok(clip) => {
                    let full = root.map(|r| r.join(path));
                    let changed =
                        full.and_then(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
                    self.read.insert(path.clone(), (changed, clip));
                    Some(path.clone())
                }
                Err(TryRecvError::Disconnected) => Some(path.clone()),
                Err(TryRecvError::Empty) => None,
            })
            .collect();
        for path in &done {
            self.reading.remove(path);
        }
        let waiting = self.waiting.clone()?;
        let (_, clip) = self.read.get(&waiting)?;
        self.waiting = None;
        let device = self.device.as_mut()?;
        let name = waiting.rsplit('/').next().unwrap_or(&waiting);
        match clip {
            Ok(clip) => device
                .preview(clip)
                .err()
                .map(|why| format!("Couldn't play {name}: {why}")),
            Err(why) => Some(format!("Couldn't play {name}: {why}")),
        }
    }
}

impl Editor {
    /// Plays the sound file at `path` (its place in the project) once,
    /// over whatever preview was playing, as soon as it's read.
    pub(super) fn play_sound_file(&mut self, path: &str) {
        let Some(root) = self.library.as_ref().map(|l| l.root().to_path_buf()) else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        self.sounds.waiting = Some(path.to_string());
        let _ = self.sounds.clip(path, root.join(path));
        self.message = Some(match &self.sounds.device {
            Some(device) if device.is_silent() => {
                format!("{name} can't be heard: there's no sound card")
            }
            _ => format!("Playing {name}"),
        });
        if let Some(said) = self.sounds.take_in(Some(&root)) {
            self.message = Some(said);
        }
    }

    /// Takes in what the sound workers finished, once a frame.
    pub(super) fn keep_sounds(&mut self) {
        let root = self.library.as_ref().map(|l| l.root().to_path_buf());
        if let Some(said) = self.sounds.take_in(root.as_deref()) {
            self.message = Some(said);
        }
    }
}
