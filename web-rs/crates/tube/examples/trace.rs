//! Answers the questions of `scripts/web-rs/tube-traces.ts`: one JSON array of `[rule, arguments]` in, one array of
//! answers out, so that each pure rule can be held beside the TypeScript it was ported from.

use std::collections::HashSet;
use std::io::{Read, Write};

use indexmap::IndexMap;
use serde_json::{Value, json};
use site_tube::pure::media::{self, Live, Parsed};
use site_tube::pure::party::{self, Choice, Pick};
use site_tube::pure::sync::{Mode, VideoState};
use site_tube::pure::{bingo, limit, playlist, slow, subtitles, sync, text};
use site_tube::schema::{self, Command};
use site_tube::{probe, ssrf};

fn parsed(media: &Parsed) -> Value {
    let live = match media.live_hint {
        Live::Live => "live",
        Live::Vod => "vod",
        Live::Unknown => "unknown",
    };
    json!({
        "mediaType": media.media_type, "url": media.url, "id": media.id, "liveHint": live,
        "thumbnailUrl": media.thumbnail_url, "label": media.label,
    })
}

fn thrown() -> Value {
    json!({ "thrown": true })
}

fn choice(value: &Value) -> Option<Choice> {
    match value.as_str() {
        Some("yes") => Some(Choice::Yes),
        Some("no") => Some(Choice::No),
        _ => None,
    }
}

/// What the schema made of a payload, where it changes what it was given.
fn made(command: &Command) -> Value {
    match command {
        Command::QueueAdd { url, .. } => json!(url),
        Command::Chat { content, .. } => json!(content),
        Command::PredictOpen(question) => json!(question),
        _ => Value::Null,
    }
}

