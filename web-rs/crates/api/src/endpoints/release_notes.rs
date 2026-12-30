//! The published changelog (`lib/developer/release-notes.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Cached, Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/release-notes", release_notes)
            .for_whom(Who::Unasked)
            .limit(READ)
            .not_micro()
            .cached(Cached::public(60).shared(300).stale(600)),
    ]
}

#[derive(Serialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    published_at: Option<At>,
    created_at: At,
}

async fn release_notes(ctx: Ctx, (): ()) -> Result<Json<Notes>, Fail> {
    let sql = r#"select id, version, title, body, "publishedAt", "createdAt" from release_note
        where "publishedAt" is not null order by "publishedAt" desc, id limit 50"#;
    let mut notes = Vec::new();
    for row in &ctx.db.all("releaseNote.published", sql, &[]).await? {
        notes.push(Note {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            title: row.try_get(2)?,
            body: row.try_get(3)?,
            published_at: row.try_get(4)?,
            created_at: row.try_get(5)?,
        });
    }
    Ok(Json(Notes { notes }))
}
