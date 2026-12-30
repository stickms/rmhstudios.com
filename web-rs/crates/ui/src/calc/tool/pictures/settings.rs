//! The settings for every kind of output, and times as people write them (`settings.ts`). The stored copy is the same
//! JSON React wrote, read back a field at a time.

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub quality: String,
    /// The short side's most pixels; 0 keeps the size.
    pub resolution: f64,
    pub codec: String,
    pub crf: Option<f64>,
    pub speed: String,
    pub fps: f64,
    pub remove_audio: bool,
    pub remove_hdr: bool,
    pub audio_bitrate: f64,
    pub strip_metadata: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    pub quality: String,
    pub bitrate: Option<f64>,
    pub sample_rate: f64,
    pub channels: String,
    pub bit_depth: f64,
    pub normalize: bool,
    pub strip_metadata: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    pub fps: f64,
    pub width: f64,
    #[serde(rename = "loop")]
    pub loops: bool,
    pub colors: f64,
    pub dither: String,
    pub quality: f64,
    pub seconds_per_image: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frames {
    pub fps: f64,
    pub width: f64,
    pub max_frames: f64,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub quality: f64,
    pub max_side: f64,
    pub width: f64,
    pub height: f64,
    pub background: String,
    pub ico_sizes: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    pub indent: u8,
    pub csv_delimiter: String,
    pub csv_header: bool,
    pub csv_infer: bool,
    pub csv_guard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Settings {
    pub video: Video,
    pub audio: Audio,
    pub animation: Animation,
    pub frames: Frames,
    pub image: Image,
    pub data: Data,
}

pub const QUALITIES: &[&str] = &["small", "balanced", "high"];
pub const VIDEO_CODECS: &[&str] = &["auto", "h264", "vp8", "copy"];
pub const SPEEDS: &[&str] = &["fastest", "fast", "medium", "slow"];
pub const RESOLUTIONS: &[f64] = &[0.0, 2160.0, 1440.0, 1080.0, 720.0, 480.0, 360.0];
pub const SAMPLE_RATES: &[f64] = &[0.0, 22050.0, 44100.0, 48000.0];
pub const AUDIO_BITRATES: &[f64] = &[64.0, 96.0, 128.0, 160.0, 192.0, 256.0, 320.0];
pub const GIF_FPS: &[f64] = &[8.0, 10.0, 12.0, 15.0, 20.0, 24.0, 30.0];
pub const GIF_WIDTHS: &[f64] = &[240.0, 320.0, 480.0, 640.0, 800.0, 0.0];
pub const FRAME_RATES: &[f64] = &[0.0, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 24.0];
pub const IMAGE_SIDES: &[f64] = &[0.0, 4096.0, 2560.0, 1920.0, 1280.0, 1024.0, 512.0];
pub const ICO_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];
const DITHERS: &[&str] = &["sierra2_4a", "floyd_steinberg", "bayer", "none"];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            video: Video {
                quality: "balanced".into(),
                resolution: 0.0,
                codec: "auto".into(),
                crf: None,
                speed: "fast".into(),
                fps: 0.0,
                remove_audio: false,
                remove_hdr: true,
                audio_bitrate: 128.0,
                strip_metadata: true,
            },
            audio: Audio {
                quality: "balanced".into(),
                bitrate: None,
                sample_rate: 0.0,
                channels: "original".into(),
                bit_depth: 16.0,
                normalize: false,
                strip_metadata: false,
            },
            animation: Animation {
                fps: 12.0,
                width: 480.0,
                loops: true,
                colors: 256.0,
                dither: "sierra2_4a".into(),
                quality: 75.0,
                seconds_per_image: 0.5,
            },
            frames: Frames { fps: 1.0, width: 0.0, max_frames: 500.0, at: 0.0 },
            image: Image {
                quality: 85.0,
                max_side: 0.0,
                width: 0.0,
                height: 0.0,
                background: "#ffffff".into(),
                ico_sizes: vec![16, 32, 48, 256],
            },
            data: Data {
                indent: 2,
                csv_delimiter: ",".into(),
                csv_header: true,
                csv_infer: true,
                csv_guard: true,
            },
        }
    }
}

fn text(value: &Value, allowed: &[&str], into: &mut String) {
    if let Some(v) = value.as_str().filter(|v| allowed.contains(v)) {
        *into = v.to_owned();
    }
}

fn one_of(value: &Value, allowed: &[f64], into: &mut f64) {
    if let Some(v) = value.as_f64().filter(|v| allowed.contains(v)) {
        *into = v;
    }
}

fn within(value: &Value, min: f64, max: f64) -> Option<f64> {
    value.as_f64().filter(|v| v.is_finite() && *v >= min && *v <= max)
}

fn num(value: &Value, min: f64, max: f64, into: &mut f64) {
    if let Some(v) = within(value, min, max) {
        *into = v;
    }
}

fn flag(value: &Value, into: &mut bool) {
    if let Some(v) = value.as_bool() {
        *into = v;
    }
}

