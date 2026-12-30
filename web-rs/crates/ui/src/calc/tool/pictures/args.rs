//! The ffmpeg command for each conversion (`ffmpeg-args.ts`). A plan goes to the converter as it is written here.

use serde::Serialize;

use super::crop::{self, Crop};
use super::formats::{Kind, Output, target};
use super::hdr;
use super::settings::Settings;

#[derive(Serialize, Debug, PartialEq)]
pub struct Extra {
    pub name: String,
    pub text: String,
}

/// What the run leaves behind: one file, or a numbered sequence to be zipped.
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Leaves {
    File { name: String },
    Sequence { prefix: String, ext: String },
}

#[derive(Serialize, Debug)]
pub struct Plan {
    /// The names the input files are written under, in order.
    pub inputs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<Extra>,
    pub args: Vec<String>,
    pub output: Leaves,
    /// Seconds of the input the run covers when a trim fixes it.
    pub span: Option<f64>,
}

/// What one file asks for beyond the shared settings.
#[derive(Clone, Default)]
pub struct Job {
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// Cut without re-encoding.
    pub fast_cut: bool,
    pub video_kbps: Option<f64>,
    pub audio_kbps: Option<f64>,
    pub crop: Option<Crop>,
    pub remove_hdr: Option<hdr::Info>,
    /// The sound comes from the second input, not the picture's own file ([`soundtrack`]), through this filter.
    pub music: Option<Option<String>>,
}

/// A safe extension for the name the input is written under.
pub fn input_name(ext: &str) -> String {
    let safe = (1..=5).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    format!("input.{}", if safe { ext } else { "bin" })
}

fn secs(n: f64) -> String {
    ((n * 1000.0).round() / 1000.0).to_string()
}

macro_rules! push {
    ($list:expr, $($item:expr),+ $(,)?) => {{ $($list.push(String::from($item));)+ }};
}

fn x264_preset(speed: &str) -> &'static str {
    match speed {
        "fastest" => "ultrafast",
        "medium" => "medium",
        "slow" => "slow",
        _ => "veryfast",
    }
}

/// Realtime VP8 speeds are negative, which fixes the speed.
fn vpx_speed(speed: &str) -> [&'static str; 4] {
    match speed {
        "fastest" => ["-deadline", "realtime", "-cpu-used", "-12"],
        "medium" => ["-deadline", "good", "-cpu-used", "2"],
        "slow" => ["-deadline", "good", "-cpu-used", "0"],
        _ => ["-deadline", "realtime", "-cpu-used", "-5"],
    }
}

fn by_quality<T: Copy>(quality: &str, [small, balanced, high]: [T; 3]) -> T {
    match quality {
        "small" => small,
        "high" => high,
        _ => balanced,
    }
}

/// The video codec a container gets.
pub fn video_codec(target: &str, codec: &str) -> &'static str {
    if codec == "copy" {
        return "copy";
    }
    match target {
        "webm" => "vp8",
        "avi" => "mpeg4",
        "mkv" if codec == "vp8" => "vp8",
        _ => "h264",
    }
}

/// Whether a job draws new frames from the picture, and so can change its colours.
pub fn redraws_picture(id: &str, settings: &Settings, fast_cut: bool) -> bool {
    match target(id).output {
        Output::Audio | Output::Data => false,
        Output::Video => !(fast_cut || video_codec(id, &settings.video.codec) == "copy"),
        _ => true,
    }
}

fn scale_short_side(n: f64) -> String {
    format!("scale='if(gt(iw,ih),-2,min({n},iw))':'if(gt(iw,ih),min({n},ih),-2)'")
}

const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
const OPUS: [&str; 4] = ["-c:a", "libopus", "-vbr", "constrained"];
const OPUS_LAYOUTS: &str = "aformat=channel_layouts=mono|stereo|3.0|quad|5.0|5.1|6.1|7.1";

