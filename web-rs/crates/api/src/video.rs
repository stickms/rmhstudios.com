//! `lib/video-optimize.server.ts`: an uploaded clip made into H.264 and AAC in an MP4 by ffmpeg, without the metadata
//! that says where it was filmed, and a still of it.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use bytes::Bytes;

use crate::fail::Fail;

pub struct Video {
    pub data: Bytes,
    pub content_type: &'static str,
    pub extension: &'static str,
    /// A JPEG of the clip at about a second.
    pub poster: Option<Bytes>,
}

/// Longer than this and it is not coming.
const PATIENCE: Duration = Duration::from_secs(15 * 60);

fn setting(name: &str, usual: &str) -> String {
    std::env::var(name).ok().filter(|value| !value.is_empty()).unwrap_or_else(|| usual.to_owned())
}

async fn ffmpeg(arguments: &[&str]) -> Result<(), Fail> {
    let mut command = tokio::process::Command::new(setting("FFMPEG_PATH", "ffmpeg"));
    command.args(["-hide_banner", "-loglevel", "error"]).args(arguments);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    let status = tokio::time::timeout(PATIENCE, command.status()).await.map_err(Fail::broke)?.map_err(Fail::broke)?;
    if status.success() { Ok(()) } else { Err(Fail::broke(format!("ffmpeg exited with {status}"))) }
}

async fn work(folder: &Path, input: Bytes) -> Result<Video, Fail> {
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let (from, to, still) = (path("in"), path("out.mp4"), path("poster.jpg"));
    tokio::fs::write(&from, input).await.map_err(Fail::broke)?;
    let largest: u32 = setting("ALBUM_VIDEO_MAX_DIM", "1280").parse().unwrap_or(1280);
    let scale = format!("scale=w={largest}:h={largest}:force_original_aspect_ratio=decrease:force_divisible_by=2");
    let (crf, sound) = (setting("ALBUM_VIDEO_CRF", "28"), setting("ALBUM_VIDEO_AUDIO_BITRATE", "128k"));
    ffmpeg(&[
        "-i",
        &from,
        "-map_metadata",
        "-1",
        "-vf",
        &scale,
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        &crf,
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        &sound,
        "-movflags",
        "+faststart",
        "-y",
        &to,
    ])
    .await?;
    let data = tokio::fs::read(&to).await.map_err(Fail::broke)?.into();
    let frame = ["-i", &to, "-frames:v", "1", "-q:v", "3", "-y", &still];
    let at_a_second: Vec<&str> = ["-ss", "1"].into_iter().chain(frame).collect();
    // A clip shorter than a second has its first frame.
    let taken = ffmpeg(&at_a_second).await.is_ok() && tokio::fs::metadata(&still).await.is_ok();
    let taken = taken || ffmpeg(&frame).await.is_ok();
    let poster = if taken { tokio::fs::read(&still).await.ok().map(Bytes::from) } else { None };
    Ok(Video { data, content_type: "video/mp4", extension: ".mp4", poster })
}

/// `compressVideo`. An error where ffmpeg is missing or cannot read it: keep the original then, as Node does.
pub async fn compress(input: Bytes) -> Result<Video, Fail> {
    let folder = std::env::temp_dir().join(format!("album-vid-{}", crate::id::hex::<16>()));
    tokio::fs::create_dir(&folder).await.map_err(Fail::broke)?;
    let done = work(&folder, input).await;
    let _ = tokio::fs::remove_dir_all(&folder).await;
    done
}
