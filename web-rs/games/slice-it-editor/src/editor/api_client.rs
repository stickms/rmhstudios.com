//! The page's half of the chart API (`api-client.ts`): each call as a [`Request`] for `Cx::ask`, and what comes back.
//! Opening a song is [`song_request`], then [`seed_request`], then [`to_load_payload`].

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::api_schemas::{ChartDto, ChartRevisionDto, RevisionKind};
use super::commands::sort_notes;
use super::store::{ChartIds, EditorLoadPayload, EditorSong, empty_charts};
use super::types::{DIFFICULTIES, Slice, SvPoint, TimingPoint, to_editor_notes};
use crate::engine::types::SliceSong;

/// How many versions the panel lists.
pub const VERSIONS_LIMIT: u32 = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: &'static str,
    pub path: String,
    pub body: Option<String>,
    /// Must outlive the page (the save on the way out).
    pub keepalive: bool,
}

/// `encodeURIComponent`.
fn encode(part: &str) -> String {
    let mut out = String::new();
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn get(path: String) -> Request {
    Request { method: "GET", path, body: None, keepalive: false }
}

pub fn song_request(song_id: &str) -> Request {
    get(format!("/api/slice-it/songs/{}", encode(song_id)))
}

/// Makes, or fetches, the author's four charts.
pub fn seed_request(song_id: &str) -> Request {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Body<'a> {
        song_id: &'a str,
        keys: u32,
    }
    Request {
        method: "POST",
        path: "/api/slice-it/charts".to_owned(),
        body: kit::json::write(&Body { song_id, keys: 2 }),
        keepalive: false,
    }
}

/// The charts of the seed's answer.
pub fn read_seed(body: &str) -> Option<Vec<ChartDto>> {
    #[derive(Deserialize)]
    struct Seeded {
        charts: Vec<ChartDto>,
    }
    kit::json::read::<Seeded>(body).map(|seeded| seeded.charts)
}

pub fn to_load_payload(song: &SliceSong, dtos: &[ChartDto]) -> EditorLoadPayload {
    let keys = dtos.first().map_or(2, |dto| dto.keys);
    let mut charts = empty_charts(keys);
    let mut chart_ids = ChartIds::default();
    let mut chart_status: [String; 4] = std::array::from_fn(|_| "draft".to_owned());
    for difficulty in DIFFICULTIES {
        let Some(dto) = dtos.iter().find(|c| c.difficulty == difficulty) else { continue };
        chart_ids[difficulty as usize] = Some(dto.id.clone());
        chart_status[difficulty as usize].clone_from(&dto.status);
        let chart = &mut charts[difficulty];
        chart.keys = dto.keys;
        chart.name.clone_from(&dto.name);
        let notes = dto.notes.as_deref().unwrap_or_default();
        chart.notes = Rc::new(sort_notes(to_editor_notes(notes, dto.is_generated)));
        chart.rating = dto.rating;
    }
    let first = dtos.first();
    EditorLoadPayload {
        song: EditorSong {
            id: song.id.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            duration: song.duration,
            bpm: if song.bpm == 0.0 || song.bpm.is_nan() { 120.0 } else { song.bpm },
            audio_url: song.audio_url.clone(),
        },
        keys,
        charts,
        chart_ids,
        chart_status,
        timing_points: first.and_then(|d| d.timing_points.clone()).unwrap_or_default(),
        sv_points: first.and_then(|d| d.sv_points.clone()).unwrap_or_default(),
    }
}

fn chart_path(chart_id: &str) -> String {
    format!("/api/slice-it/charts/{}", encode(chart_id))
}

/// `public` or `draft`. A 422 carries the blocking lint issues.
pub fn publish_request(chart_id: &str, status: &str) -> Request {
    #[derive(Serialize)]
    struct Body<'a> {
        status: &'a str,
    }
    Request { method: "POST", path: chart_path(chart_id), body: kit::json::write(&Body { status }), keepalive: false }
}

pub struct SaveChartInput<'a> {
    pub chart_id: &'a str,
    pub notes: Vec<Slice>,
    /// Sent with every write: they live on each chart row and are replaced whole.
    pub timing_points: Option<&'a [TimingPoint]>,
    pub sv_points: Option<&'a [SvPoint]>,
    pub kind: RevisionKind,
    /// A saved version's name; only with `Manual`.
    pub label: Option<&'a str>,
    pub keepalive: bool,
}

pub fn save_request(input: &SaveChartInput) -> Request {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Body<'a> {
        notes: &'a [Slice],
        kind: RevisionKind,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        timing_points: Option<&'a [TimingPoint]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sv_points: Option<&'a [SvPoint]>,
    }
    let body = Body {
        notes: &input.notes,
        kind: input.kind,
        label: input.label.filter(|l| !l.is_empty()),
        timing_points: input.timing_points,
        sv_points: input.sv_points,
    };
    Request {
        method: "PATCH",
        path: chart_path(input.chart_id),
        body: kit::json::write(&body),
        keepalive: input.keepalive,
    }
}

pub fn list_revisions_request(chart_id: &str, limit: u32) -> Request {
    get(format!("{}/revisions?limit={limit}", chart_path(chart_id)))
}

pub fn read_revisions(body: &str) -> Option<Vec<ChartRevisionDto>> {
    #[derive(Deserialize)]
    struct Listed {
        revisions: Vec<ChartRevisionDto>,
    }
    kit::json::read::<Listed>(body).map(|listed| listed.revisions)
}

/// Answered by a `ChartRevisionDetailDto`.
pub fn revision_request(chart_id: &str, revision_id: &str) -> Request {
    get(format!("{}/revisions/{}", chart_path(chart_id), encode(revision_id)))
}

/// Answered by a `ChartMissesDto`; the author only.
pub fn misses_request(chart_id: &str) -> Request {
    get(format!("{}/misses", chart_path(chart_id)))
}

/// A refused call's words (`ChartApiError`): the server's own, or the status.
pub fn error_message(status: u16, body: &str) -> String {
    #[derive(Deserialize)]
    struct Refused {
        error: String,
    }
    match kit::json::read::<Refused>(body) {
        Some(refused) if !refused.error.is_empty() => refused.error,
        _ => format!("Request failed ({status})"),
    }
}
