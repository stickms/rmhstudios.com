//! That a member put away the announcement over the site (`lib/sitewide-announcement.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::Json;
use crate::valid::{object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/sitewide-announcement/seen", seen).for_whom(Who::Anybody).limit(WRITE)]
}

struct Seen(String);

impl Input for Seen {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Seen(object(given.body)?.must("id", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn seen(ctx: Ctx, Seen(id): Seen) -> Result<Json<Done>, Fail> {
    if let Some(member) = ctx.member() {
        // Only a post that is announced and published, so that this makes no rows at will.
        let sql = r#"select id from blog_post where id = $1 and announcement and status = 'published'
            and "publishedAt" <= $2 and not "newsroomOnly" limit 1"#;
        if ctx.db.one("blogPost.announcement", sql, &[&id, &At::now()]).await?.is_some() {
            let sql = r#"insert into blog_announcement_seen ("userId", "postId", "seenAt") values ($1, $2, $3)
                on conflict ("userId", "postId") do update set "seenAt" = $3"#;
            let written = ctx.db.all("blogAnnouncementSeen.upsert", sql, &[&member.id, &id, &At::now()]).await;
            // The post went meanwhile (a foreign key): nothing to remember.
            match written {
                Err(Fail::Broke(broke)) if broke.sqlstate.as_deref() == Some("23503") => {}
                written => {
                    written?;
                }
            }
        }
    }
    Ok(Json(Done { ok: true }))
}