fn colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A stored copy of the settings, each field kept only when it is valid; anything else is its default.
pub fn parse(stored: &str) -> Settings {
    let raw: Value = serde_json::from_str(stored).unwrap_or_default();
    let mut s = Settings::default();
    let (v, a, n, f, i, d) =
        (&raw["video"], &raw["audio"], &raw["animation"], &raw["frames"], &raw["image"], &raw["data"]);
    text(&v["quality"], QUALITIES, &mut s.video.quality);
    one_of(&v["resolution"], RESOLUTIONS, &mut s.video.resolution);
    text(&v["codec"], VIDEO_CODECS, &mut s.video.codec);
    s.video.crf = within(&v["crf"], 0.0, 63.0);
    text(&v["speed"], SPEEDS, &mut s.video.speed);
    num(&v["fps"], 0.0, 120.0, &mut s.video.fps);
    flag(&v["removeAudio"], &mut s.video.remove_audio);
    flag(&v["removeHdr"], &mut s.video.remove_hdr);
    one_of(&v["audioBitrate"], AUDIO_BITRATES, &mut s.video.audio_bitrate);
    flag(&v["stripMetadata"], &mut s.video.strip_metadata);
    text(&a["quality"], QUALITIES, &mut s.audio.quality);
    s.audio.bitrate = a["bitrate"].as_f64().filter(|b| AUDIO_BITRATES.contains(b));
    one_of(&a["sampleRate"], SAMPLE_RATES, &mut s.audio.sample_rate);
    text(&a["channels"], &["original", "mono", "stereo"], &mut s.audio.channels);
    one_of(&a["bitDepth"], &[16.0, 24.0], &mut s.audio.bit_depth);
    flag(&a["normalize"], &mut s.audio.normalize);
    flag(&a["stripMetadata"], &mut s.audio.strip_metadata);
    one_of(&n["fps"], GIF_FPS, &mut s.animation.fps);
    one_of(&n["width"], GIF_WIDTHS, &mut s.animation.width);
    flag(&n["loop"], &mut s.animation.loops);
    num(&n["colors"], 2.0, 256.0, &mut s.animation.colors);
    text(&n["dither"], DITHERS, &mut s.animation.dither);
    num(&n["quality"], 1.0, 100.0, &mut s.animation.quality);
    num(&n["secondsPerImage"], 0.05, 10.0, &mut s.animation.seconds_per_image);
    one_of(&f["fps"], FRAME_RATES, &mut s.frames.fps);
    one_of(&f["width"], GIF_WIDTHS, &mut s.frames.width);
    num(&f["maxFrames"], 1.0, 5000.0, &mut s.frames.max_frames);
    num(&f["at"], 0.0, 86400.0, &mut s.frames.at);
    num(&i["quality"], 1.0, 100.0, &mut s.image.quality);
    one_of(&i["maxSide"], IMAGE_SIDES, &mut s.image.max_side);
    num(&i["width"], 0.0, 16384.0, &mut s.image.width);
    num(&i["height"], 0.0, 16384.0, &mut s.image.height);
    if let Some(back) = i["background"].as_str().filter(|b| colour(b)) {
        s.image.background = back.to_owned();
    }
    let mut sizes: Vec<u32> = i["icoSizes"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_u64)
                .filter_map(|n| u32::try_from(n).ok())
                .filter(|n| ICO_SIZES.contains(n))
                .collect()
        })
        .unwrap_or_default();
    sizes.sort_unstable();
    sizes.dedup();
    if !sizes.is_empty() {
        s.image.ico_sizes = sizes;
    }
    if let Some(indent) = d["indent"].as_u64().filter(|n| matches!(n, 0 | 2 | 4)) {
        s.data.indent = indent as u8;
    }
    text(&d["csvDelimiter"], &[",", ";", "\t", "|"], &mut s.data.csv_delimiter);
    flag(&d["csvHeader"], &mut s.data.csv_header);
    flag(&d["csvInfer"], &mut s.data.csv_infer);
    flag(&d["csvGuard"], &mut s.data.csv_guard);
    s
}

pub fn write(settings: &Settings) -> String {
    serde_json::to_string(settings).unwrap_or_default()
}

/// A time typed by a person as seconds: `90`, `1:30`, `01:02:03.5`. None for an empty field; NaN for one that is not
/// a time, so the field can say so.
pub fn parse_time(text: &str) -> Option<f64> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = s.split(':').collect();
    let n = parts.len();
    let ok = n <= 3
        && parts.iter().enumerate().all(|(i, part)| {
            let (whole, fraction) =
                if i + 1 == n { part.split_once('.').map_or((*part, None), |(a, b)| (a, Some(b))) } else { (*part, None) };
            digits(whole) && fraction.is_none_or(digits) && (i == 0 || whole.len() <= 2)
        });
    if !ok {
        return Some(f64::NAN);
    }
    Some(parts.iter().fold(0.0, |total, part| total * 60.0 + part.parse::<f64>().unwrap_or(f64::NAN)))
}

/// Seconds as `m:ss` or `h:mm:ss`.
pub fn clock(seconds: f64) -> String {
    let s = (seconds + 0.5).floor().max(0.0) as u64;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

/// Seconds as a clip's field shows them: `m:ss.s`, or empty for "the file's own".
pub fn field_time(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds else { return String::new() };
    let whole = seconds.floor();
    let tenth = ((seconds - whole) * 10.0 + 0.5).floor();
    if tenth >= 10.0 {
        clock(whole + 1.0)
    } else if tenth > 0.0 {
        format!("{}.{tenth}", clock(whole))
    } else {
        clock(whole)
    }
}
