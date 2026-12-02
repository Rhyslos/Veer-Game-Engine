use super::*;
use proptest::prelude::*;

/// A PNG of `w` by `h` pixels, all one colour.
fn png(w: u32, h: u32) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 100, 50, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn a_picture_is_read_whole() {
    let picture = read_picture_bytes(&png(16, 24)).unwrap();
    assert_eq!((picture.width(), picture.height()), (16, 24));
    assert_eq!(picture.get_pixel(3, 3).0, [200, 100, 50, 255]);
}

#[test]
fn what_isn_t_a_picture_is_refused_saying_why() {
    assert_eq!(
        read_picture_bytes(b"not a picture"),
        Err("it isn't a PNG picture".to_string())
    );
    assert!(read_picture_bytes(&[]).is_err());
    let damaged = {
        let mut bytes = png(8, 8);
        let half = bytes.len() / 2;
        bytes.truncate(half);
        bytes
    };
    assert!(read_picture_bytes(&damaged).is_err());
}

#[test]
fn a_picture_too_big_a_side_is_refused_before_it_s_read() {
    // A real header claiming 9000 pixels across: refused by its size alone.
    let mut bytes = png(1, 1);
    // The IHDR chunk's width sits at bytes 16 to 19.
    bytes[16..20].copy_from_slice(&9000u32.to_be_bytes());
    // And the chunk's checksum, over its type and data, put right.
    let sum = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&sum.to_be_bytes());
    let why = read_picture_bytes(&bytes).unwrap_err();
    assert!(why.contains("9000 by 1"), "{why}");
}

/// The checksum PNG chunks carry.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn a_missing_file_says_why() {
    assert!(read_picture(std::path::Path::new("/no/such/picture.png")).is_err());
}

proptest! {
    #[test]
    fn any_bytes_read_as_a_picture_or_say_why(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        let _ = read_picture_bytes(&bytes);
    }

    #[test]
    fn a_damaged_real_picture_never_crashes(at in 0usize..200, value: u8) {
        let mut bytes = png(4, 4);
        let at = at % bytes.len();
        bytes[at] = value;
        let _ = read_picture_bytes(&bytes);
    }
}
