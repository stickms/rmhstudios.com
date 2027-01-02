//! One subtitle track's cues (`lib/rmhtube/subtitles.server.ts`, and the gate of `lib/rmhtube/subtitles.ts`, which the
//! stored cues go through again).

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    const PATH: &str = "/api/rmhtube/rooms/$roomId/items/$itemId/subtitles/$subtitleId";
    vec![endpoint(Method::GET, PATH, cues).limit(READ)]
}

#[derive(Serialize)]
struct Cue {
    start: f64,
    end: f64,
    text: String,
}

#[derive(Serialize)]
struct Track {
    id: String,
    label: String,
    lang: Option<String>,
    cues: Vec<Cue>,
}

/// Control characters but the line break, DEL, C1, the separators, the bidi embeddings, overrides and isolates.
fn stripped(c: char) -> bool {
    c != '\n' && matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A `<` that would open a tag.
fn opens(text: &[u8], at: usize) -> bool {
    text[at] == b'<' && text.get(at + 1).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'/' | b'!' | b'?'))
}

/// One pass of `/<[A-Za-z0-9/!?][^<>]*>/g`.
fn without_whole_tags(line: &str) -> String {
    let bytes = line.as_bytes();
    let (mut out, mut from, mut at) = (String::with_capacity(line.len()), 0, 0);
    while at < bytes.len() {
        if opens(bytes, at) {
            let end = bytes[at + 2..].iter().position(|c| matches!(c, b'<' | b'>')).map(|found| at + 2 + found);
            if let Some(end) = end.filter(|end| bytes[*end] == b'>') {
                out.push_str(&line[from..at]);
                from = end + 1;
                at = from;
                continue;
            }
        }
        at += 1;
    }
    out.push_str(&line[from..]);
    out
}

fn without_tags(line: &str) -> String {
    let mut out = line.to_owned();
    for _ in 0..8 {
        let next = without_whole_tags(&out);
        if next == out {
            break;
        }
        out = next;
    }
    // A tag that never closes goes to the end of the line. What is left after it opens nothing.
    if let Some(at) = (0..out.len()).find(|at| opens(out.as_bytes(), *at)) {
        out.truncate(at);
    }
    out
}

/// One pass over the six entities, so that `&amp;lt;` is `&lt;`.
fn decoded(line: &str) -> String {
    const ENTITIES: [(&str, char); 6] =
        [("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>'), ("&nbsp;", ' '), ("&lrm;", '\u{200e}'), ("&rlm;", '\u{200f}')];
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        match ENTITIES.iter().find(|(name, _)| rest.starts_with(name)) {
            Some((name, c)) => {
                out.push(*c);
                rest = &rest[name.len()..];
            }
            None => {
                out.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
    }
    out
}

/// `normalizeCueText`.
fn cue_text(raw: &str) -> String {
    let raw = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines = raw.split('\n').map(|line| {
        let line = decoded(&without_tags(&line.replace('\t', " ")));
        let mut kept = String::with_capacity(line.len());
        for c in line.chars().filter(|c| !stripped(*c)) {
            if c != ' ' || !kept.ends_with(' ') {
                kept.push(c);
            }
        }
        js::trim(&kept).to_owned()
    });
    let joined = lines.filter(|line| !line.is_empty()).take(3).collect::<Vec<_>>().join("\n");
    js::head(&joined, 500).to_owned()
}

/// `validateCues`: None for a list the gate refuses.
fn checked(stored: &Json) -> Result<Option<Vec<Cue>>, Fail> {
    let Some(list) = stored.as_array().filter(|list| (1..=5000).contains(&list.len())) else { return Ok(None) };
    let mut cues = Vec::with_capacity(list.len());
    let mut before = -1.0;
    for raw in list {
        let (Some(start), Some(end), Some(text)) = (
            raw.get("start").and_then(Json::as_f64).filter(|n| n.is_finite()),
            raw.get("end").and_then(Json::as_f64).filter(|n| n.is_finite()),
            raw.get("text").and_then(Json::as_str),
        ) else {
            return Ok(None);
        };
        let (start, end) = ((start + 0.5).floor(), (end + 0.5).floor());
        let text = cue_text(text);
        if start < 0.0 || end <= start || end > 172_800_000.0 || text.is_empty() || start < before {
            return Ok(None);
        }
        before = start;
        cues.push(Cue { start, end, text });
    }
    Ok((js::stringify(&cues)?.len() <= 512 * 1024).then_some(cues))
}

async fn cues(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let not_found = || Ok(Reply::error(404, "Not found").header(header::CACHE_CONTROL, "private, no-store"));
    let (room, item, subtitle) = (ctx.param("roomId"), ctx.param("itemId"), ctx.param("subtitleId"));
    if [room, item, subtitle].iter().any(|id| id.is_empty() || js::len(id) > 64) {
        return not_found();
    }
    // The host, or a member who is in the room now, of a room that is open.
    let sql = r#"select 1 from rmhtube_room r where r.id = $1 and r."closedAt" is null and (r."hostId" = $2
        or exists (select 1 from rmhtube_room_member m
            where m."roomId" = r.id and m."userId" = $2 and m."leftAt" is null))"#;
    if ctx.db.one("rmhTubeRoom.participant", sql, &[&room, me]).await?.is_none() {
        return not_found();
    }
    let sql = r#"select id, label, lang, cues from rmhtube_subtitle
        where id = $1 and "queueItemId" = $2 and "roomId" = $3 limit 1"#;
    let Some(row) = ctx.db.one("rmhTubeSubtitle.cues", sql, &[&subtitle, &item, &room]).await? else {
        return not_found();
    };
    let stored: Json = row.try_get(3)?;
    let Some(cues) = checked(&stored)? else { return not_found() };
    let track = Track { id: row.try_get(0)?, label: row.try_get(1)?, lang: row.try_get(2)?, cues };
    Ok(Reply::json(&track)?.header(header::CACHE_CONTROL, "private, no-store"))
}
