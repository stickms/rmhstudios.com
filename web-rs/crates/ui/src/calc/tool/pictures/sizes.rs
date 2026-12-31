//! Fitting a file under a size (`size-target.ts`) and sizes as they are written (`image-resize.ts`).

use super::formats::{Kind, extension_of};
use super::settings::Animation;

/// The share of a file the container and its index take.
const OVERHEAD: f64 = 0.04;
pub const MIN_VIDEO_KBPS: f64 = 40.0;
pub const MIN_AUDIO_KBPS: f64 = 16.0;
pub const MAX_FIT_ATTEMPTS: u32 = 4;
/// Sizes offered as presets, in MB of 1,000,000 bytes.
pub const PRESETS_MB: &[u32] = &[1, 5, 8, 10, 25, 50, 100];

pub fn budget_kbps(bytes: f64, seconds: f64) -> f64 {
    if !(seconds > 0.0 && bytes > 0.0) {
        return 0.0;
    }
    (bytes * 8.0) / 1000.0 / seconds * (1.0 - OVERHEAD)
}

/// Video and sound bitrates that fit `bytes` over `seconds`; None when the picture would be mush.
pub fn fit_video(bytes: f64, seconds: f64, audio_kbps: f64, has_audio: bool) -> Option<(f64, f64)> {
    let total = budget_kbps(bytes, seconds);
    let audio = if has_audio { audio_kbps.min(total / 6.0).max(24.0) } else { 0.0 };
    let video = total - audio;
    (video >= MIN_VIDEO_KBPS).then(|| (video.floor(), audio.floor()))
}

pub fn fit_audio(bytes: f64, seconds: f64, max: f64) -> Option<f64> {
    let kbps = budget_kbps(bytes, seconds);
    (kbps >= MIN_AUDIO_KBPS).then(|| kbps.min(max).floor())
}

/// How much to scale the bitrates after an attempt came out at `actual` against a `target`.
pub fn retry_factor(actual: f64, target: f64) -> f64 {
    (target / actual * 0.92).min(0.95)
}

/// The GIF and animated WebP ladder: narrower, slower, fewer colours.
pub fn animation_step(base: &Animation, source_width: f64, attempt: u32) -> Animation {
    let mut out = base.clone();
    if attempt == 0 {
        return out;
    }
    let attempt_f = f64::from(attempt);
    let start = if base.width > 0.0 {
        base.width.min(if source_width > 0.0 { source_width } else { base.width })
    } else if source_width > 0.0 {
        source_width
    } else {
        480.0
    };
    out.width = ((start * 0.75_f64.powf(attempt_f) / 2.0).round() * 2.0).max(96.0);
    out.fps = (base.fps * 0.85_f64.powf(attempt_f)).round().max(5.0);
    out.colors = (base.colors / 2.0_f64.powf((attempt_f - 1.0).max(0.0))).round().max(32.0);
    out.quality = (base.quality - 15.0 * attempt_f).max(20.0);
    out
}

/// The format a file stays in when only its size or length changes; None when it has no target of its own.
pub fn same_format_target(kind: Kind, name: &str) -> Option<&'static str> {
    let id = match extension_of(name).as_str() {
        "mp4" | "m4v" => "mp4",
        "mov" | "qt" => "mov",
        "webm" => "webm",
        "mkv" => "mkv",
        "avi" => "avi",
        "gif" => "gif",
        "mp3" => "mp3",
        "m4a" | "aac" => "m4a",
        "wav" => "wav",
        "ogg" | "oga" => "ogg",
        "opus" => "opus",
        "flac" => "flac",
        "png" => "png",
        "jpg" | "jpeg" | "jfif" => "jpg",
        "webp" => "webp",
        "avif" => "avif",
        "bmp" => "bmp",
        _ => return None,
    };
    (kind != Kind::Animation || id == "gif").then_some(id)
}

/// The format the compressor writes: its own when that can be made smaller, else the nearest that can.
pub fn compress_target(kind: Kind, name: &str) -> &'static str {
    let same = same_format_target(kind, name);
    let keep = |list: &[&str], other: &'static str| same.filter(|s| list.contains(s)).unwrap_or(other);
    match kind {
        Kind::Video => keep(&["webm", "mov", "mkv", "mp4"], "mp4"),
        Kind::Animation => "gif",
        Kind::Audio => keep(&["mp3", "m4a", "ogg", "opus"], "mp3"),
        Kind::Image => keep(&["jpg", "webp", "avif", "png"], "jpg"),
        Kind::Data => "json",
    }
}

/// "8", "8 MB", "750kb", "1.5 GB" as bytes; None when it is not a size. Bare numbers are megabytes.
pub fn parse_size(text: &str) -> Option<f64> {
    let s = text.trim().to_ascii_lowercase();
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (number, unit) = (&s[..end], s[end..].trim_start());
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let ok = number.split_once('.').map_or_else(|| digits(number), |(a, b)| digits(a) && digits(b));
    if !ok {
        return None;
    }
    let mult = match unit {
        "b" => 1.0,
        "kb" | "k" => 1e3,
        "" | "mb" | "m" => 1e6,
        "gb" | "g" => 1e9,
        _ => return None,
    };
    let bytes = (number.parse::<f64>().ok()? * mult).round();
    (bytes > 0.0).then_some(bytes)
}

/// `1.4 MB`, `812 KB`, `96 B`.
pub fn format_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        format!("{bytes} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{} KB", (bytes / 1024.0).round())
    } else {
        format!("{:.1} MB", bytes / 1024.0 / 1024.0)
    }
}
