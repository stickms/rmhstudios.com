//! One file through the tools (`run-job.ts`): converted, clipped and fitted under a size, in one pass where it can be.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Function, JSON, Uint8Array};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, File};

use super::super::kit::{self, Tool, call, get, string};
use super::{App, Item, archive, canvas, new_blob, resolved};
use crate::calc::tool::pictures::args::{self, Plan};
use crate::calc::tool::pictures::crop::{self, Crop};
use crate::calc::tool::pictures::data;
use crate::calc::tool::pictures::formats::{self, Engine, Kind, Output, extension_of, output_file_name};
use crate::calc::tool::pictures::hdr::{Info, Transfer};
use crate::calc::tool::pictures::hdr_detect::{self, Check};
use crate::calc::tool::pictures::settings::Settings;
use crate::calc::tool::pictures::sizes;

thread_local! {
    /// The converter, once it has been asked for.
    static LIBRARY: RefCell<Option<JsValue>> = const { RefCell::new(None) };
}

pub fn cancel() {
    if let Some(library) = LIBRARY.with_borrow(Clone::clone) {
        let _ = call(&library, "cancel", &[]);
    }
}

/// Everything about one job, taken when it starts.
pub struct Spec {
    pub file: File,
    pub kind: Kind,
    pub target: &'static str,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub fast: bool,
    pub crop: Option<Crop>,
    pub max_bytes: Option<f64>,
    pub never_larger: bool,
    pub sources: Vec<File>,
    pub settings: Settings,
}

impl Spec {
    pub(super) fn of(item: &Item, settings: &Settings, never_larger: bool) -> Spec {
        Spec {
            file: item.file.clone(),
            kind: item.kind,
            target: item.target,
            start: item.start,
            end: item.end,
            fast: item.fast,
            crop: item.crop,
            max_bytes: item.max_bytes,
            never_larger,
            sources: item.sources.clone(),
            settings: settings.clone(),
        }
    }
}

pub struct Made {
    pub blob: Blob,
    pub name: String,
    /// The size could not be reached; this is the smallest result made.
    pub over: bool,
    /// Making it again made it no smaller, so this is the original.
    pub kept: bool,
    hdr_removed: bool,
}

pub struct Failed {
    pub reason: String,
    pub detail: String,
}

fn failed(reason: &str) -> Failed {
    Failed { reason: reason.to_owned(), detail: String::new() }
}

fn made(blob: Blob, name: String) -> Made {
    Made { blob, name, over: false, kept: false, hdr_removed: false }
}

/// What a job reports to and is stopped by: the converter's queue, or another tool's.
pub trait Host: 'static {
    fn tool(&self) -> &Tool;
    fn stopped(&self, id: u32) -> bool;
    fn loading(&self, loaded: f64, total: f64);
    fn progress(&self, id: u32, fraction: f64);
    fn stage(&self, id: u32, stage: &'static str, attempt: u32);
}

impl Host for App {
    fn tool(&self) -> &Tool {
        &self.tool
    }
    fn stopped(&self, id: u32) -> bool {
        App::stopped(self, id)
    }
    fn loading(&self, loaded: f64, total: f64) {
        App::loading(self, loaded, total);
    }
    fn progress(&self, id: u32, fraction: f64) {
        App::progress(self, id, fraction);
    }
    fn stage(&self, id: u32, stage: &'static str, attempt: u32) {
        App::stage(self, id, stage, attempt);
    }
}

/// The converter's job in hand: whose it is, for its progress.
struct Runner {
    app: Rc<dyn Host>,
    id: u32,
}

impl Runner {
    async fn library(&self) -> Result<JsValue, Failed> {
        let library = match LIBRARY.with_borrow(Clone::clone) {
            Some(library) => library,
            None => {
                let library = self.app.tool().library("ffmpeg").await.ok_or_else(|| failed("load-failed"))?;
                LIBRARY.set(Some(library.clone()));
                library
            }
        };
        if self.app.stopped(self.id) {
            return Err(failed("cancelled"));
        }
        Ok(library)
    }

    fn loads(&self) -> Closure<dyn FnMut(f64, f64)> {
        let app = self.app.clone();
        Closure::new(move |loaded, total| app.loading(loaded, total))
    }

    /// What the converter answered, unless it is a failure with its reason.
    async fn answer(&self, promise: Option<JsValue>) -> Result<JsValue, Failed> {
        let answer = resolved(promise).await.ok_or_else(|| failed("unknown"))?;
        match get(&answer, "reason").as_string() {
            Some(reason) => Err(Failed { reason, detail: string(&answer, "log") }),
            None => Ok(answer),
        }
    }