fn whole_kbps(kbps: Option<f64>, least: f64) -> Option<f64> {
    kbps.filter(|k| *k > 0.0).map(|k| k.round().max(least))
}

fn video_args(out: &mut Vec<String>, id: &str, settings: &Settings, keep_audio: bool, job: &Job) {
    let v = &settings.video;
    let codec = if job.fast_cut { "copy" } else { video_codec(id, &v.codec) };
    let audio_kbps = whole_kbps(job.audio_kbps, 0.0).unwrap_or(v.audio_bitrate);
    push!(out, "-map", "0:v:0");
    if job.music.is_some() {
        push!(out, "-map", "1:a:0");
    } else if keep_audio && !v.remove_audio {
        push!(out, "-map", "0:a:0?");
    }
    if codec == "copy" {
        push!(out, "-c", "copy", "-avoid_negative_ts", "make_zero");
    } else {
        let mut filters: Vec<String> = Vec::new();
        filters.extend(crop::filter(job.crop));
        if v.fps > 0.0 {
            filters.push(format!("fps={}", v.fps));
        }
        if v.resolution > 0.0 {
            filters.push(scale_short_side(v.resolution));
        }
        filters.push(EVEN.to_owned());
        if job.remove_hdr.is_some() {
            filters.extend(hdr::filters(true));
        }
        push!(out, "-vf", filters.join(","));
        let crf = |fallback: u8| v.crf.unwrap_or(f64::from(fallback)).to_string();
        // A size to fit sets an average bitrate with a ceiling, in place of constant quality.
        let rate = whole_kbps(job.video_kbps, 1.0).map(|k| {
            [
                "-b:v".to_owned(),
                format!("{k}k"),
                "-maxrate".into(),
                format!("{k}k"),
                "-bufsize".into(),
                format!("{}k", k * 2.0),
            ]
        });
        match codec {
            "h264" => {
                push!(out, "-c:v", "libx264", "-preset", x264_preset(&v.speed));
                match rate {
                    Some(rate) => out.extend(rate),
                    None => push!(out, "-crf", crf(by_quality(&v.quality, [28, 23, 18]))),
                }
            }
            "vp8" => {
                push!(out, "-c:v", "libvpx");
                match rate {
                    Some(rate) => out.extend(rate),
                    None => push!(
                        out,
                        "-b:v",
                        by_quality(&v.quality, ["1M", "3M", "8M"]),
                        "-crf",
                        crf(by_quality(&v.quality, [30, 15, 6]))
                    ),
                }
                out.extend(vpx_speed(&v.speed).map(String::from));
            }
            _ => {
                push!(out, "-c:v", "mpeg4");
                match rate {
                    Some(rate) => out.extend(rate.into_iter().take(2)),
                    None => push!(out, "-q:v", by_quality(&v.quality, ["8", "5", "2"])),
                }
            }
        }
        push!(out, "-pix_fmt", "yuv420p");
        let sound = job.music.clone().flatten();
        if !keep_audio || v.remove_audio {
            push!(out, "-an");
        } else if id == "webm" {
            out.extend(OPUS.map(String::from));
            let filters = sound.map_or_else(|| OPUS_LAYOUTS.to_owned(), |sound| format!("{sound},{OPUS_LAYOUTS}"));
            push!(out, "-b:a", format!("{audio_kbps}k"), "-ar", "48000", "-af", filters);
        } else {
            push!(out, "-c:a", if id == "avi" { "libmp3lame" } else { "aac" }, "-b:a", format!("{audio_kbps}k"));
            if let Some(sound) = sound {
                push!(out, "-af", sound);
            }
        }
    }
    if codec == "copy" && v.remove_audio {
        push!(out, "-an");
    }
    if id == "mp4" || id == "mov" {
        push!(out, "-movflags", "+faststart");
    }
    if v.strip_metadata {
        push!(out, "-map_metadata", "-1");
    }
}

