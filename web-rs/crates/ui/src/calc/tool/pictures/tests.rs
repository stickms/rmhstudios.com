//! The cases of `lib/toolbox/__tests__/{convert,gif,hdr}.test.ts`.

use super::args::{self, Job, Leaves};
use super::crop::{self, Crop, Handle};
use super::formats::{self, Engine, Kind, Output};
use super::hdr::{self, Info, Transfer};
use super::hdr_detect::{self, Check};
use super::image::{self, Size};
use super::settings::{self, Settings};
use super::sizes;
use super::{archive, data};

fn with(patch: impl FnOnce(&mut Settings)) -> Settings {
    let mut s = Settings::default();
    patch(&mut s);
    s
}

fn has(args: &[String], wanted: &[&str]) -> bool {
    wanted.iter().all(|w| args.iter().any(|a| a == w))
}

fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
    &args[args.iter().position(|a| a == flag).unwrap() + 1]
}

fn plan(kind: Kind, ext: &str, to: &str) -> args::Plan {
    args::plan(kind, ext, to, &Settings::default(), &Job::default())
}

#[test]
fn a_kind_is_read_from_the_extension_then_the_type() {
    assert_eq!(formats::detect_kind("Clip.MOV", ""), Some(Kind::Video));
    assert_eq!(formats::detect_kind("song.flac", ""), Some(Kind::Audio));
    assert_eq!(formats::detect_kind("cat.gif", ""), Some(Kind::Animation));
    assert_eq!(formats::detect_kind("IMG_0001.HEIC", ""), Some(Kind::Image));
    assert_eq!(formats::detect_kind("config.yml", ""), Some(Kind::Data));
    assert_eq!(formats::detect_kind("noext", "audio/x-whatever"), Some(Kind::Audio));
    assert_eq!(formats::detect_kind("report.docx", "application/vnd.openxmlformats"), None);
}

#[test]
fn kinds_cross_only_where_it_makes_sense() {
    let video = formats::targets_for(Kind::Video);
    assert!(["mp4", "gif", "mp3", "frames-png", "frame"].iter().all(|t| video.contains(t)));
    assert!(!formats::targets_for(Kind::Animation).contains(&"mp3"));
    assert!(formats::targets_for(Kind::Audio).iter().all(|t| formats::target(t).output == Output::Audio));
    assert!(formats::targets_for(Kind::Image).iter().all(|t| formats::target(t).output == Output::Image));
    assert_eq!(formats::targets_for(Kind::Data), ["json", "yaml", "toml", "csv"]);
}

#[test]
fn a_file_starts_on_a_change_of_format() {
    let first = formats::default_target;
    assert_eq!(first(Kind::Video, "a.mov", None), "mp4");
    assert_eq!(first(Kind::Video, "a.mp4", None), "webm");
    assert_eq!(first(Kind::Video, "a.mov", Some("mp3")), "mp3");
    assert_eq!(first(Kind::Video, "a.mp3", Some("mp3")), "mp4");
    assert_eq!(first(Kind::Audio, "a.wav", None), "mp3");
    assert_eq!(first(Kind::Image, "IMG.heic", None), "jpg");
    assert_eq!(first(Kind::Image, "a.png", None), "jpg");
    assert_eq!(first(Kind::Image, "a.webp", None), "png");
    assert_eq!(first(Kind::Animation, "a.gif", None), "mp4");
    assert_eq!(first(Kind::Data, "a.json", None), "yaml");
    assert_eq!(first(Kind::Audio, "a.wav", Some("mp4")), "mp3");
    assert_eq!(formats::engine_for(Kind::Image, "webp"), Engine::Canvas);
    assert_eq!(formats::engine_for(Kind::Image, "gif-still"), Engine::Ffmpeg);
    assert_eq!(formats::engine_for(Kind::Video, "mp3"), Engine::Ffmpeg);
    assert_eq!(formats::engine_for(Kind::Data, "yaml"), Engine::Data);
}

#[test]
fn the_output_is_named_after_the_input_and_never_as_it() {
    assert_eq!(formats::output_file_name("holiday.mov", "mp4"), "holiday.mp4");
    assert_eq!(formats::output_file_name("holiday.mp4", "mp4"), "holiday-converted.mp4");
    assert_eq!(formats::output_file_name("holiday.mp4", "frames-jpg"), "holiday-frames.zip");
    assert_eq!(formats::output_file_name("holiday.mp4", "frame"), "holiday-frame.png");
    assert_eq!(formats::output_file_name("my.cat.gif", "webp-anim"), "my.cat.webp");
}

