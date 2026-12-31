//! A persona a member made, and their own talk with it (`lib/persona-chat.server.ts`). Talking is Node's.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/personas/$id", persona).for_whom(Who::Anybody),
        endpoint(Method::DELETE, "/api/personas/$id", remove),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Persona {
    id: String,
    name: String,
    tagline: Option<String>,
    greeting: Option<String>,
    emoji: Option<String>,
    avatar_url: Option<String>,
    chat_count: i32,
    is_owner: bool,
    removed_by_moderator: bool,
    owner: Person,
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    persona: Persona,
    messages: Vec<Message>,
    signed_in: bool,
}

async fn persona(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let sql = format!(
        r#"select p.id, p.name, p.tagline, p.greeting, p.emoji, p."avatarUrl", p."chatCount", p."ownerId",
            p."isPublic", p."moderatedAt", {} from ai_persona p join ({}) on u.id = p."ownerId" where p.id = $1"#,
        people::COLUMNS,
        people::FROM
    );
    let missing = || Reply::error(404, "Not found");
    let Some(row) = ctx.db.one("aiPersona.one", &sql, &[&ctx.param("id")]).await? else { return Ok(missing()) };
    let id: String = row.try_get(0)?;
    let is_owner = viewer == Some(row.try_get::<_, &str>(7)?);
    let removed = row.try_get::<_, Option<At>>(9)?.is_some();
    // One that is private, or that moderation took down, is there for its maker alone.
    if !is_owner && (!row.try_get::<_, bool>(8)? || removed) {
        return Ok(missing());
    }
    let mut messages = Vec::new();
    if let Some(viewer) = viewer {
        let sql = r#"select role, content from ai_persona_message where "personaId" = $1 and "userId" = $2
            order by "createdAt", id limit 100"#;
        for row in &ctx.db.all("aiPersonaMessage.ofViewer", sql, &[&id, &viewer]).await? {
            messages.push(Message { role: row.try_get(0)?, content: row.try_get(1)? });
        }
    }
    let persona = Persona {
        id,
        name: row.try_get(1)?,
        tagline: row.try_get(2)?,
        greeting: row.try_get(3)?,
        emoji: row.try_get(4)?,
        avatar_url: row.try_get(5)?,
        chat_count: row.try_get(6)?,
        is_owner,
        removed_by_moderator: removed,
        owner: Person::read(&ctx, &row, 10)?,
    };
    Reply::json(&Chat { persona, messages, signed_in: viewer.is_some() })
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from ai_persona where id = $1 and "ownerId" = $2 returning id"#;
    if ctx.db.all("aiPersona.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { success: true })
}
