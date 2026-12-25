//! Checks that a picture is a JPEG without metadata. It reads the structure and does not decode the picture.

/// Width and height, or `None` when it is not a complete JPEG or holds anything besides the picture.
/// Only the parts that describe the picture itself are accepted, so a location cannot hide in a comment, in
/// XMP or in a second picture after the first.
pub fn plain_size(bytes: &[u8]) -> Option<(i32, i32)> {
    let mut rest = bytes.strip_prefix(&[0xFF, 0xD8])?;
    let mut size = None;
    loop {
        let (marker, after) = next_marker(rest)?;
        if marker == 0xD9 {
            return size.filter(|_| after.is_empty());
        }
        let length = usize::from(u16::from_be_bytes([*after.first()?, *after.get(1)?]));
        let body = after.get(2..length)?;
        rest = after.get(length..)?;
        match marker {
            0xC0..=0xC2 => size = Some(frame_size(body)?),
            // Tables and the restart interval.
            0xC4 | 0xDB | 0xDD => {}
            0xE0 if body.starts_with(b"JFIF\0") => {}
            0xE2 if body.starts_with(b"ICC_PROFILE\0") => {}
            0xEE if body.starts_with(b"Adobe") => {}
            0xDA => rest = after_scan(rest)?,
            _ => return None,
        }
    }
}

fn next_marker(bytes: &[u8]) -> Option<(u8, &[u8])> {
    // Any number of 0xFF bytes may come before a marker.
    let start = bytes.iter().position(|b| *b != 0xFF).filter(|n| *n > 0)?;
    Some((bytes[start], &bytes[start + 1..]))
}

fn frame_size(body: &[u8]) -> Option<(i32, i32)> {
    let height = u16::from_be_bytes([*body.get(1)?, *body.get(2)?]);
    let width = u16::from_be_bytes([*body.get(3)?, *body.get(4)?]);
    (width > 0 && height > 0).then(|| (i32::from(width), i32::from(height)))
}

/// Skips compressed data up to the next marker. `FF 00` is data and `FF D0` to `FF D7` are restarts.
fn after_scan(bytes: &[u8]) -> Option<&[u8]> {
    let end =
        bytes.windows(2).position(|pair| pair[0] == 0xFF && !matches!(pair[1], 0x00 | 0xFF | 0xD0..=0xD7))?;
    bytes.get(end..)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let length = u16::try_from(body.len() + 2).unwrap().to_be_bytes();
        [&[0xFF, marker], &length[..], body].concat()
    }

    fn picture(extra: &[u8]) -> Vec<u8> {
        [
            &[0xFF, 0xD8][..],
            &segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"),
            extra,
            &segment(0xC0, &[8, 0, 30, 0, 40, 1, 1, 0x11, 0]),
            &segment(0xDA, &[1, 1, 0, 0, 63, 0]),
            &[1, 2, 0xFF, 0x00, 3, 0xFF, 0xD0, 4, 0xFF, 0xD9],
        ]
        .concat()
    }

    #[test]
    fn a_plain_picture_has_a_size() {
        assert_eq!(plain_size(&picture(&[])), Some((40, 30)));
        assert_eq!(plain_size(&picture(&segment(0xE2, b"ICC_PROFILE\0\x01\x01profile"))), Some((40, 30)));
    }

    #[test]
    fn metadata_is_refused() {
        for (marker, body) in [
            (0xE1, &b"Exif\0\0invented place"[..]),
            (0xE1, b"http://ns.adobe.com/xap/1.0/\0<x/>"),
            (0xE2, b"MPF\0"),
            (0xED, b"Photoshop 3.0\0"),
            (0xFE, b"a comment"),
        ] {
            assert_eq!(plain_size(&picture(&segment(marker, body))), None, "{marker:x}");
        }
    }

    #[test]
    fn a_second_picture_or_a_part_is_refused() {
        let plain = picture(&[]);
        assert_eq!(plain_size(&[&plain[..], &plain].concat()), None);
        for end in 0..plain.len() {
            assert_eq!(plain_size(&plain[..end]), None, "{end}");
        }
        assert_eq!(plain_size(b"\x89PNG\r\n\x1a\n"), None);
    }
}