#[test]
fn the_default_mp4() {
    let p = plan(Kind::Video, "mov", "mp4");
    assert_eq!(p.inputs, ["input.mov"]);
    assert_eq!(
        p.args.join(" "),
        "-i input.mov -map 0:v:0 -map 0:a:0? -vf scale=trunc(iw/2)*2:trunc(ih/2)*2 -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p -c:a aac -b:a 128k -movflags +faststart -map_metadata -1 output.mp4"
    );
    assert_eq!(p.output, Leaves::File { name: "output.mp4".into() });
}

#[test]
fn trim_size_rate_and_codec() {
    let s = with(|s| {
        s.video.resolution = 720.0;
        s.video.fps = 30.0;
        s.video.quality = "high".into();
        s.video.remove_audio = true;
        s.video.strip_metadata = false;
    });
    let p = args::plan(Kind::Video, "mkv", "mp4", &s, &Job { start: Some(5.0), end: Some(15.0), ..Job::default() });
    assert_eq!(p.args[..6], ["-ss", "5", "-i", "input.mkv", "-t", "10"].map(String::from));
    assert_eq!(p.span, Some(10.0));
    assert!(has(
        &p.args,
        &[
            "fps=30,scale='if(gt(iw,ih),-2,min(720,iw))':'if(gt(iw,ih),min(720,ih),-2)',scale=trunc(iw/2)*2:trunc(ih/2)*2"
        ]
    ));
    assert!(has(&p.args, &["-c:v", "libx264", "-crf", "18", "-an"]));
    assert!(!has(&p.args, &["0:a:0?"]) && !has(&p.args, &["-map_metadata"]));
}

#[test]
fn webm_is_vp8_and_opus_and_streams_can_be_copied() {
    assert_eq!(args::video_codec("webm", "h264"), "vp8");
    assert_eq!(args::video_codec("webm", "auto"), "vp8");
    assert_eq!(args::video_codec("avi", "auto"), "mpeg4");
    assert_eq!(args::video_codec("mkv", "vp8"), "vp8");
    assert_eq!(args::video_codec("mp4", "vp8"), "h264");
    let webm = plan(Kind::Video, "mp4", "webm").args;
    assert!(has(&webm, &["libvpx", "-deadline", "realtime", "-cpu-used", "-5", "libopus", "-ar", "48000"]));
    assert!(!webm.join(" ").contains("vp9"));
    let s = with(|s| s.video.codec = "copy".into());
    let copy = args::plan(Kind::Video, "mkv", "mp4", &s, &Job::default()).args;
    assert!(has(&copy, &["-c", "copy"]) && !has(&copy, &["-vf"]));
    let gif = plan(Kind::Animation, "gif", "mp4").args;
    assert!(!has(&gif, &["0:a:0?"]) && has(&gif, &["-an", "yuv420p"]));
}

#[test]
fn sound_out_of_a_video_and_the_other_sounds() {
    assert_eq!(
        plan(Kind::Video, "mp4", "mp3").args.join(" "),
        "-i input.mp4 -vn -map 0:a:0 -c:a libmp3lame -b:a 192k -id3v2_version 3 output.mp3"
    );
    let s = with(|s| {
        s.audio.bit_depth = 24.0;
        s.audio.normalize = true;
        s.audio.channels = "mono".into();
    });
    let flac = args::plan(Kind::Audio, "wav", "flac", &s, &Job::default()).args;
    assert!(has(&flac, &["flac", "s32", "loudnorm=I=-16:TP=-1.5:LRA=11", "-ar", "48000", "-ac", "1"]));
    let s = with(|s| {
        s.audio.sample_rate = 44100.0;
        s.audio.channels = "stereo".into();
    });
    let opus = args::plan(Kind::Audio, "wav", "opus", &s, &Job::default()).args;
    assert!(has(&opus, &["-c:a", "libopus", "-ar", "48000", "-ac", "2"]) && !has(&opus, &["44100"]));
    assert!(after(&opus, "-af").contains("aformat=channel_layouts=mono|stereo|"));
}