fn audio_args(out: &mut Vec<String>, id: &str, settings: &Settings, job: &Job) {
    let a = &settings.audio;
    push!(out, "-vn", "-map", "0:a:0");
    if job.fast_cut {
        push!(out, "-c:a", "copy", "-avoid_negative_ts", "make_zero");
        if a.strip_metadata {
            push!(out, "-map_metadata", "-1");
        }
        return;
    }
    let fit = whole_kbps(job.audio_kbps, 8.0);
    let bitrate = |choices: [f64; 3]| format!("{}k", fit.or(a.bitrate).unwrap_or(by_quality(&a.quality, choices)));
    match id {
        "mp3" => push!(out, "-c:a", "libmp3lame", "-b:a", bitrate([96.0, 192.0, 320.0]), "-id3v2_version", "3"),
        "m4a" => push!(out, "-c:a", "aac", "-b:a", bitrate([96.0, 160.0, 256.0]), "-movflags", "+faststart"),
        "opus" => {
            out.extend(OPUS.map(String::from));
            push!(out, "-b:a", bitrate([48.0, 96.0, 160.0]));
        }
        "ogg" => {
            push!(out, "-c:a", "libvorbis");
            if fit.is_some() || a.bitrate.is_some() {
                push!(out, "-b:a", bitrate([0.0; 3]));
            } else {
                push!(out, "-q:a", by_quality(&a.quality, ["3", "5", "8"]));
            }
        }
        "wav" => push!(out, "-c:a", if a.bit_depth == 24.0 { "pcm_s24le" } else { "pcm_s16le" }),
        "flac" => {
            push!(out, "-c:a", "flac", "-sample_fmt", if a.bit_depth == 24.0 { "s32" } else { "s16" });
            push!(out, "-frame_size", "4096");
        }
        _ => {}
    }
    let mut filters: Vec<&str> = Vec::new();
    if a.normalize {
        filters.push("loudnorm=I=-16:TP=-1.5:LRA=11");
    }
    if id == "opus" {
        filters.push(OPUS_LAYOUTS);
    }
    if !filters.is_empty() {
        push!(out, "-af", filters.join(","));
    }
    // loudnorm works at 192 kHz, so it needs a rate after it. Opus takes 48 kHz only.
    let rate = if id == "opus" {
        48000.0
    } else if a.sample_rate > 0.0 {
        a.sample_rate
    } else if a.normalize {
        48000.0
    } else {
        0.0
    };
    if rate > 0.0 {
        push!(out, "-ar", rate.to_string());
    }
    if a.channels != "original" {
        push!(out, "-ac", if a.channels == "mono" { "1" } else { "2" });
    }
    if a.strip_metadata {
        push!(out, "-map_metadata", "-1");
    }
}

fn animation_chain(settings: &Settings, with_fps: bool, job: &Job) -> String {
    let n = &settings.animation;
    let mut parts: Vec<String> = Vec::new();
    parts.extend(crop::filter(job.crop));
    if with_fps {
        parts.push(format!("fps={}", n.fps));
    }
    if n.width > 0.0 {
        parts.push(format!("scale='min({},iw)':-1:flags=lanczos", n.width));
    }
    if job.remove_hdr.is_some() {
        parts.extend(hdr::filters(false));
    }
    if parts.is_empty() { "null".to_owned() } else { parts.join(",") }
}

fn animation_args(out: &mut Vec<String>, id: &str, settings: &Settings, with_fps: bool, job: &Job) {
    let n = &settings.animation;
    let chain = animation_chain(settings, with_fps, job);
    let forever = |once: &'static str| if n.loops { "0" } else { once };
    match id {
        "gif" => {
            let dither = if n.dither == "bayer" { "bayer:bayer_scale=3" } else { &n.dither };
            let filter = format!(
                "[0:v]{chain},split[a][b];[a]palettegen=max_colors={}:stats_mode=diff[p];[b][p]paletteuse=dither={dither}:diff_mode=rectangle",
                n.colors
            );
            push!(out, "-filter_complex", filter, "-loop", forever("-1"));
        }
        "webp-anim" => push!(
            out,
            "-vf",
            chain,
            "-c:v",
            "libwebp_anim",
            "-lossless",
            "0",
            "-q:v",
            n.quality.to_string(),
            "-loop",
            forever("1"),
            "-an"
        ),
        _ => push!(out, "-vf", chain, "-c:v", "apng", "-plays", forever("1"), "-f", "apng", "-an"),
    }
}