    /// Runs `plan` on `inputs` and reads back what it wrote.
    async fn run(
        &self,
        plan: &Plan,
        inputs: &[Blob],
        duration: Option<f64>,
    ) -> Result<Vec<(String, Uint8Array)>, Failed> {
        let library = self.library().await?;
        let plan =
            serde_json::to_string(plan).ok().and_then(|p| JSON::parse(&p).ok()).ok_or_else(|| failed("unknown"))?;
        let inputs: Array = inputs.iter().map(JsValue::from).collect();
        let (app, id) = (self.app.clone(), self.id);
        let progress = Closure::<dyn FnMut(f64)>::new(move |fraction| app.progress(id, fraction));
        let loads = self.loads();
        // `run` takes five, so it is called with them as a list.
        let run: Function = get(&library, "run").dyn_into().map_err(|_| failed("load-failed"))?;
        let args =
            Array::of5(&plan, &inputs, &duration.map_or(JsValue::NULL, Into::into), progress.as_ref(), loads.as_ref());
        let answer = self.answer(run.apply(&library, &args).ok()).await?;
        let files: Array = get(&answer, "files").dyn_into().map_err(|_| failed("unknown"))?;
        files
            .iter()
            .map(|f| Ok((string(&f, "name"), get(&f, "data").dyn_into().map_err(|_| failed("unknown"))?)))
            .collect()
    }

    async fn probe(&self, file: &Blob, ext: &str) -> Result<Probe, Failed> {
        let library = self.library().await?;
        let loads = self.loads();
        let promise = call(&library, "probe", &[file.clone().into(), ext.into(), loads.as_ref().clone()]);
        let info = self.answer(promise).await?;
        let number = |name: &str| get(&info, name).as_f64();
        Ok(Probe {
            duration: number("duration"),
            width: number("width"),
            has_audio: get(&info, "hasAudio").as_bool().unwrap_or_default(),
            hdr: match get(&info, "hdr").as_string().as_deref() {
                Some("pq") => Some(Transfer::Pq),
                Some("hlg") => Some(Transfer::Hlg),
                _ => None,
            },
        })
    }
}

#[derive(Clone, Copy)]
struct Probe {
    duration: Option<f64>,
    width: Option<f64>,
    has_audio: bool,
    hdr: Option<Transfer>,
}

async fn slice(file: &Blob, from: f64, length: f64) -> Option<Vec<u8>> {
    kit::bytes(&file.slice_with_f64_and_f64(from, from + length).ok()?).await
}

/// Whether the video in `file` is HDR, from its header. A file that cannot be read here is `Unknown`.
pub async fn detect_hdr(file: &Blob) -> Check {
    let read = async {
        let head = slice(file, 0.0, 12.0).await?;
        if head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
            return Some(hdr_detect::from_matroska(&slice(file, 0.0, hdr_detect::MKV_HEADER).await?));
        }
        // AVI and Flash video are older than HDR and have no way to say it.
        if head.starts_with(b"RIFF") || head.starts_with(b"FLV") {
            return Some(Check::Sdr);
        }
        // The index of an MP4 or MOV, wherever in the file it is.
        let mut at = 0.0;
        for _ in 0..64 {
            if at + 8.0 > file.size() {
                break;
            }
            let head = slice(file, at, 16.0).await?;
            let (size, is_index) = hdr_detect::mp4_box(&head, file.size() - at)?;
            if is_index {
                let moov = slice(file, at, size.min(hdr_detect::MAX_HEADER)).await?;
                return Some(hdr_detect::from_moov(&moov));
            }
            at += size;
        }
        None
    };
    read.await.unwrap_or(Check::Unknown)
}

fn bytes_blob(data: &Uint8Array, mime: &str) -> Result<Blob, Failed> {
    new_blob(&[data.clone().into()], mime).ok_or_else(|| failed("memory"))
}

/// A picture in `file`, decoded by the browser or, failing that, by the converter.
async fn decode(engine: &Runner, file: &File) -> Result<canvas::Picture, Failed> {
    let picture = match canvas::browser_decode(file).await {
        Some(picture) => picture,
        None => {
            let ext = extension_of(&file.name());
            let out = engine.run(&args::decode(&ext), &[file.clone().into()], None).await;
            let out = out.map_err(|e| {
                // A converter that could not download or start, or a stop, is not a damaged file.
                if ["load-failed", "outdated", "start-failed", "cancelled"].contains(&e.reason.as_str()) {
                    e
                } else {
                    failed("unreadable")
                }
            })?;
            let (_, data) = out.first().ok_or_else(|| failed("unreadable"))?;
            let png = bytes_blob(data, "image/png")?;
            canvas::decoded(&png).await.ok_or_else(|| failed("unreadable"))?
        }
    };
    canvas::bounded(picture).map_err(failed)
}

