//! What a file really is, by its first bytes (`features/slice-it/engine/upload-validation.ts`,
//! `lib/media/ingest.server.ts`, `lib/profile/audio-sniff.ts`). **What the sender says it is counts for nothing.**

/// `image/png`, `image/jpeg`, `image/webp`, `image/gif`, and the two that are sniffed to be refused.
pub fn image_type(data: &[u8]) -> Option<&'static str> {
    if data.len() >= 8 && data.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some("image/png");
    }
    if data.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        if data[8..].starts_with(b"avi") {
            return Some("image/avif");
        }
        if data[8..].starts_with(b"hei") || data[8..].starts_with(b"mif") {
            return Some("image/heic");
        }
    }
    None
}

/// `detectImageExt`: `.png`, `.jpg`, `.webp` or `.gif`.
pub fn image_ext(data: &[u8]) -> Option<&'static str> {
    Some(match image_type(data)? {
        "image/png" => ".png",
        "image/jpeg" => ".jpg",
        "image/webp" => ".webp",
        "image/gif" => ".gif",
        _ => return None,
    })
}

/// `validateAudioBuffer`'s formats: MP3, WAV, OGG, FLAC.
pub fn is_audio_file(data: &[u8]) -> bool {
    data.starts_with(b"ID3")
        || (data.len() >= 2 && data[0] == 0xff && data[1] & 0xe0 == 0xe0)
        || (data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WAVE")
        || data.starts_with(b"OggS")
        || data.starts_with(b"fLaC")
}

/// `sniffAudioContainer`, of a recording: its content type and its extension.
pub fn audio_container(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.len() < 12 {
        return None;
    }
    if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return Some(("audio/webm", "webm"));
    }
    if data.starts_with(b"OggS") {
        return Some(("audio/ogg", "ogg"));
    }
    if &data[4..8] == b"ftyp" {
        return Some(("audio/mp4", "m4a"));
    }
    (data[0] == 0xff && data[1] & 0xf6 == 0xf0).then_some(("audio/aac", "aac"))
}