fn frames_args(out: &mut Vec<String>, id: &str, settings: &Settings, job: &Job) {
    let f = &settings.frames;
    let mut filters: Vec<String> = Vec::new();
    filters.extend(crop::filter(job.crop));
    if f.fps > 0.0 {
        filters.push(format!("fps={}", f.fps));
    }
    if f.width > 0.0 {
        filters.push(format!("scale='min({},iw)':-1:flags=lanczos", f.width));
    }
    if filters.is_empty() {
        push!(out, "-fps_mode", "passthrough");
    }
    if job.remove_hdr.is_some() {
        filters.extend(hdr::filters(false));
    }
    if !filters.is_empty() {
        push!(out, "-vf", filters.join(","));
    }
    push!(out, "-frames:v", f.max_frames.to_string());
    if id == "frames-jpg" {
        push!(out, "-q:v", "2");
    }
}

fn file(name: &str) -> Leaves {
    Leaves::File { name: name.to_owned() }
}

/// The plan for one file of `kind` (with extension `ext`) converted to `id`.
pub fn plan(kind: Kind, ext: &str, id: &str, settings: &Settings, job: &Job) -> Plan {
    let info = job.remove_hdr.filter(|_| redraws_picture(id, settings, job.fast_cut));
    let job = Job { remove_hdr: info, ..job.clone() };
    let mut plan = plan_for(kind, ext, id, settings, &job);
    plan.extra = info.map(|info| Extra { name: hdr::LUT_NAME.to_owned(), text: hdr::cube(info) });
    plan
}

fn plan_for(kind: Kind, ext: &str, id: &str, settings: &Settings, job: &Job) -> Plan {
    let input = input_name(ext);
    let to = target(id);
    let done =
        |args: Vec<String>, output: Leaves, span| Plan { inputs: vec![input.clone()], extra: None, args, output, span };
    let mut args: Vec<String> = Vec::new();
    if id == "frame" {
        if settings.frames.at > 0.0 {
            push!(args, "-ss", secs(settings.frames.at));
        }
        push!(args, "-i", input.as_str());
        let mut filters: Vec<String> = crop::filter(job.crop).into_iter().collect();
        if job.remove_hdr.is_some() {
            filters.extend(hdr::filters(false));
        }
        if !filters.is_empty() {
            push!(args, "-vf", filters.join(","));
        }
        push!(args, "-frames:v", "1", "output.png");
        return done(args, file("output.png"), None);
    }
    if id == "gif-still" {
        push!(args, "-i", input.as_str(), "-filter_complex", "[0:v]split[a][b];[a]palettegen[p];[b][p]paletteuse");
        push!(args, "-frames:v", "1", "output.gif");
        return done(args, file("output.gif"), None);
    }
    // `-ss` before the input and `-t` for the length after it.
    let from = job.start.filter(|s| *s > 0.0).unwrap_or(0.0);
    let span = job.end.filter(|end| *end > from).map(|end| end - from);
    if from > 0.0 {
        push!(args, "-ss", secs(from));
    }
    push!(args, "-i", input.as_str());
    if let Some(span) = span {
        push!(args, "-t", secs(span));
    }
    let name = format!("output.{}", to.ext);
    match to.output {
        Output::Video => video_args(&mut args, id, settings, kind != Kind::Animation, job),
        Output::Audio => audio_args(&mut args, id, settings, job),
        Output::Animation => animation_args(&mut args, id, settings, true, job),
        Output::Frames => {
            let ext = if id == "frames-jpg" { "jpg" } else { "png" };
            frames_args(&mut args, id, settings, job);
            args.push(format!("frame_%05d.{ext}"));
            return done(args, Leaves::Sequence { prefix: "frame_".to_owned(), ext: ext.to_owned() }, span);
        }
        _ => {}
    }
    args.push(name.clone());
    done(args, file(&name), span)
}

