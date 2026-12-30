//! What a dropped file is, what it can become and what it is offered first (`formats.ts`).

/// What a file is, as the converter treats it. `Animation` is a GIF: moving pictures with no sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Video,
    Audio,
    Animation,
    Image,
    Data,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Video => "video",
            Kind::Audio => "audio",
            Kind::Animation => "animation",
            Kind::Image => "image",
            Kind::Data => "data",
        }
    }
}

/// What a conversion makes, which decides the settings that apply to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    Video,
    Audio,
    Animation,
    Frames,
    Image,
    Data,
}

impl Output {
    pub fn name(self) -> &'static str {
        match self {
            Output::Video => "video",
            Output::Audio => "audio",
            Output::Animation => "animation",
            Output::Frames => "frames",
            Output::Image => "image",
            Output::Data => "data",
        }
    }
}

#[derive(Debug)]
pub struct Target {
    pub id: &'static str,
    /// The format's own name, which is not translated.
    pub label: &'static str,
    pub output: Output,
    pub ext: &'static str,
    pub mime: &'static str,
}

const fn t(
    id: &'static str,
    label: &'static str,
    output: Output,
    ext: &'static str,
    mime: &'static str,
) -> Target {
    Target { id, label, output, ext, mime }
}

pub const TARGETS: [Target; 28] = [
    t("mp4", "MP4", Output::Video, "mp4", "video/mp4"),
    t("webm", "WebM", Output::Video, "webm", "video/webm"),
    t("mov", "MOV", Output::Video, "mov", "video/quicktime"),
    t("mkv", "MKV", Output::Video, "mkv", "video/x-matroska"),
    t("avi", "AVI", Output::Video, "avi", "video/x-msvideo"),
    t("gif", "GIF", Output::Animation, "gif", "image/gif"),
    t("webp-anim", "WebP", Output::Animation, "webp", "image/webp"),
    t("apng", "APNG", Output::Animation, "png", "image/apng"),
    t("mp3", "MP3", Output::Audio, "mp3", "audio/mpeg"),
    t("m4a", "M4A (AAC)", Output::Audio, "m4a", "audio/mp4"),
    t("wav", "WAV", Output::Audio, "wav", "audio/wav"),
    t("ogg", "OGG (Vorbis)", Output::Audio, "ogg", "audio/ogg"),
    t("opus", "Opus", Output::Audio, "opus", "audio/ogg"),
    t("flac", "FLAC", Output::Audio, "flac", "audio/flac"),
    t("frames-png", "PNG", Output::Frames, "zip", "application/zip"),
    t("frames-jpg", "JPEG", Output::Frames, "zip", "application/zip"),
    t("frame", "PNG", Output::Image, "png", "image/png"),
    t("png", "PNG", Output::Image, "png", "image/png"),
    t("jpg", "JPEG", Output::Image, "jpg", "image/jpeg"),
    t("webp", "WebP", Output::Image, "webp", "image/webp"),
    t("avif", "AVIF", Output::Image, "avif", "image/avif"),
    t("bmp", "BMP", Output::Image, "bmp", "image/bmp"),
    t("ico", "ICO", Output::Image, "ico", "image/x-icon"),
    t("gif-still", "GIF", Output::Image, "gif", "image/gif"),
    t("json", "JSON", Output::Data, "json", "application/json"),
    t("yaml", "YAML", Output::Data, "yaml", "application/yaml"),
    t("toml", "TOML", Output::Data, "toml", "application/toml"),
    t("csv", "CSV", Output::Data, "csv", "text/csv"),
];

/// The target `id`; MP4 for an id that is none of them, which only a stored choice could be.
pub fn target(id: &str) -> &'static Target {
    find(id).unwrap_or(&TARGETS[0])
}

pub fn find(id: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.id == id)
}

/// The lower-case extension of a file name, without the dot; empty when it has none.
pub fn extension_of(name: &str) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => name[dot + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// The name without its last extension.
pub fn stem_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot + 1 < name.len() && !name[dot + 1..].contains(['/', '\\']) => &name[..dot],
        _ => name,
    }
}

fn kind_of_ext(ext: &str) -> Option<Kind> {
    let has = |list: &str| list.split(' ').any(|e| e == ext);
    if has("mp4 m4v mov qt webm mkv avi wmv flv mpeg mpg mpe ts mts m2ts 3gp 3g2 ogv vob f4v asf") {
        Some(Kind::Video)
    } else if has("mp3 wav wave ogg oga opus flac m4a m4b aac wma aif aiff aifc amr weba caf ac3 mka au snd") {
        Some(Kind::Audio)
    } else if ext == "gif" {
        Some(Kind::Animation)
    } else if has("png apng jpg jpeg jfif pjpeg webp avif bmp dib ico cur svg tif tiff heic heif") {
        Some(Kind::Image)
    } else if has("json yaml yml toml csv tsv") {
        Some(Kind::Data)
    } else {
        None
    }
}