async fn picture(engine: &Runner, spec: &Spec) -> Result<Made, Failed> {
    let name = output_file_name(&spec.file.name(), spec.target);
    let image = &spec.settings.image;
    engine.app.stage(engine.id, "reading", 0);
    let picture = decode(engine, &spec.file).await?;
    let picture = canvas::cropped(picture, spec.crop).await.map_err(failed)?;
    engine.app.stage(engine.id, "working", 0);
    let size = canvas::size_under(&picture, image);
    let blob = if spec.target == "gif-still" {
        let png = canvas::encode(&picture, "png", image, size, image.quality).await.map_err(failed)?;
        let plan = args::plan(Kind::Image, "png", "gif-still", &spec.settings, &args::Job::default());
        let out = engine.run(&plan, &[png], None).await?;
        let (_, data) = out.first().ok_or_else(|| failed("unknown"))?;
        bytes_blob(data, "image/gif")?
    } else if let Some(max) = spec.max_bytes.filter(|_| spec.target != "ico") {
        canvas::fit(&picture, spec.target, image, max).await.map_err(failed)?
    } else {
        canvas::encode(&picture, spec.target, image, size, image.quality).await.map_err(failed)?
    };
    picture.close();
    Ok(made(blob, name))
}

async fn text_job(engine: &Runner, spec: &Spec) -> Result<Made, Failed> {
    engine.app.stage(engine.id, "working", 0);
    if spec.file.size() > formats::MAX_DATA_BYTES {
        return Err(failed("data-too-large"));
    }
    let text = resolved(Some(spec.file.text().into())).await.and_then(|t| t.as_string());
    let text = text.ok_or_else(|| failed("unreadable"))?;
    let out = data::convert(&text, &spec.file.name(), spec.target, &spec.settings.data).map_err(|e| match e {
        data::Failure::Parse(message) => Failed { reason: "data-parse".into(), detail: message },
        data::Failure::TomlRoot => failed("toml-root"),
        data::Failure::CsvShape => failed("csv-shape"),
        data::Failure::Unsupported => failed("unknown"),
    })?;
    let mime = [formats::target(spec.target).mime, ";charset=utf-8"].concat();
    let blob = canvas::text_blob(&out, &mime).ok_or_else(|| failed("memory"))?;
    Ok(made(blob, output_file_name(&spec.file.name(), spec.target)))
}

async fn encode(
    engine: &Runner,
    spec: &Spec,
    settings: &Settings,
    job: &args::Job,
    duration: Option<f64>,
) -> Result<Blob, Failed> {
    let to = formats::target(spec.target);
    let plan = args::plan(spec.kind, &extension_of(&spec.file.name()), spec.target, settings, job);
    let out = engine.run(&plan, &[spec.file.clone().into()], duration).await?;
    if to.output == Output::Frames {
        engine.app.stage(engine.id, "packing", 0);
        // Pictures are compressed already; they are stored as they are.
        let files = out.iter().map(|(name, data)| archive::entry(name, data.to_vec())).collect::<Vec<_>>();
        let zip = crate::calc::tool::pictures::archive::zip(&files, 0).ok_or_else(|| failed("memory"))?;
        return kit::blob(&zip, to.mime).ok_or_else(|| failed("memory"));
    }
    bytes_blob(&out.first().ok_or_else(|| failed("unknown"))?.1, to.mime)
}

/// The smallest result so far.
fn smaller(held: Option<Blob>, blob: Blob) -> Option<Blob> {
    match held {
        Some(held) if held.size() <= blob.size() => Some(held),
        _ => Some(blob),
    }
}