fn answer(rule: &str, a: &[Value]) -> Value {
    let s = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or("");
    let f = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let strings = |i: usize| -> Vec<String> {
        a.get(i)
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |list| list.iter().filter_map(Value::as_str).map(str::to_owned).collect())
    };
    match rule {
        "parseMedia" => match media::parse(s(0)) {
            Ok(media) => media.as_ref().map_or(Value::Null, parsed),
            Err(_) => thrown(),
        },
        "startOffset" => json!(media::start_offset(s(0))),
        "playableUrl" => json!(media::playable(s(0))),
        "withStart" => json!(media::with_start(s(0), a.get(1).and_then(Value::as_f64))),
        "parseTimestamp" => json!(media::timestamp(s(0))),
        "classify" => match probe::classify(a[0].as_str()) {
            None => Value::Null,
            Some(None) => json!("unknown"),
            Some(Some(kind)) => json!(kind_name(kind)),
        },
        "sniff" => {
            let bytes: Vec<u8> =
                a[0].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|b| b as u8).collect();
            json!(probe::sniff(&bytes).map(kind_name))
        }
        "probed" => {
            let kind = match s(1) {
                "hls" => probe::Kind::Hls,
                "dash" => probe::Kind::Dash,
                _ => probe::Kind::Progressive,
            };
            match probe::probed(s(0), kind, a[2].as_str()) {
                Ok(media) => parsed(&media),
                Err(_) => thrown(),
            }
        }
        "privateIp" => json!(s(0).parse().map(ssrf::is_private).unwrap_or(false)),
        "sanitize" => json!(text::sanitize(s(0), f(1) as usize)),
        "removedName" => {
            let removed: Vec<Option<String>> = strings(1).into_iter().map(Some).collect();
            json!(text::is_removed_room_name(s(0), &removed))
        }
        "cueText" => json!(subtitles::cue_text(s(0))),
        "validateCues" => {
            let cues: Vec<(f64, f64, String)> = a[0]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    (
                        c["start"].as_f64().unwrap_or(0.0),
                        c["end"].as_f64().unwrap_or(0.0),
                        c["text"].as_str().unwrap_or("").to_owned(),
                    )
                })
                .collect();
            match subtitles::validate(&cues) {
                Ok((cues, _)) => json!({ "ok": true, "cues": cues }),
                Err(reason) => json!({ "ok": false, "reason": match reason {
                    subtitles::Refusal::NoCues => "no_cues",
                    subtitles::Refusal::TooManyCues => "too_many_cues",
                    subtitles::Refusal::TooLarge => "too_large",
                    subtitles::Refusal::Unordered => "unordered",
                    subtitles::Refusal::InvalidCue => "invalid_cue",
                }}),
            }
        }
        "label" => json!(subtitles::label(s(0))),
        "lang" => json!(subtitles::lang(s(0))),
        "card" => json!(bingo::card(&strings(0), s(1), s(2))),
        "verifyBingo" => {
            let called = strings(3);
            let called: HashSet<&str> = called.iter().map(String::as_str).collect();
            json!(bingo::verify(&strings(0), s(1), s(2), &called))
        }
        "settle" => {
            let picks: IndexMap<String, Pick> = a[0]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    let pick =
                        Pick { choice: choice(&p[1]).unwrap_or(Choice::Yes), points: p[2].as_i64().unwrap_or(0) };
                    (p[0].as_str().unwrap_or("").to_owned(), pick)
                })
                .collect();
            json!(party::settle(&picks, choice(&a[1])))
        }
        "mediaKey" => json!(party::media_key(s(0))),
        "plan" => {
            let rows = a[0]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| playlist::Row {
                    url: r["url"].as_str().map(str::to_owned),
                    title: r["title"].as_str().unwrap_or("").to_owned(),
                    duration_ms: r["durationMs"].as_i64().map(|n| n as i32),
                    thumbnail: r["thumbnail"].as_str().map(str::to_owned),
                })
                .collect();
            match playlist::plan(rows, f(1) as usize, f(2) as i64) {
                Err(_) => thrown(),
                Ok((accepted, outcome)) => json!({
                    "accepted": accepted.iter().map(|p| json!({
                        "media": parsed(&p.media), "title": p.title,
                        "durationSec": p.duration_sec, "thumbnailUrl": p.thumbnail_url,
                    })).collect::<Vec<_>>(),
                    "skipped": outcome.skipped, "total": outcome.total, "full": outcome.full,
                }),
            }
        }
        "extrapolate" => {
            let v = &a[0];
            let state = VideoState {
                mode: if v["mode"] == "live" { Mode::Live } else { Mode::Vod },
                playing: v["playing"] == true,
                current_time: v["currentTime"].as_f64().unwrap_or(0.0),
                playback_rate: v["playbackRate"].as_f64().unwrap_or(0.0),
                updated_at: v["updatedAt"].as_i64().unwrap_or(0),
                stalled: v["stalled"] == true,
                rev: 0,
            };
            json!(sync::extrapolate(&state, f(1) as i64))
        }
        // `[cooldownSeconds, [[user, exempt, accountCreatedAt, now], …]]`.
        "slow" => {
            let mut rooms = slow::Rooms::default();
            rooms.set_cooldown("r", f(0) as i64);
            let gate = rooms.gate("r");
            json!(
                a[1].as_array()
                    .into_iter()
                    .flatten()
                    .map(|m| {
                        let verdict = gate.attempt(
                            m[0].as_str().unwrap_or(""),
                            m[1] == true,
                            m[2].as_i64().unwrap_or(0),
                            m[3].as_i64().unwrap_or(0),
                        );
                        match verdict {
                            slow::Verdict::Ok => json!("ok"),
                            slow::Verdict::Cooldown { retry_in_ms } => json!(retry_in_ms),
                            slow::Verdict::NewAccount => json!("new-account"),
                        }
                    })
                    .collect::<Vec<_>>()
            )
        }
        "schema" => {
            let payload = a.get(1);
            match schema::read(s(0), payload) {
                Some(command) => json!({ "ok": true, "made": made(&command) }),
                None => json!({ "ok": false }),
            }
        }
        "events" => json!(
            schema::EVENTS
                .iter()
                .map(|e| {
                    let rule = limit::rule(e).map(|r| json!({ "max": r.max, "windowMs": r.window_ms }));
                    json!([e, rule])
                })
                .collect::<Vec<_>>()
        ),
        "protocol" => json!(site_tube::auth::PROTOCOL_VERSION),
        _ => json!({ "unknown": rule }),
    }
}

fn kind_name(kind: probe::Kind) -> &'static str {
    match kind {
        probe::Kind::Progressive => "progressive",
        probe::Kind::Hls => "hls",
        probe::Kind::Dash => "dash",
    }
}

fn main() -> std::io::Result<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let cases: Vec<(String, Vec<Value>)> = serde_json::from_str(&input)?;
    let answers: Vec<Value> = cases.iter().map(|(rule, args)| answer(rule, args)).collect();
    std::io::stdout().write_all(serde_json::to_string(&answers)?.as_bytes())
}