#[test]
fn a_gif_with_its_palette_and_frames_capped() {
    let gif = plan(Kind::Video, "mp4", "gif").args;
    assert_eq!(
        after(&gif, "-filter_complex"),
        "[0:v]fps=12,scale='min(480,iw)':-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=256:stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle"
    );
    assert_eq!(gif[gif.len() - 3..], ["-loop", "0", "output.gif"].map(String::from));
    let frames = plan(Kind::Video, "mp4", "frames-jpg");
    assert_eq!(frames.args.join(" "), "-i input.mp4 -vf fps=1 -frames:v 500 -q:v 2 frame_%05d.jpg");
    assert_eq!(frames.output, Leaves::Sequence { prefix: "frame_".into(), ext: "jpg".into() });
    let s = with(|s| s.frames.fps = 0.0);
    let all = args::plan(Kind::Animation, "gif", "frames-png", &s, &Job::default()).args;
    assert!(has(&all, &["-fps_mode", "passthrough"]));
}

#[test]
fn a_fast_cut_and_bitrates_for_a_size() {
    let d = Settings::default();
    let job = |start, end, fast_cut| Job { start, end, fast_cut, ..Job::default() };
    let fast = args::plan(Kind::Video, "mp4", "mp4", &d, &job(Some(2.0), None, true)).args;
    assert_eq!(fast[..4], ["-ss", "2", "-i", "input.mp4"].map(String::from));
    assert!(has(&fast, &["-c", "copy", "-avoid_negative_ts", "make_zero"]));
    let cut = args::plan(Kind::Audio, "mp3", "mp3", &d, &job(None, Some(30.0), true)).args;
    assert_eq!(cut.join(" "), "-i input.mp3 -t 30 -vn -map 0:a:0 -c:a copy -avoid_negative_ts make_zero output.mp3");
    let fit = Job { video_kbps: Some(900.4), audio_kbps: Some(64.0), ..Job::default() };
    let fit = args::plan(Kind::Video, "mov", "mp4", &d, &fit).args;
    assert!(has(&fit, &["-b:v", "900k", "-maxrate", "900k", "-bufsize", "1800k", "-b:a", "64k"]));
    assert!(!has(&fit, &["-crf"]));
    let song = args::plan(Kind::Audio, "wav", "ogg", &d, &Job { audio_kbps: Some(80.0), ..Job::default() }).args;
    assert!(has(&song, &["libvorbis", "-b:a", "80k"]));
    let s = with(|s| {
        s.animation.width = 320.0;
        s.animation.fps = 8.0;
    });
    assert!(
        args::plan(Kind::Video, "mp4", "gif", &s, &Job::default()).args.join(" ").contains("fps=8,scale='min(320,iw)'")
    );
    let s = with(|s| s.frames.at = 2.5);
    let one = args::plan(Kind::Video, "mp4", "frame", &s, &Job::default()).args;
    assert_eq!(one.join(" "), "-ss 2.5 -i input.mp4 -frames:v 1 output.png");
}

#[test]
fn a_crop_comes_first_with_even_sides_and_never_on_a_fast_cut() {
    let c = Some(Crop { x: 0.1, y: 0.2, w: 0.5, h: 0.25 });
    let filter = "crop=max(2\\,trunc(iw*0.5/2)*2):max(2\\,trunc(ih*0.25/2)*2):trunc(iw*0.1):trunc(ih*0.2)";
    assert_eq!(crop::filter(c).as_deref(), Some(filter));
    assert_eq!(crop::filter(None), None);
    assert_eq!(crop::filter(Some(crop::FULL)), None);
    let d = Settings::default();
    let job = Job { crop: c, ..Job::default() };
    let video = args::plan(Kind::Video, "mov", "mp4", &d, &job).args;
    assert_eq!(after(&video, "-vf"), format!("{filter},scale=trunc(iw/2)*2:trunc(ih/2)*2"));
    let gif = args::plan(Kind::Animation, "gif", "gif", &d, &job).args;
    assert!(after(&gif, "-filter_complex").starts_with(&format!("[0:v]{filter},fps=12,")));
    let frames = args::plan(Kind::Video, "mp4", "frames-png", &d, &job).args;
    assert_eq!(after(&frames, "-vf"), format!("{filter},fps=1"));
    let still = args::plan(Kind::Video, "mp4", "frame", &d, &job).args;
    assert_eq!(still.join(" "), format!("-i input.mp4 -vf {filter} -frames:v 1 output.png"));
}

#[test]
fn pictures_combine_at_the_chosen_pace_and_names_are_safe() {
    let d = Settings::default();
    let p = args::combine(3, "gif", &d);
    assert_eq!(p.inputs, ["frame_00001.png", "frame_00002.png", "frame_00003.png"]);
    assert_eq!(p.args[..4], ["-framerate", "2", "-i", "frame_%05d.png"].map(String::from));
    assert!(after(&p.args, "-filter_complex").starts_with("[0:v]null,split"));
    assert!(has(&args::combine(3, "mp4", &d).args, &["libx264", "-an", "-r", "30"]));
    assert_eq!(plan(Kind::Video, "../x", "mp4").inputs, ["input.bin"]);
}

