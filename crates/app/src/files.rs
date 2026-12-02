//! Reading files from disk with a limit, so a huge or wrong file never
//! fills the memory before it's refused. Every file Veer reads goes
//! through here.

use std::io::Read;
use std::path::Path;

/// The file at `path`'s bytes, refusing one longer than `most` bytes.
pub(crate) fn read_bytes(path: &Path, most: usize) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(most as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > most {
        return Err(too_big(most));
    }
    Ok(bytes)
}

/// The file at `path`'s text, refusing one longer than `most` bytes or
/// that isn't text.
pub(crate) fn read_text(path: &Path, most: usize) -> Result<String, String> {
    String::from_utf8(read_bytes(path, most)?).map_err(|_| "it isn't text".to_string())
}

/// Why a file longer than `most` bytes is refused, in words.
fn too_big(most: usize) -> String {
    if most >= 1 << 20 {
        format!("it's bigger than {} MB", most >> 20)
    } else {
        format!("it's bigger than {} KB", (most >> 10).max(1))
    }
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
