//! The pure rules of a project: what the schema accepts (`project-schema.ts`), when it is saved
//! (`project-session.ts`), account links, earlier versions (`project-history.ts`) and sharing (`share.ts`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::types::*;

pub const MAX_CLOUD_PROJECTS: u32 = 25;
pub const MAX_PROJECT_BYTES: usize = 1_048_576;
pub const MAX_PROJECT_NAME: usize = 80;
pub const MAX_BEAT: f64 = 1_000_000.0;
pub const AUTOSAVE_IDLE_MS: f64 = 30_000.0;
pub const MAX_LIVE_SHARES: u32 = 20;
pub const MAX_VERSIONS_PER_PROJECT: usize = 20;
pub const MAX_CLOUD_LIST_NAME: usize = MAX_PROJECT_NAME;

/// JavaScript's `String.length`.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The first `max` UTF-16 units (`slice(0, max)`), whole characters only.
pub fn cut(text: &str, max: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect()
}

fn is_id(id: &str) -> bool {
    (1..=128).contains(&units(id))
}
fn is_beat(beat: f64) -> bool {
    (0.0..=MAX_BEAT).contains(&beat)
}

/// `midiNoteSchema`.
pub fn valid_note(n: &MidiNote) -> bool {
    is_id(&n.id)
        && (0..=127).contains(&n.pitch)
        && (-MAX_BEAT..=MAX_BEAT).contains(&n.start_beat)
        && is_beat(n.duration_beats)
        && (0.0..=127.0).contains(&n.velocity)
}

/// `clipSchema`: the clip with only the fields its kind has, or None when it is not one.
pub fn checked_clip(c: &Clip) -> Option<Clip> {
    let base = is_id(&c.id)
        && is_id(&c.track_id)
        && units(&c.name) <= 200
        && is_beat(c.start_beat)
        && is_beat(c.duration_beats)
        && units(&c.color) <= 40;
    if !base {
        return None;
    }
    let mut out = Clip {
        id: c.id.clone(),
        track_id: c.track_id.clone(),
        kind: c.kind,
        name: c.name.clone(),
        start_beat: c.start_beat,
        duration_beats: c.duration_beats,
        color: c.color.clone(),
        ..Clip::default()
    };
    match c.kind {
        ClipType::Audio => {
            out.buffer_id = Some(c.buffer_id.clone().filter(|b| units(b) <= 128)?);
            out.sample_offset = Some(c.sample_offset.filter(|b| is_beat(*b))?);
            out.fade_in_beats = Some(c.fade_in_beats.filter(|b| is_beat(*b))?);
            out.fade_out_beats = Some(c.fade_out_beats.filter(|b| is_beat(*b))?);
        }
        ClipType::Midi => {
            out.notes = Some(c.notes.clone().filter(|n| n.len() <= 50_000 && n.iter().all(valid_note))?);
        }
        ClipType::Automation => {
            out.automation_param = Some(c.automation_param.clone().filter(|p| units(p) <= 128)?);
            out.breakpoints = Some(c.breakpoints.clone().filter(|points| {
                points.len() <= 20_000 && points.iter().all(|p| is_beat(p.beat) && (0.0..=1.0).contains(&p.value))
            })?);
        }
        ClipType::Pattern => out.pattern_id = Some(c.pattern_id.clone().filter(|p| is_id(p))?),
    }
    Some(out)
}

// ─── Change tracking ────────────────────────────────────────────────────────

/// Counts changes and remembers how many of them the last local save covered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeClock {
    pub change_count: u32,
    pub saved_change_count: u32,
    pub last_change_at: Option<f64>,
}