#[test]
fn settings_are_read_a_field_at_a_time() {
    let s = settings::parse(
        r#"{"video":{"quality":"high","resolution":721,"codec":"h265","crf":99,"speed":"slow"},
            "audio":{"bitrate":320,"channels":"surround"},"image":{"background":"red","icoSizes":[256,16,16,17]}}"#,
    );
    assert_eq!((s.video.quality.as_str(), s.video.resolution, s.video.codec.as_str()), ("high", 0.0, "auto"));
    assert_eq!((s.video.speed.as_str(), s.video.crf), ("slow", None));
    assert_eq!((s.audio.bitrate, s.audio.channels.as_str()), (Some(320.0), "original"));
    assert_eq!((s.image.background.as_str(), s.image.ico_sizes), ("#ffffff", vec![16, 256]));
    assert_eq!(settings::parse("junk"), Settings::default());
    assert!(settings::parse("{}").video.remove_hdr);
    assert!(!settings::parse(r#"{"video":{"removeHdr":false}}"#).video.remove_hdr);
    let changed = with(|s| {
        s.animation.loops = false;
        s.data.indent = 4;
    });
    assert_eq!(settings::parse(&settings::write(&changed)), changed);
}

#[test]
fn times_as_people_write_them() {
    assert_eq!(settings::parse_time(""), None);
    assert_eq!(settings::parse_time("90"), Some(90.0));
    assert_eq!(settings::parse_time("1:30"), Some(90.0));
    assert_eq!(settings::parse_time("01:02:03.5"), Some(3723.5));
    assert!(settings::parse_time("1:2:3:4").unwrap().is_nan());
    assert!(settings::parse_time("soon").unwrap().is_nan());
    assert_eq!(settings::clock(59.6), "1:00");
    assert_eq!(settings::clock(3723.0), "1:02:03");
    assert_eq!(settings::field_time(Some(62.5)), "1:02.5");
    assert_eq!(settings::field_time(None), "");
}

#[test]
fn a_picture_is_not_enlarged_unless_asked() {
    let size = |w, h| Size { width: w, height: h };
    assert_eq!(image::target_size(size(4000.0, 3000.0), 1920.0, 0.0, 0.0), size(1920.0, 1440.0));
    assert_eq!(image::target_size(size(800.0, 600.0), 1920.0, 0.0, 0.0), size(800.0, 600.0));
    assert_eq!(image::target_size(size(800.0, 600.0), 0.0, 1600.0, 0.0), size(1600.0, 1200.0));
    assert_eq!(image::target_size(size(800.0, 600.0), 0.0, 100.0, 100.0), size(100.0, 100.0));
}

#[test]
fn bmp_and_ico_bytes() {
    let bmp = image::encode_bmp(&[0, 0, 0, 0, 255, 0, 0, 255], 1, 2, [0, 0, 255]);
    assert_eq!(bmp.len(), 54 + 4 * 2);
    assert_eq!(&bmp[..2], b"BM");
    assert_eq!(bmp[54..57], [0, 0, 255]);
    assert_eq!(bmp[58..61], [255, 0, 0]);
    let ico = image::encode_ico(&[(16, vec![1, 2, 3]), (256, vec![4, 5])]);
    assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 2);
    assert_eq!((ico[6], ico[22]), (16, 0));
    assert_eq!(u32::from_le_bytes([ico[18], ico[19], ico[20], ico[21]]), 38);
    assert_eq!(ico[38..], [1, 2, 3, 4, 5]);
}

#[test]
fn a_gif_adds_up_its_delays() {
    let gif = |delays: &[u16]| {
        let mut out = vec![0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0, 0, 0, 0];
        for d in delays {
            out.extend([0x21, 0xf9, 4, 0, (d & 0xff) as u8, (d >> 8) as u8, 0, 0]);
            out.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 0x01, 0]);
        }
        out.push(0x3b);
        out
    };
    assert!((image::gif_duration(&gif(&[10, 20, 30])).unwrap() - 0.6).abs() < 1e-9);
    assert!((image::gif_duration(&gif(&[0, 1, 5])).unwrap() - 0.25).abs() < 1e-9);
    assert_eq!(image::gif_duration(&gif(&[10])), None);
    assert_eq!(image::gif_duration(&[1, 2, 3]), None);
}