/// Targets a set of pictures can be combined into.
pub const COMBINE_TARGETS: &[&str] = &["gif", "webp-anim", "apng", "mp4", "webm"];

fn frame_names(count: usize) -> Vec<String> {
    (1..=count).map(|i| format!("frame_{i:05}.png")).collect()
}

/// `count` pictures, drawn to one size, played in order as an animation or a video.
pub fn combine(count: usize, id: &str, settings: &Settings) -> Plan {
    let to = target(id);
    let name = format!("output.{}", to.ext);
    let mut args: Vec<String> = Vec::new();
    push!(args, "-framerate", secs(1.0 / settings.animation.seconds_per_image), "-i", "frame_%05d.png");
    let mut sized = settings.clone();
    sized.animation.width = 0.0;
    if to.output == Output::Animation {
        animation_args(&mut args, id, &sized, false, &Job::default());
    } else {
        sized.video.fps = 0.0;
        sized.video.resolution = 0.0;
        sized.video.codec = "auto".into();
        video_args(&mut args, id, &sized, false, &Job::default());
        push!(args, "-r", "30");
    }
    args.push(name.clone());
    Plan { inputs: frame_names(count), extra: None, args, output: file(&name), span: None }
}

/// The part of a sound that plays over pictures, and how it ends.
#[derive(Clone, Copy)]
pub struct SoundCut {
    pub start: f64,
    /// The length of the video too: the pictures share it equally.
    pub seconds: f64,
    pub fade_out: bool,
}

/// `count` pictures, drawn to one size, shown in order over part of a sound (`sound.<ext>`, the last input).
pub fn soundtrack(count: usize, sound_ext: &str, cut: &SoundCut, id: &str, settings: &Settings, job: &Job) -> Plan {
    let to = target(id);
    let mut inputs = frame_names(count);
    let sound = input_name(sound_ext).replacen("input", "sound", 1);
    inputs.push(sound.clone());
    let length = secs(cut.seconds);
    // A second and a half, or half of a clip too short for that.
    let fade = 1.5f64.min(cut.seconds / 2.0);
    let name = format!("output.{}", to.ext);
    let mut video = settings.clone();
    video.video.codec = "auto".into();
    video.video.remove_audio = false;
    video.video.fps = 30.0;
    let mut args: Vec<String> = Vec::new();
    // A rate written as a fraction, so three pictures over ten seconds do not drift from the sound.
    push!(args, "-framerate", format!("{}/{}", count * 1000, (cut.seconds * 1000.0).round()), "-i", "frame_%05d.png");
    if cut.start > 0.0 {
        push!(args, "-ss", secs(cut.start));
    }
    push!(args, "-t", length.clone(), "-i", sound);
    let filter = cut.fade_out.then(|| format!("afade=t=out:st={}:d={}", secs(cut.seconds - fade), secs(fade)));
    let job = Job { music: Some(filter), ..job.clone() };
    video_args(&mut args, id, &video, true, &job);
    push!(args, "-t", length, name.clone());
    Plan { inputs, extra: None, args, output: file(&name), span: Some(cut.seconds) }
}

/// The decode-only plan for a picture the browser cannot open itself: to PNG.
pub fn decode(ext: &str) -> Plan {
    let input = input_name(ext);
    let args = ["-i", &input, "-frames:v", "1", "decoded.png"].map(String::from).to_vec();
    Plan { inputs: vec![input], extra: None, args, output: file("decoded.png"), span: None }
}