impl ChangeClock {
    pub fn record_change(&mut self, now: f64) {
        self.change_count += 1;
        self.last_change_at = Some(now);
    }
    pub fn record_saved(&mut self, covered: u32) {
        self.saved_change_count = self.saved_change_count.max(covered);
    }
    pub fn mark_pristine(&mut self) {
        self.saved_change_count = self.change_count;
        self.last_change_at = None;
    }
    pub fn is_dirty(&self) -> bool {
        self.change_count != self.saved_change_count
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Autosave {
    Idle,
    Wait(f64),
    Save,
}

pub fn autosave_decision(clock: &ChangeClock, now: f64) -> Autosave {
    match clock.last_change_at {
        Some(at) if clock.is_dirty() => {
            let remaining = at + AUTOSAVE_IDLE_MS - now;
            if remaining > 0.0 { Autosave::Wait(remaining) } else { Autosave::Save }
        }
        _ => Autosave::Idle,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveState {
    Saved,
    Unsaved,
    Saving,
    Error,
}

pub fn derive_save_state(dirty: bool, saving: bool, failed: bool) -> SaveState {
    if saving {
        SaveState::Saving
    } else if failed {
        SaveState::Error
    } else if dirty {
        SaveState::Unsaved
    } else {
        SaveState::Saved
    }
}

/// A name the member typed, or None when it is empty or too long.
pub fn normalize_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    (1..=MAX_PROJECT_NAME).contains(&units(name)).then(|| name.to_owned())
}

/// Distinct samples the audio clips use that are not on this device.
pub fn count_missing_samples(clips: &Clips, available: &[String]) -> usize {
    let mut missing: Vec<&str> = Vec::new();
    for clip in clips.iter().filter(|c| c.kind == ClipType::Audio) {
        let id = clip.buffer_id.as_deref().unwrap_or("");
        if !id.is_empty() && !available.iter().any(|a| a == id) && !missing.contains(&id) {
            missing.push(id);
        }
    }
    missing.len()
}

// ─── Account links ──────────────────────────────────────────────────────────

/// Which local projects have a copy on the account, and the revision this device last synced.
pub type CloudLinks = BTreeMap<String, u32>;

/// A malformed value reads as no links.
pub fn parse_cloud_links(raw: Option<&str>) -> CloudLinks {
    use kit::json::{Loose, read};
    let all = raw.and_then(read::<BTreeMap<String, Loose>>).unwrap_or_default();
    all.into_iter()
        .filter_map(|(id, v)| Some((id, v.number.filter(|n| n.fract() == 0.0 && *n >= 1.0)? as u32)))
        .collect()
}

// ─── Sharing ────────────────────────────────────────────────────────────────

/// 22 base64url characters.
pub fn is_share_token(token: &str) -> bool {
    token.len() == 22 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn count_audio_clips(clips: &Clips) -> usize {
    clips.iter().filter(|c| c.kind == ClipType::Audio).count()
}

/// The raw `share` of a query string (at most 64 characters).
pub fn extract_share_param(search: &str) -> Option<String> {
    let value = search.trim_start_matches('?').split('&').find_map(|p| p.strip_prefix("share="))?;
    (!value.is_empty() && value.len() <= 64).then(|| value.to_owned())
}

/// A project of the opener's own from a shared snapshot: fresh project, track and clip ids.
pub fn copy_from_share(
    data: &Project,
    name: Option<&str>,
    now: f64,
    mut mint: impl FnMut() -> String,
    audio_track_name: impl Fn(u32) -> String,
) -> Project {
    let track_ids: Vec<(String, String)> = data.tracks.iter().map(|t| (t.id.clone(), mint())).collect();
    let clip_ids: Vec<(String, String)> = data.clips.iter().map(|c| (c.id.clone(), mint())).collect();
    let mapped = |ids: &[(String, String)], id: &str| {
        ids.iter().find(|(old, _)| old == id).map_or_else(|| id.to_owned(), |(_, new)| new.clone())
    };
    let mut unnamed = 0;
    let tracks = data
        .tracks
        .iter()
        .map(|t| {
            let mut t = t.clone();
            if t.kind == TrackType::Audio && t.name.trim().is_empty() {
                unnamed += 1;
                t.name = audio_track_name(unnamed);
            }
            t.id = mapped(&track_ids, &t.id);
            t.clip_ids = t.clip_ids.iter().map(|c| mapped(&clip_ids, c)).collect();
            t
        })
        .collect();
    let clips = data
        .clips
        .iter()
        .map(|c| Clip { id: mapped(&clip_ids, &c.id), track_id: mapped(&track_ids, &c.track_id), ..c.clone() })
        .collect();
    Project {
        id: mint(),
        name: name.map_or_else(|| data.name.clone(), str::to_owned),
        tracks,
        clips,
        created_at: now,
        updated_at: now,
        ..data.clone()
    }
}
