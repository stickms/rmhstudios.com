//! `lib/rmhtube/playlist-queue.ts`: which rows of a playlist join the queue.

use serde::Serialize;

use super::media::{self, Parsed, Thrown};
use crate::config::MAX_QUEUE_SIZE;

#[derive(Debug)]
pub struct Row {
    pub url: Option<String>,
    pub title: String,
    pub duration_ms: Option<i32>,
    pub thumbnail: Option<String>,
}

#[derive(Debug)]
pub struct Planned {
    pub media: Parsed,
    pub title: String,
    pub duration_sec: Option<i64>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub added: usize,
    pub total: i64,
    pub skipped: usize,
    pub full: bool,
}

pub fn fetch_limit(remaining: usize) -> i64 {
    (remaining + 20).min(200) as i64
}

pub fn remaining(queued: usize) -> usize {
    MAX_QUEUE_SIZE.saturating_sub(queued)
}

pub fn plan(rows: Vec<Row>, remaining: usize, item_count: i64) -> Result<(Vec<Planned>, Outcome), Thrown> {
    let read = rows.len() as i64;
    let mut accepted = Vec::new();
    let (mut skipped, mut full) = (0, false);
    for row in rows {
        let media = match row.url.as_deref().filter(|url| !url.is_empty()) {
            Some(url) => media::parse(url)?,
            None => None,
        };
        let Some(media) = media else {
            skipped += 1;
            continue;
        };
        if accepted.len() >= remaining {
            full = true;
            break;
        }
        accepted.push(Planned {
            title: row.title,
            duration_sec: row.duration_ms.filter(|ms| *ms > 0).map(|ms| (f64::from(ms) / 1000.0 + 0.5).floor() as i64),
            thumbnail_url: row.thumbnail.or_else(|| media.thumbnail_url.clone()),
            media,
        });
    }
    let outcome = Outcome { added: accepted.len(), total: item_count.max(read), skipped, full };
    Ok((accepted, outcome))
}
