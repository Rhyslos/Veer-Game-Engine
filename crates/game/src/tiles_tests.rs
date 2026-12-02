use super::*;
use proptest::prelude::*;

fn map() -> TileMap {
    TileMap::new("0123456789abcdef", [16, 16])
}

#[test]
fn cells_are_painted_emptied_and_read_back() {
    let mut map = map();
    assert!(map.set((0, 0), Some("grass 1")));
    assert!(
        !map.set((0, 0), Some("grass 1")),
        "the same again changes nothing"
    );
    assert!(map.set((-3, 2), Some("stone 1")));
    assert_eq!(map.get((0, 0)), Some("grass 1"));
    assert_eq!(map.get((-3, 2)), Some("stone 1"));
    assert_eq!(map.get((1, 1)), None);
    assert_eq!(map.len(), 2);
    assert!(map.set((0, 0), None));
    assert!(!map.set((0, 0), None));
    assert_eq!(map.len(), 1);
    assert_eq!(map.bounds(), Some(((-3, 2), (-3, 2))));
    assert!(!map.set((FARTHEST + 1, 0), Some("x")), "too far");
}

#[test]
fn a_fill_paints_what_is_joined_and_alike_and_no_further() {
    let mut map = map();
    for x in 0..4 {
        for y in 0..3 {
            map.set((x, y), Some("grass"));
        }
    }
    map.set((2, 0), Some("wall"));
    map.set((2, 1), Some("wall"));
    map.set((2, 2), Some("wall"));
    assert_eq!(map.fill((0, 0), Some("sand")), 6, "the wall stops it");
    assert_eq!(map.get((3, 0)), Some("grass"));
    assert_eq!(map.fill((0, 0), Some("sand")), 0);
    // Emptying by filling.
    assert_eq!(map.fill((3, 1), None), 3);
    // Filling an empty cell stays inside the painted cells' bounds: the
    // emptied column is outside them now, a hole inside isn't.
    assert_eq!(map.fill((3, 1), Some("water")), 0);
    map.set((1, 1), None);
    assert_eq!(map.fill((1, 1), Some("water")), 1);
    assert_eq!(map.fill((10, 10), Some("water")), 0, "outside: nothing");
    assert_eq!(
        TileMap::new("p", [16, 16]).fill((0, 0), Some("x")),
        0,
        "an empty map has no bounds"
    );
}

#[test]
fn a_map_packs_and_unpacks_whole() {
    let mut map = map();
    map.set((0, 0), Some("a"));
    map.set((1, 0), Some("b"));
    map.set((2, 0), Some("a"));
    map.set((3, 0), Some("c"));
    map.set((3, 0), None);
    let (names, cells) = map.packed();
    assert_eq!(
        names,
        vec!["a".to_string(), "b".to_string()],
        "unused names left out"
    );
    assert_eq!(cells.len(), 3);
    let back = TileMap::unpacked(&map.picture, map.cell, names, &cells).unwrap();
    assert_eq!(
        back.cells().collect::<Vec<_>>(),
        map.cells().collect::<Vec<_>>()
    );
}

#[test]
fn a_damaged_map_is_refused_saying_why() {
    assert!(TileMap::unpacked("p", [16, 16], vec![], &[[0, 0, 0]]).is_err());
    assert!(TileMap::unpacked("p", [16, 16], vec!["a".into()], &[[0, 0, -1]]).is_err());
    assert!(TileMap::unpacked("p", [0, 16], vec![], &[]).is_err());
    assert!(TileMap::unpacked("p", [16, 16], vec!["a".into()], &[[FARTHEST + 1, 0, 0]]).is_err());
    assert!(TileMap::unpacked("p", [16, 16], vec!["a".into()], &[[1, 2, 0]]).is_ok());
}