async fn timed(engine: &Runner, spec: &Spec) -> Result<Made, Failed> {
    let mut remove_hdr = None;
    let mut probed = None;
    let ext = extension_of(&spec.file.name());
    let video = &spec.settings.video;
    if video.remove_hdr && spec.kind == Kind::Video && args::redraws_picture(spec.target, &spec.settings, spec.fast) {
        match detect_hdr(&spec.file).await {
            Check::Unknown => {
                engine.app.stage(engine.id, "reading", 0);
                let info = engine.probe(&spec.file, &ext).await?;
                remove_hdr = info.hdr.map(|transfer| Info { transfer, peak: None });
                probed = Some(info);
            }
            Check::Hdr(info) => remove_hdr = Some(info),
            Check::Sdr => {}
        }
    }
    let name = output_file_name(&spec.file.name(), spec.target);
    let to = formats::target(spec.target);
    let options = args::Job {
        start: spec.start,
        end: spec.end,
        fast_cut: spec.fast,
        crop: if spec.fast { None } else { spec.crop },
        remove_hdr,
        ..args::Job::default()
    };
    let removed = remove_hdr.is_some();
    let done = |blob, over| Ok(Made { blob, name: name.clone(), over, kept: false, hdr_removed: removed });
    let settings = &spec.settings;

    let limit = spec.max_bytes.filter(|_| !spec.fast && to.output != Output::Frames && spec.target != "frame");
    let Some(limit) = limit else {
        engine.app.stage(engine.id, "working", 0);
        return done(encode(engine, spec, settings, &options, None).await?, false);
    };
    if spec.target == "wav" || spec.target == "flac" {
        return Err(failed("size-lossless"));
    }
    engine.app.stage(engine.id, "reading", 0);
    let info = match probed {
        Some(info) => info,
        None => engine.probe(&spec.file, &ext).await?,
    };
    // The seconds the job covers: its trim, else the whole file.
    let seconds = info.duration.and_then(|duration| {
        let start = spec.start.unwrap_or(0.0);
        let end = spec.end.map_or(duration, |end| end.min(duration));
        (end > start).then_some(end - start)
    });
    // A file already under the limit is aimed at its own size, so fitting it never spends more than the source had.
    let same_media = (spec.kind == Kind::Video && to.output == Output::Video)
        || (spec.kind == Kind::Audio && to.output == Output::Audio);
    let share = match (seconds, info.duration) {
        (Some(s), Some(d)) if d > 0.0 => (s / d).min(1.0),
        _ => 1.0,
    };
    let aim = if same_media { limit.min((spec.file.size() * share).floor().max(1.0)) } else { limit };
    let mut smallest = None;

    if to.output == Output::Animation {
        for attempt in 0..sizes::MAX_FIT_ATTEMPTS + 2 {
            engine.app.stage(engine.id, if attempt == 0 { "working" } else { "fitting" }, attempt);
            let mut step = settings.clone();
            step.animation = sizes::animation_step(&settings.animation, info.width.unwrap_or(0.0), attempt);
            let blob = encode(engine, spec, &step, &options, info.duration).await?;
            if blob.size() <= limit {
                return done(blob, false);
            }
            smallest = smaller(smallest, blob);
        }
        return done(smallest.ok_or_else(|| failed("unknown"))?, true);
    }

    let seconds = seconds.ok_or_else(|| failed("no-length"))?;
    if to.output == Output::Video {
        let keep_audio = info.has_audio && !video.remove_audio && spec.kind != Kind::Animation;
        let (mut video_kbps, audio_kbps) =
            sizes::fit_video(aim, seconds, video.audio_bitrate, keep_audio).ok_or_else(|| failed("too-small"))?;
        for attempt in 0..sizes::MAX_FIT_ATTEMPTS {
            engine.app.stage(engine.id, if attempt == 0 { "working" } else { "fitting" }, attempt);
            let job = args::Job {
                video_kbps: Some(video_kbps),
                audio_kbps: keep_audio.then_some(audio_kbps),
                ..options.clone()
            };
            let blob = encode(engine, spec, settings, &job, info.duration).await?;
            if blob.size() <= limit {
                return done(blob, false);
            }
            let k = sizes::retry_factor(blob.size(), aim);
            smallest = smaller(smallest, blob);
            video_kbps = (video_kbps * k).floor();
            if video_kbps < sizes::MIN_VIDEO_KBPS {
                break;
            }
        }
        return done(smallest.ok_or_else(|| failed("unknown"))?, true);
    }

    // Sound.
    let mut kbps = sizes::fit_audio(aim, seconds, 320.0).ok_or_else(|| failed("too-small"))?;
    for attempt in 0..sizes::MAX_FIT_ATTEMPTS {
        engine.app.stage(engine.id, if attempt == 0 { "working" } else { "fitting" }, attempt);
        let job = args::Job { audio_kbps: Some(kbps), ..options.clone() };
        let blob = encode(engine, spec, settings, &job, info.duration).await?;
        if blob.size() <= limit {
            return done(blob, false);
        }
        let k = sizes::retry_factor(blob.size(), aim);
        smallest = smaller(smallest, blob);
        kbps = (kbps * k).floor();
        if kbps < sizes::MIN_AUDIO_KBPS {
            break;
        }
    }
    done(smallest.ok_or_else(|| failed("unknown"))?, true)
}

