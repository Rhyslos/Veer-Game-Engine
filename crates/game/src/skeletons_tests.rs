use crate::skeletons::*;
use std::collections::HashMap;

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// A body standing up from the entity's place, and an arm from its top
/// pointing right.
fn soldier() -> Skeleton {
    let body = Bone {
        length: 20.0,
        ..Bone::new("Body", None)
    };
    let arm = Bone {
        turn: -90.0,
        length: 10.0,
        ..Bone::new("Arm", Some(&body))
    };
    Skeleton {
        bones: vec![body, arm],
    }
}

#[test]
fn a_bone_hangs_from_its_parents_end_and_turns_with_it() {
    let skeleton = soldier();
    let placed = skeleton.pose(&HashMap::new());
    assert!(near(placed[0].end, [0.0, 20.0]));
    assert!(near(placed[1].start, [0.0, 20.0]));
    assert!(near(placed[1].end, [10.0, 20.0]), "{:?}", placed[1]);
    // Game code turns the body: the arm goes along.
    let turns = HashMap::from([("Body".to_string(), 0.0)]);
    let placed = skeleton.pose(&turns);
    assert!(near(placed[1].start, [20.0, 0.0]));
    assert!(near(placed[1].end, [20.0, -10.0]), "{:?}", placed[1]);
}

#[test]
fn a_picture_is_pinned_to_its_joint() {
    let placed = Placed {
        start: [5.0, 5.0],
        end: [5.0, 15.0],
        angle: 0.0,
    };
    // A 10 by 4 picture pinned by its left middle: its feet are 5 right
    // and 2 down from the joint.
    assert!(near(
        picture_feet(&placed, [0.0, 2.0], [10.0, 4.0], 0.0),
        [10.0, 3.0]
    ));
    // Turned a quarter from how it's drawn.
    assert!(near(
        picture_feet(&placed, [0.0, 2.0], [10.0, 4.0], 90.0),
        [7.0, 10.0]
    ));
}

#[test]
fn a_skeleton_reads_back_as_written() {
    let mut skeleton = soldier();
    skeleton.bones[1].picture = "abc123".to_string();
    skeleton.bones[1].piece = Some("arm".to_string());
    skeleton.bones[1].pin = [1.0, 2.5];
    assert_eq!(read(&write(&skeleton)).unwrap(), skeleton);
}

#[test]
fn a_file_it_cant_use_says_why() {
    let mut twice = soldier();
    twice.bones[1].name = "Body".to_string();
    let mut lost = soldier();
    lost.bones[1].parent = Some("Leg".to_string());
    let mut looped = soldier();
    looped.bones[0].parent = Some("Arm".to_string());
    let mut badly_named = soldier();
    badly_named.bones[0].name = "my body".to_string();
    let mut far = soldier();
    far.bones[0].length = f32::INFINITY;
    for (skeleton, says) in [
        (twice, "two bones"),
        (lost, "isn't there"),
        (looped, "below itself"),
        (badly_named, "can't use"),
        (far, "too far"),
    ] {
        let text = write(&skeleton);
        let why = read(&text).map(|_| ()).unwrap_err().0;
        assert!(why.contains(says), "{why}");
    }
    assert!(read("format = 99\n").unwrap_err().0.contains("newer"));
    assert!(read("this isn't toml [").unwrap_err().0.contains("damaged"));
}

#[test]
fn new_names_are_free() {
    let skeleton = soldier();
    assert_eq!(skeleton.free_name("Leg"), "Leg");
    assert_eq!(skeleton.free_name("Arm"), "Arm2");
}

#[test]
fn any_text_is_read_or_refused_without_crashing() {
    for text in [
        "",
        "format = 1\n[[bone]]\nname = \"A\"\nparent = \"A\"\n",
        "[[bone]]\nname = 3",
    ] {
        let _ = read(text);
    }
}
