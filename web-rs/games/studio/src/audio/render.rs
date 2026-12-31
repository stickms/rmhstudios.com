//! The offline mixdown (`export/render.ts`): the plan into an `OfflineAudioContext`.

use std::collections::BTreeMap;

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioBuffer, BaseAudioContext, OfflineAudioContext};

use super::plan::plan;
use super::voices::{master, play_hits, play_sample, strip};
use crate::engine::app::RenderJob;
use crate::engine::export::{EXPORT_CHANNELS, audible_tracks, encode_wav};

/// The mix as a WAV file. A sample that is not there is silent, as in the TypeScript.
pub(crate) async fn render(
    job: &RenderJob,
    sample_rate: f64,
    buffers: &BTreeMap<String, AudioBuffer>,
) -> Result<Vec<u8>, JsValue> {
    let frames = (job.range.duration_seconds * sample_rate) as u32;
    let offline = OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(
        EXPORT_CHANNELS,
        frames.max(1),
        sample_rate as f32,
    )?;
    let ctx: &BaseAudioContext = offline.unchecked_ref();
    let tracks = audible_tracks(&job.tracks);
    let all = plan(&tracks, &job.clips, &job.patterns, job.bpm, &job.range);
    let master = master(ctx, job.master_volume)?;
    let strips = tracks.iter().map(|t| strip(ctx, &master, t.volume, t.pan)).collect::<Result<Vec<_>, _>>()?;
    play_hits(ctx, &strips, &all)?;
    for sample in &all.samples {
        if let Some(buffer) = buffers.get(&sample.buffer_id) {
            play_sample(ctx, &strips[sample.track], buffer, sample)?;
        }
    }
    let rendered: AudioBuffer = JsFuture::from(offline.start_rendering()?).await?.unchecked_into();
    let channels = (0..EXPORT_CHANNELS)
        .map(|i| rendered.get_channel_data(i.min(rendered.number_of_channels() - 1)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(encode_wav(&channels, sample_rate as u32, job.bit_depth))
}