/// Pictures played in order as an animation or a slideshow video.
async fn combine(engine: &Runner, spec: &Spec) -> Result<Made, Failed> {
    engine.app.stage(engine.id, "reading", 0);
    let to = formats::target(spec.target);
    let width = if to.output == Output::Animation { spec.settings.animation.width } else { 1920.0 };
    let mut pictures = Vec::new();
    for file in &spec.sources {
        pictures.push(decode(engine, file).await?);
    }
    let frames = canvas::frames(pictures, width).await.map_err(failed)?;
    engine.app.stage(engine.id, "working", 0);
    let plan = args::combine(frames.len(), spec.target, &spec.settings);
    let seconds = frames.len() as f64 * spec.settings.animation.seconds_per_image;
    let out = engine.run(&plan, &frames, Some(seconds)).await?;
    let blob = bytes_blob(&out.first().ok_or_else(|| failed("unknown"))?.1, to.mime)?;
    Ok(made(blob, format!("animation.{}", to.ext)))
}

/// Runs one job to its result.
pub async fn job(app: Rc<dyn Host>, id: u32, spec: &Spec) -> Result<Made, Failed> {
    let engine = Runner { app, id };
    if !spec.sources.is_empty() {
        return combine(&engine, spec).await;
    }
    let result = match formats::engine_for(spec.kind, spec.target) {
        Engine::Data => text_job(&engine, spec).await?,
        _ if spec.kind == Kind::Image => picture(&engine, spec).await?,
        _ => timed(&engine, spec).await?,
    };
    let uncut = spec.start.is_none() && spec.end.is_none() && crop::is_full(spec.crop);
    let size = spec.file.size();
    if spec.never_larger
        && uncut
        && !result.hdr_removed
        && result.blob.size() >= size
        && sizes::same_format_target(spec.kind, &spec.file.name()) == Some(spec.target)
    {
        let mut kept = made(spec.file.clone().into(), spec.file.name());
        kept.kept = true;
        kept.over = spec.max_bytes.is_some_and(|max| size > max);
        return Ok(kept);
    }
    Ok(result)
}

/// The part of a sound that plays over pictures.
pub struct Music {
    pub sound: File,
    pub cut: args::SoundCut,
}

/// Pictures shown in order over part of a sound, as a video the length of that part (`runSoundtrack`).
pub async fn soundtrack(
    app: Rc<dyn Host>,
    id: u32,
    files: &[File],
    music: &Music,
    target: &str,
    settings: &Settings,
    max_bytes: Option<f64>,
) -> Result<Made, Failed> {
    let engine = Runner { app, id };
    engine.app.stage(id, "reading", 0);
    let mut pictures = Vec::new();
    for file in files {
        pictures.push(decode(&engine, file).await?);
    }
    let mut inputs = canvas::frames(pictures, 1920.0).await.map_err(failed)?;
    inputs.push(music.sound.clone().into());
    let to = formats::target(target);
    let first = files.first().map(File::name).unwrap_or_else(|| "pictures".to_owned());
    let name = format!("{}-music.{}", formats::stem_of(&first), to.ext);
    let ext = extension_of(&music.sound.name());
    let mut kbps: Option<(f64, f64)> = None;
    if let Some(max) = max_bytes {
        let fit = sizes::fit_video(max, music.cut.seconds, settings.video.audio_bitrate, true);
        kbps = Some(fit.ok_or_else(|| failed("too-small"))?);
    }
    let mut smallest = None;
    for attempt in 0..sizes::MAX_FIT_ATTEMPTS {
        engine.app.stage(id, if attempt == 0 { "working" } else { "fitting" }, attempt);
        let job = args::Job { video_kbps: kbps.map(|k| k.0), audio_kbps: kbps.map(|k| k.1), ..args::Job::default() };
        let plan = args::soundtrack(files.len(), &ext, &music.cut, target, settings, &job);
        let out = engine.run(&plan, &inputs, Some(music.cut.seconds)).await?;
        let blob = bytes_blob(&out.first().ok_or_else(|| failed("unknown"))?.1, to.mime)?;
        let Some(max) = max_bytes else { return Ok(made(blob, name)) };
        if blob.size() <= max {
            return Ok(made(blob, name));
        }
        let video = (kbps.map_or(0.0, |k| k.0) * sizes::retry_factor(blob.size(), max)).floor();
        smallest = smaller(smallest, blob);
        if video < sizes::MIN_VIDEO_KBPS {
            break;
        }
        kbps = kbps.map(|k| (video, k.1));
    }
    let mut out = made(smallest.ok_or_else(|| failed("unknown"))?, name);
    out.over = true;
    Ok(out)
}