#[test]
fn data_between_json_yaml_and_toml() {
    let d = Settings::default().data;
    let ok = |t: &str| Ok::<_, data::Failure>(t.to_owned());
    assert_eq!(data::convert(r#"{"a":1,"b":[true]}"#, "x.json", "yaml", &d), ok("a: 1\nb:\n  - true\n"));
    assert_eq!(data::convert("a: 1\n", "x.yml", "toml", &d).unwrap().trim(), "a = 1");
    assert_eq!(data::convert("[1]", "x.json", "toml", &d), Err(data::Failure::TomlRoot));
    assert!(matches!(data::convert("{", "x.json", "yaml", &d), Err(data::Failure::Parse(_))));
}

#[test]
fn data_to_and_from_csv() {
    let d = Settings::default().data;
    let ok = |t: &str| Ok::<_, data::Failure>(t.to_owned());
    assert_eq!(
        data::convert("name;age\nAda;36\n", "p.csv", "json", &d),
        ok("[\n  {\n    \"name\": \"Ada\",\n    \"age\": 36\n  }\n]\n")
    );
    assert_eq!(data::convert(r#"{"people":[{"n":"A"},{"n":"B"}]}"#, "p.json", "csv", &d), ok("n\r\nA\r\nB"));
    assert_eq!(data::convert(r#"{"a":1}"#, "p.json", "csv", &d), Err(data::Failure::CsvShape));
    let line = settings::Data { indent: 0, ..d.clone() };
    assert_eq!(data::convert(r#"{"a":1}"#, "p.json", "json", &line), ok(r#"{"a":1}"#));
    for (cell, kept) in [
        ("=HYPERLINK(\"x\")", false),
        ("@SUM(A1)", false),
        ("+cmd", false),
        ("\t=1", false),
        ("-5", true),
        ("+1.5e3", true),
        ("plain", true),
    ] {
        assert_eq!(data::guard_cell(cell) == cell, kept, "{cell:?}");
    }
    let json = r#"[{"a":"=1+1","b":-2}]"#;
    assert_eq!(data::convert(json, "p.json", "csv", &d), ok("a,b\r\n'=1+1,-2"));
    let free = settings::Data { csv_guard: false, ..d };
    assert_eq!(data::convert(json, "p.json", "csv", &free), ok("a,b\r\n=1+1,-2"));
}

#[test]
fn a_size_shared_between_picture_and_sound() {
    assert_eq!(sizes::fit_video(10_000_000.0, 60.0, 128.0, true), Some((1151.0, 128.0)));
    assert_eq!(sizes::fit_video(10_000_000.0, 60.0, 128.0, false), Some((1279.0, 0.0)));
    assert_eq!(sizes::fit_video(1_000_000.0, 60.0, 128.0, true), Some((104.0, 24.0)));
    assert_eq!(sizes::fit_video(100_000.0, 60.0, 128.0, true), None);
    assert_eq!(sizes::fit_audio(5_000_000.0, 180.0, 320.0), Some(213.0));
    assert_eq!(sizes::fit_audio(50_000_000.0, 180.0, 320.0), Some(320.0));
    assert_eq!(sizes::fit_audio(100_000.0, 600.0, 320.0), None);
    assert!((sizes::retry_factor(12_000_000.0, 10_000_000.0) - 0.767).abs() < 0.001);
}

#[test]
fn a_gif_walks_down() {
    let base = Settings::default().animation;
    assert_eq!(sizes::animation_step(&base, 1280.0, 0), base);
    let one = sizes::animation_step(&base, 1280.0, 1);
    assert_eq!((one.width, one.fps, one.colors, one.quality), (360.0, 10.0, 256.0, 60.0));
    let three = sizes::animation_step(&base, 1280.0, 3);
    assert_eq!((three.width, three.colors), (202.0, 64.0));
    assert_eq!(sizes::animation_step(&base, 200.0, 1).width, 150.0);
}

#[test]
fn formats_the_compressor_writes_and_sizes_as_written() {
    assert_eq!(sizes::compress_target(Kind::Video, "a.mov"), "mov");
    assert_eq!(sizes::compress_target(Kind::Video, "a.avi"), "mp4");
    assert_eq!(sizes::compress_target(Kind::Audio, "a.flac"), "mp3");
    assert_eq!(sizes::compress_target(Kind::Audio, "a.opus"), "opus");
    assert_eq!(sizes::compress_target(Kind::Image, "a.bmp"), "jpg");
    assert_eq!(sizes::compress_target(Kind::Image, "a.webp"), "webp");
    assert_eq!(sizes::compress_target(Kind::Animation, "a.gif"), "gif");
    assert_eq!(sizes::same_format_target(Kind::Video, "a.wmv"), None);
    assert_eq!(sizes::same_format_target(Kind::Audio, "a.wav"), Some("wav"));
    assert_eq!(sizes::parse_size("8"), Some(8_000_000.0));
    assert_eq!(sizes::parse_size("8 MB"), Some(8_000_000.0));
    assert_eq!(sizes::parse_size("750kb"), Some(750_000.0));
    assert_eq!(sizes::parse_size("1.5 GB"), Some(1_500_000_000.0));
    assert_eq!(sizes::parse_size("0"), None);
    assert_eq!(sizes::parse_size("big"), None);
    assert_eq!(sizes::format_bytes(96.0), "96 B");
    assert_eq!(sizes::format_bytes(812.0 * 1024.0), "812 KB");
    assert_eq!(sizes::format_bytes(1.4 * 1024.0 * 1024.0), "1.4 MB");
}

fn input(name: &str, data: &[u8]) -> archive::Input {
    archive::Input { name: name.into(), data: data.to_vec(), mtime: 0.0, local: archive::Stamp::default() }
}

#[test]
fn archives_round_trip() {
    let text = b"hello hello hello hello hello hello";
    let files = [input("a.txt", text), input("a.txt", text), input("x/y.txt", text)];
    let built = archive::build(&files, "zip", 9, "archive.zip").unwrap();
    let zip = &built[0].1;
    assert_eq!(built[0].0, "archive.zip");
    // The first entry's header, its name and its data.
    assert_eq!(zip[..4], [0x50, 0x4b, 3, 4]);
    let packed = u32::from_le_bytes(zip[18..22].try_into().unwrap()) as usize;
    assert_eq!(&zip[30..35], b"a.txt");
    assert_eq!(miniz_oxide::inflate::decompress_to_vec(&zip[35..35 + packed]).unwrap(), text);
    assert_eq!(u32::from_le_bytes(zip[14..18].try_into().unwrap()), archive::crc32(text));
    let names = String::from_utf8_lossy(zip);
    assert!(names.contains("a (2).txt") && names.contains("x_y.txt"));
    assert_eq!(archive::crc32(b"123456789"), 0xcbf4_3926);
    let gz = &archive::build(&[input("a.txt", text)], "gzip", 6, "").unwrap()[0];
    assert_eq!(gz.0, "a.txt.gz");
    assert!(gz.1.len() < text.len() + 20);
    assert_eq!(miniz_oxide::inflate::decompress_to_vec(&gz.1[16..gz.1.len() - 8]).unwrap(), text);
    let zz = &archive::build(&[input("a", text)], "zlib", 6, "").unwrap()[0];
    assert_eq!(miniz_oxide::inflate::decompress_to_vec_zlib(&zz.1).unwrap(), text);
    let raw = &archive::build(&[input("a", text)], "deflate", 0, "").unwrap()[0];
    assert_eq!(miniz_oxide::inflate::decompress_to_vec(&raw.1).unwrap(), text);
}

#[test]
fn entry_names_cannot_climb_out() {
    assert_eq!(archive::safe_entry_name("../../etc/passwd"), ".._.._etc_passwd");
    assert_eq!(archive::safe_entry_name(".."), "file");
    assert_eq!(archive::safe_entry_name("  "), "file");
    assert_eq!(archive::safe_entry_name("C:\\a\u{0}b\nc.txt"), "C__abc.txt");
    assert_eq!(archive::safe_entry_name("a<b>|?.png"), "a_b___.png");
    let long = archive::safe_entry_name(&format!("{}.jpeg", "x".repeat(300)));
    assert!(long.len() == 200 && long.ends_with(".jpeg"));
    let mut taken = ["b".to_owned()].into_iter().collect();
    assert_eq!(archive::unique_name("b", &mut taken), "b (2)");
}

#[test]
fn a_crop_is_held_fitted_and_dragged() {
    let c = |x, y, w, h| Crop { x, y, w, h };
    assert_eq!(crop::clamp(c(0.9, -0.2, 0.5, 0.001)), c(0.5, 0.0, 0.5, 0.02));
    assert!(crop::is_full(None) && !crop::is_full(Some(c(0.0, 0.0, 0.99, 1.0))));
    let square = crop::fit_aspect(crop::FULL, 1.0, 16.0 / 9.0);
    assert_eq!(square, c(0.2188, 0.0, 0.5625, 1.0));
    assert_eq!(crop::pixels(square, 1600.0, 900.0), crop::Pixels { x: 350.0, y: 0.0, width: 900.0, height: 900.0 });
    let start = c(0.25, 0.25, 0.5, 0.5);
    assert_eq!(crop::drag(start, Handle::Se, 0.1, 0.05, None, 1.0), c(0.25, 0.25, 0.6, 0.55));
    assert_eq!(crop::drag(start, Handle::Nw, -0.5, -0.5, None, 1.0), c(0.0, 0.0, 0.75, 0.75));
    assert_eq!(crop::drag(start, Handle::Move, 0.5, 0.0, None, 1.0), c(0.5, 0.25, 0.5, 0.5));
    assert_eq!(crop::drag(start, Handle::Se, 0.2, 0.05, Some(1.0), 1.0), c(0.25, 0.25, 0.7, 0.7));
    assert_eq!(
        crop::pixels(c(0.999, 0.999, 0.02, 0.02), 10.0, 10.0),
        crop::Pixels { x: 9.0, y: 9.0, width: 1.0, height: 1.0 }
    );
}

const PQ: Info = Info { transfer: Transfer::Pq, peak: Some(1000.0) };
const HLG: Info = Info { transfer: Transfer::Hlg, peak: None };

#[test]
fn hdr_follows_the_published_curves() {
    let near = |a: f64, b: f64, e: f64| assert!((a - b).abs() < e, "{a} {b}");
    near(hdr::nits_to_pq(100.0), 0.508, 0.001);
    near(hdr::nits_to_pq(203.0), 0.5807, 0.001);
    near(hdr::nits_to_pq(1000.0), 0.7518, 0.001);
    near(hdr::pq_to_nits(hdr::nits_to_pq(203.0)), 203.0, 1e-6);
    near(hdr::hlg_to_scene(0.5), 1.0 / 12.0, 1e-6);
    near(hdr::hlg_to_scene(1.0), 1.0, 1e-5);
    for nits in [0.0, 1.0, 10.0, 50.0, 85.0] {
        near(hdr::roll_off(nits, 1000.0), nits, 1e-6);
    }
    near(hdr::roll_off(1000.0, 1000.0), hdr::REFERENCE_WHITE, 0.001);
    let mut last = -1.0;
    for i in 0..=200 {
        let out = hdr::roll_off(f64::from(i) * 5.0, 1000.0);
        assert!(out > last);
        last = out;
    }
    let grey = |s: f64, info| hdr::to_sdr([s, s, s], info)[0];
    for (info, white, max) in [(PQ, 0.5807, 0.7518), (HLG, 0.75, 1.0)] {
        assert_eq!(grey(0.0, info), 0.0);
        assert!(grey(white, info) > 0.85 && grey(max, info) > 0.99);
    }
    near(grey(hdr::nits_to_pq(0.18 * hdr::REFERENCE_WHITE), PQ), 0.18_f64.powf(1.0 / 2.2), 0.01);
    let [r, g, b] = hdr::to_sdr([0.5, 0.5, 0.5], PQ);
    assert!((r - g).abs() < 0.002 && (g - b).abs() < 0.002);
    for pure in [[0.75, 0.0, 0.0], [0.0, 0.75, 0.0], [0.0, 0.0, 0.75], [1.0, 1.0, 0.0]] {
        assert!(hdr::to_sdr(pure, PQ).iter().all(|c| (0.0..=1.0).contains(c)));
    }
    let red = hdr::to_sdr([0.6, 0.1, 0.1], PQ);
    assert!(red[0] > red[1].max(red[2]) * 2.0);
    let cube = hdr::cube(HLG);
    let lines: Vec<&str> = cube.trim().split('\n').collect();
    assert_eq!((lines[0], lines.len()), ("LUT_3D_SIZE 33", 1 + 33 * 33 * 33));
    assert_eq!(lines[1], "0.00000 0.00000 0.00000");
    let [x, y, z] = hdr::to_sdr([1.0, 0.0, 0.0], HLG);
    assert_eq!(lines[33], format!("{x:.5} {y:.5} {z:.5}"));
}

#[test]
fn an_hdr_plan() {
    let vf =
        |args: &[String]| args[args.iter().position(|a| a == "-vf" || a == "-filter_complex").unwrap() + 1].clone();
    let job = |info| Job { remove_hdr: Some(info), ..Job::default() };
    let s = with(|s| s.video.resolution = 720.0);
    let p = args::plan(Kind::Video, "mov", "mp4", &s, &job(HLG));
    assert_eq!(p.extra.as_ref().unwrap().name, "hdr.cube");
    let chain = vf(&p.args);
    assert!(chain.starts_with("scale='if") && chain.contains("lut3d=file=hdr.cube"));
    assert!(chain.ends_with("setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709"));
    let d = Settings::default();
    let gif = vf(&args::plan(Kind::Video, "mov", "gif", &d, &job(PQ)).args);
    assert!(gif.contains("lut3d") && gif.contains("split[a][b]"));
    assert!(vf(&args::plan(Kind::Video, "mov", "frame", &d, &job(PQ)).args).contains("lut3d"));
    let s = with(|s| s.frames.fps = 0.0);
    let all = args::plan(Kind::Video, "mov", "frames-png", &s, &job(PQ)).args;
    assert!(has(&all, &["passthrough"]) && vf(&all).contains("lut3d"));
    let copy = with(|s| s.video.codec = "copy".into());
    assert!(!args::redraws_picture("mp4", &copy, false));
    assert!(args::redraws_picture("gif", &copy, false));
    for p in [
        args::plan(Kind::Video, "mov", "mp4", &copy, &job(PQ)),
        args::plan(Kind::Video, "mov", "mov", &d, &Job { fast_cut: true, ..job(PQ) }),
        args::plan(Kind::Video, "mov", "mp3", &d, &job(PQ)),
        args::plan(Kind::Video, "mov", "mp4", &d, &Job::default()),
    ] {
        assert!(p.extra.is_none() && !p.args.join(" ").contains("lut3d"));
    }
}

#[test]
fn hdr_is_found_in_the_header() {
    let bytes = |parts: &[&[u8]]| parts.concat();
    let colr = |transfer: u8| bytes(&[b"colrnclx", &[0, 9, 0, transfer, 0, 9, 0]]);
    let hvcc = |depth: u8| bytes(&[b"hvcC", &[0; 17], &[0xf8 | depth]]);
    let moov = |parts: &[&[u8]]| hdr_detect::from_moov(&bytes(parts));
    let hdr = |transfer, peak| Check::Hdr(Info { transfer, peak });
    assert_eq!(moov(&[&colr(18), &hvcc(2)]), hdr(Transfer::Hlg, None));
    assert_eq!(moov(&[&hvcc(2), &colr(16), b"clli", &[0x05, 0xdc, 0, 100]]), hdr(Transfer::Pq, Some(1500.0)));
    let peak = 40_000_000u32.to_be_bytes();
    assert_eq!(moov(&[&colr(16), b"mdcv", &[0; 16], &peak, &50u32.to_be_bytes()]), hdr(Transfer::Pq, Some(4000.0)));
    assert_eq!(moov(&[&colr(1), &hvcc(2)]), Check::Sdr);
    assert_eq!(moov(&[b"avcC", &[1, 100, 0, 40]]), Check::Sdr);
    assert_eq!(moov(&[b"avcC", &[1, 110, 0, 40]]), Check::Unknown);
    assert_eq!(moov(&[&hvcc(0)]), Check::Sdr);
    assert_eq!(moov(&[&hvcc(2)]), Check::Unknown);
    let mkv = |parts: &[&[u8]]| {
        let inner = bytes(parts);
        let file = bytes(&[
            &[0x1a, 0x45, 0xdf, 0xa3],
            &[0; 12],
            &inner,
            &[0; 24],
            &[0x1f, 0x43, 0xb6, 0x75],
            &[0x55, 0xba, 0x81, 16],
        ]);
        hdr_detect::from_matroska(&file)
    };
    assert_eq!(mkv(&[&[0x55, 0xba, 0x81, 16], &[0x55, 0xbc, 0x82, 0x03, 0xe8]]), hdr(Transfer::Pq, Some(1000.0)));
    assert_eq!(mkv(&[&[0x55, 0xba, 0x81, 18]]), hdr(Transfer::Hlg, None));
    assert_eq!(mkv(&[b"V_VP8"]), Check::Sdr);
    assert_eq!(mkv(&[b"V_MPEG4/ISO/AVC", &[0x63, 0xa2, 0xa0, 1, 100]]), Check::Sdr);
    assert_eq!(mkv(&[b"V_MPEGH/ISO/HEVC", &[0x63, 0xa2, 0x40, 0x70], &[0; 17], &[0xfa]]), Check::Unknown);
    assert_eq!(
        hdr_detect::mp4_box(&[0, 0, 0, 16, b'm', b'o', b'o', b'v', 0, 0, 0, 0, 0, 0, 0, 0], 100.0),
        Some((16.0, true))
    );
}
