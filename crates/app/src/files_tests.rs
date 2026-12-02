use super::*;

fn folder(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("veer-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn text_up_to_the_limit_is_read() {
    let dir = folder("fits");
    let path = dir.join("a.txt");
    std::fs::write(&path, "hello").unwrap();
    assert_eq!(read_text(&path, 5).unwrap(), "hello");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_over_the_limit_is_refused_saying_so() {
    let dir = folder("big");
    let path = dir.join("big.txt");
    std::fs::write(&path, vec![b'a'; (2 << 20) + 1]).unwrap();
    assert_eq!(
        read_text(&path, 2 << 20).unwrap_err(),
        "it's bigger than 2 MB"
    );
    assert_eq!(
        read_text(&path, 64 << 10).unwrap_err(),
        "it's bigger than 64 KB"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bytes_that_arent_text_and_missing_files_are_refused() {
    let dir = folder("bad");
    let path = dir.join("bin");
    std::fs::write(&path, [0xff, 0xfe]).unwrap();
    assert_eq!(read_text(&path, 10).unwrap_err(), "it isn't text");
    assert_eq!(read_bytes(&path, 10).unwrap(), [0xff, 0xfe]);
    assert!(read_text(&dir.join("missing"), 10).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
