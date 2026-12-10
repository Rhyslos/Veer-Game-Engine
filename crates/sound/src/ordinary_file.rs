//! Opening a project's sound files safely: only ordinary files. A
//! project's folder can hold a link to a device (which never ends) or a
//! pipe (which waits for ever for someone to write to it), named like a
//! sound.

use std::fs::File;
use std::path::Path;

/// Opens the ordinary file at `path` for reading. A folder, a device or a
/// pipe, or a link to one, is refused at once, in plain words.
pub(crate) fn open(path: &Path) -> std::io::Result<File> {
    let refused =
        || std::io::Error::new(std::io::ErrorKind::InvalidData, "it isn't an ordinary file");
    // Checked before opening: opening a pipe waits for a writer.
    if !std::fs::metadata(path)?.is_file() {
        return Err(refused());
    }
    let file = File::open(path)?;
    // And once it's open: the name may have been pointed somewhere else in
    // between.
    if !file.metadata()?.is_file() {
        return Err(refused());
    }
    Ok(file)
}