#[test]
fn a_tile_map_file_is_written_and_read_back_whole() {
    let mut map = map();
    map.set((0, 0), Some("grass 1"));
    map.set((-3, 7), Some("stone 2"));
    let text = write(&map);
    assert!(text.starts_with("format = 1"), "{text}");
    assert_eq!(read(&text).unwrap(), map);
    map.file = "0123456789abcdef".into();
    let back = read(&write(&map)).unwrap();
    assert_eq!(
        back.file, "",
        "the file's ID isn't written: the Library knows it"
    );
    assert!(back.cells().eq(map.cells()));
    assert_eq!(
        read(&write(&TileMap::new("p", [8, 8]))).unwrap(),
        TileMap::new("p", [8, 8])
    );
}

#[test]
fn a_damaged_tile_map_file_is_refused_saying_why() {
    let good = write(&map());
    assert!(
        read(&good.replace("format = 1", "format = 2"))
            .unwrap_err()
            .contains("newer")
    );
    assert!(read("format = 1\npicture = \"p\"").is_err(), "no cell size");
    assert!(read(&format!("{good}\nmore = 1")).is_err(), "unknown keys");
    assert!(read("format = 1\npicture = \"p\"\ncell = [0, 16]").is_err());
    assert!(
        read(&"#".repeat(MAX_BYTES + 1))
            .unwrap_err()
            .contains("too big")
    );
    assert!(
        read("format = 1\npicture = \"p\"\ncell = [16, 16]\nnames = [\"a\"]\ncells = [[0, 0, 1]]")
            .is_err()
    );
}

proptest! {
    #[test]
    fn any_text_is_read_or_refused_as_a_tile_map_never_a_crash(text in ".{0,400}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_tile_map_file_is_read_or_refused(
        cut in 0usize..400, junk in "[\\[\\]=\"a-z0-9., \n-]{0,20}"
    ) {
        let mut map = map();
        for n in 0..12 {
            map.set((n - 6, n % 3), Some(&format!("tile {}", n % 4)));
        }
        let text = write(&map);
        let at = text.char_indices().map(|(n, _)| n).nth(cut % text.len().max(1)).unwrap_or(0);
        let damaged = format!("{}{junk}{}", &text[..at], &text[at..]);
        if let Ok(back) = read(&damaged) {
            prop_assert!(back.len() <= MOST_CELLS);
        }
    }

    #[test]
    fn any_painting_written_to_a_file_reads_back_the_same(
        strokes in proptest::collection::vec((-50i32..50, -50i32..50, proptest::option::of(0u8..9)), 0..200)
    ) {
        let mut map = map();
        for (x, y, tile) in strokes {
            let name = tile.map(|t| format!("tile {t}"));
            map.set((x, y), name.as_deref());
        }
        prop_assert_eq!(read(&write(&map)).unwrap(), map);
    }

    #[test]
    fn any_painting_packs_and_unpacks_to_the_same_map(
        strokes in proptest::collection::vec((-20i32..20, -20i32..20, proptest::option::of(0u8..5)), 0..200)
    ) {
        let mut map = map();
        for (x, y, tile) in strokes {
            let name = tile.map(|t| format!("tile {t}"));
            map.set((x, y), name.as_deref());
        }
        let (names, cells) = map.packed();
        let back = TileMap::unpacked(&map.picture, map.cell, names, &cells).unwrap();
        prop_assert_eq!(back.cells().collect::<Vec<_>>(), map.cells().collect::<Vec<_>>());
    }

    #[test]
    fn a_fill_never_paints_outside_the_bounds(
        painted in proptest::collection::vec((-8i32..8, -8i32..8), 1..40), from in (-10i32..10, -10i32..10)
    ) {
        let mut map = map();
        for at in &painted {
            map.set(*at, Some("a"));
        }
        let (min, max) = map.bounds().unwrap();
        map.fill(from, Some("b"));
        for (at, _) in map.cells() {
            prop_assert!(at.0 >= min.0 && at.0 <= max.0 && at.1 >= min.1 && at.1 <= max.1);
        }
    }
}