/// What a file is, from its extension and then its MIME type; None when the converter cannot take it.
pub fn detect_kind(name: &str, mime: &str) -> Option<Kind> {
    if let Some(kind) = kind_of_ext(&extension_of(name)) {
        return Some(kind);
    }
    if mime == "image/gif" {
        Some(Kind::Animation)
    } else if mime.starts_with("video/") {
        Some(Kind::Video)
    } else if mime.starts_with("audio/") {
        Some(Kind::Audio)
    } else if mime.starts_with("image/") {
        Some(Kind::Image)
    } else if mime == "application/json" || mime == "text/csv" || mime.ends_with("yaml") || mime.ends_with("toml") {
        Some(Kind::Data)
    } else {
        None
    }
}

pub const VIDEO: &[&str] = &["mp4", "webm", "mov", "mkv", "avi"];
pub const ANIMATION: &[&str] = &["gif", "webp-anim", "apng"];
pub const AUDIO: &[&str] = &["mp3", "m4a", "wav", "ogg", "opus", "flac"];
pub const FRAMES: &[&str] = &["frames-png", "frames-jpg"];
pub const IMAGE: &[&str] = &["png", "jpg", "webp", "avif", "bmp", "ico", "gif-still"];
pub const DATA: &[&str] = &["json", "yaml", "toml", "csv"];

/// Everything a file of `kind` can become, grouped for the list; each group's word is `fc-group-<key>`.
pub fn target_groups(kind: Kind) -> &'static [(&'static str, &'static [&'static str])] {
    match kind {
        Kind::Video => &[
            ("video", VIDEO),
            ("animation", ANIMATION),
            ("audio-only", AUDIO),
            ("frames", FRAMES),
            ("frame", &["frame"]),
        ],
        Kind::Animation => &[("video", VIDEO), ("animation", ANIMATION), ("frames", FRAMES), ("frame", &["frame"])],
        Kind::Audio => &[("audio", AUDIO)],
        Kind::Image => &[("image", IMAGE)],
        Kind::Data => &[("data", DATA)],
    }
}

pub fn targets_for(kind: Kind) -> Vec<&'static str> {
    target_groups(kind).iter().flat_map(|(_, targets)| targets.iter().copied()).collect()
}

/// The target a file of this format would be converted to without changing anything, if any.
fn same_format(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "mp4" | "m4v" => "mp4",
        "webm" => "webm",
        "mov" | "qt" => "mov",
        "mkv" => "mkv",
        "avi" => "avi",
        "gif" => "gif",
        "mp3" => "mp3",
        "m4a" => "m4a",
        "wav" | "wave" => "wav",
        "ogg" | "oga" => "ogg",
        "opus" => "opus",
        "flac" => "flac",
        "png" => "png",
        "jpg" | "jpeg" | "jfif" => "jpg",
        "webp" => "webp",
        "avif" => "avif",
        "bmp" => "bmp",
        "ico" => "ico",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "csv" => "csv",
        _ => return None,
    })
}

/// The target a new file starts on: the last choice for its kind when that changes the format, else the first
/// preferred format it is not already. Photos from a phone go to JPEG.
pub fn default_target(kind: Kind, name: &str, remembered: Option<&str>) -> &'static str {
    let ext = extension_of(name);
    let same = same_format(&ext);
    let allowed = targets_for(kind);
    if let Some(id) = remembered
        && Some(id) != same
        && let Some(id) = allowed.iter().find(|a| **a == id)
    {
        return id;
    }
    if kind == Kind::Image && matches!(ext.as_str(), "heic" | "heif" | "avif" | "tif" | "tiff") {
        return "jpg";
    }
    let preference: [&str; 2] = match kind {
        Kind::Video => ["mp4", "webm"],
        Kind::Animation => ["mp4", "webp-anim"],
        Kind::Audio => ["mp3", "m4a"],
        Kind::Image => ["png", "jpg"],
        Kind::Data => ["json", "yaml"],
    };
    preference.into_iter().find(|id| Some(*id) != same).unwrap_or(preference[0])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Ffmpeg,
    Canvas,
    Data,
}

/// Whether a job needs ffmpeg. Pictures use the browser's canvas, except a still GIF.
pub fn engine_for(kind: Kind, target: &str) -> Engine {
    match kind {
        Kind::Data => Engine::Data,
        Kind::Image if target != "gif-still" => Engine::Canvas,
        _ => Engine::Ffmpeg,
    }
}

/// The downloaded file's name: the old stem and the new extension, marked when the extension did not change.
pub fn output_file_name(input: &str, id: &str) -> String {
    let to = target(id);
    let stem = match stem_of(input) {
        "" => "file",
        stem => stem,
    };
    if to.output == Output::Frames {
        return format!("{stem}-frames.zip");
    }
    if id == "frame" {
        return format!("{stem}-frame.png");
    }
    let name = format!("{stem}.{}", to.ext);
    if name.to_lowercase() == input.to_lowercase() { format!("{stem}-converted.{}", to.ext) } else { name }
}

/// Above this the browser may run out of memory.
pub const LARGE_FILE_BYTES: f64 = 1024.0 * 1024.0 * 1024.0;
/// The largest data file converted: 20 MB.
pub const MAX_DATA_BYTES: f64 = 20.0 * 1024.0 * 1024.0;
