//! The public Deezer preview MP3s start with an ID3v2.4 tag whose declared size
//! is zero. rodio 0.21's Symphonia decoder rejects that header with
//! "out of bounds", so strip the tag (metadata only) before decoding.

/// Remove a leading ID3v2 tag, returning the audio bytes.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn strip_id3(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.len() < 10 || &bytes[..3] != b"ID3" {
        return bytes;
    }

    // Synchsafe 28-bit size, excluding the 10-byte header.
    let size = ((bytes[6] as usize & 0x7f) << 21)
        | ((bytes[7] as usize & 0x7f) << 14)
        | ((bytes[8] as usize & 0x7f) << 7)
        | (bytes[9] as usize & 0x7f);
    let footer = if bytes[5] & 0x10 != 0 { 10 } else { 0 };
    let total = 10 + size + footer;

    if total < bytes.len() {
        bytes.drain(..total);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::strip_id3;

    fn tag(size: usize, flags: u8) -> Vec<u8> {
        let mut header = b"ID3\x04\x00".to_vec();
        header.push(flags);
        header.extend_from_slice(&[
            ((size >> 21) & 0x7f) as u8,
            ((size >> 14) & 0x7f) as u8,
            ((size >> 7) & 0x7f) as u8,
            (size & 0x7f) as u8,
        ]);
        header
    }

    #[test]
    fn strips_zero_length_tag() {
        let mut data = tag(0, 0);
        data.extend_from_slice(b"\xff\xfb\x90\x64audio");
        assert_eq!(strip_id3(data).as_slice(), b"\xff\xfb\x90\x64audio");
    }

    #[test]
    fn strips_sized_tag() {
        let mut data = tag(3, 0);
        data.extend_from_slice(b"tag");
        data.extend_from_slice(b"\xff\xfb\x90\x64audio");
        assert_eq!(strip_id3(data).as_slice(), b"\xff\xfb\x90\x64audio");
    }

    #[test]
    fn strips_footer_too() {
        let mut data = tag(3, 0x10);
        data.extend_from_slice(b"tag");
        data.extend_from_slice(b"footer1234"); // 10 bytes
        data.extend_from_slice(b"\xff\xfb\x90\x64audio");
        assert_eq!(strip_id3(data).as_slice(), b"\xff\xfb\x90\x64audio");
    }

    #[test]
    fn leaves_plain_audio_alone() {
        let data = b"\xff\xfb\x90\x64audio".to_vec();
        assert_eq!(strip_id3(data.clone()), data);
    }

    #[test]
    fn leaves_truncated_tag_alone() {
        let data = tag(0, 0);
        assert_eq!(strip_id3(data.clone()), data);
    }
}
