//! Eligibility checks for reusing an unchanged JPEG in an export.

/// Only accept a single baseline JFIF scan with three eight-bit color components.
/// Extra metadata, thumbnails and bytes after the end marker require a new encoding.
pub(super) fn reusable(bytes: &[u8]) -> bool {
    let Some(mut data) = bytes.strip_prefix(&[0xff, 0xd8]) else {
        return false;
    };
    let mut jfif = false;
    let mut baseline = false;
    while let [0xff, marker, hi, lo, rest @ ..] = data {
        let length = usize::from(u16::from_be_bytes([*hi, *lo]));
        let Some((segment, next)) = length.checked_sub(2).and_then(|n| rest.split_at_checked(n))
        else {
            return false;
        };
        match marker {
            0xe0 if !jfif
                && segment.len() == 14
                && segment.starts_with(b"JFIF\0")
                && segment.ends_with(&[0, 0]) =>
            {
                jfif = true
            }
            0xc0 if !baseline && segment.len() == 15 && segment[0] == 8 && segment[5] == 3 => {
                baseline = true
            }
            0xdb | 0xc4 | 0xdd => {}
            0xda if jfif && baseline && segment.len() == 10 && segment[0] == 3 => {
                let Some(scan) = next.strip_suffix(&[0xff, 0xd9]) else {
                    return false;
                };
                return !scan.is_empty()
                    && !scan.ends_with(&[0xff])
                    && scan
                        .windows(2)
                        .all(|pair| pair[0] != 0xff || matches!(pair[1], 0 | 0xd0..=0xd7));
            }
            _ => return false,
        }
        data = next;
    }
    false
}
