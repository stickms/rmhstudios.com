//! `/api/og/post/$id` and `/api/og/post/$id/story` (`lib/og/api/og.post.$id*.server.ts`). Public and signed out: what
//! is drawn of a post is decided in `post`.

use std::sync::Arc;

use http::Method;
use site_api::endpoint::{Ctx, Endpoint, Who, endpoint};
use site_api::fail::Fail;
use site_api::people::{self, Person};
use site_api::reply::Reply;

use crate::post::{self, Author, Original, Stored};
use crate::{Env, OG_LIMIT, TEN_MINUTES_HOUR_DAY, png, undrawn};

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let at = |path, story: bool| {
        let env = env.clone();
        endpoint(Method::GET, path, move |ctx, ()| card(env.clone(), ctx, story)).for_whom(Who::Unasked).limit(OG_LIMIT)
    };
    vec![at("/api/og/post/$id", false), at("/api/og/post/$id/story", true)]
}

const SQL: &str = r#"select p."userId", p.content, p."gifUrl", p."imageUrls", p."isSensitive", p."contentWarning",
    p."deletedAt", p.audience::text, p."unlockPrice", p."createdAt", p."updatedAt", p."likeCount", p."commentCount",
    p."repostCount", c.name, c."isPrivate", q.question,
    array(select o.text::text from rmheet_poll_option o where o."pollId" = q.id order by o.position, o.id),
    r."userId", r.content, r."deletedAt", r.audience::text, r."unlockPrice", r."isSensitive", r."updatedAt",
    rc."isPrivate"
    from rmheet p
    left join community c on c.id = p."communityId"
    left join rmheet_poll q on q."rmheetId" = p.id
    left join rmheet r on r.id = p."originalId"
    left join community rc on rc.id = r."communityId"
    where p.id = $1"#;

fn author(person: &Person) -> Author {
    Author {
        name: person.name.clone(),
        handle: person.handle.clone(),
        image: person.image.clone(),
        verified: person.is_verified,
        hides_counts: person.hide_counts == Some(true),
    }
}

async fn stored(ctx: &Ctx, id: &str) -> Result<Option<Stored>, Fail> {
    let Some(row) = ctx.db.one("og.post", SQL, &[&id]).await? else { return Ok(None) };
    let user: String = row.try_get(0)?;
    let quoted: Option<String> = row.try_get(18)?;
    let authors: Vec<String> = [Some(user.clone()), quoted.clone()].into_iter().flatten().collect();
    let people = people::fresh(ctx, &authors).await?;
    let original = match &quoted {
        None => None,
        Some(by) => Some(Original {
            content: row.try_get(19)?,
            deleted: row.try_get::<_, Option<site_api::js::At>>(20)?.is_some(),
            audience: row.try_get(21)?,
            unlock_price: row.try_get(22)?,
            sensitive: row.try_get(23)?,
            updated_at: row.try_get(24)?,
            private: row.try_get::<_, Option<bool>>(25)? == Some(true),
            author: people.get(by).map(|person| author(person)),
        }),
    };
    let community: Option<String> = row.try_get(14)?;
    let question: Option<String> = row.try_get(16)?;
    Ok(Some(Stored {
        content: row.try_get(1)?,
        gif_url: row.try_get(2)?,
        image_urls: row.try_get::<_, Option<Vec<String>>>(3)?.unwrap_or_default(),
        sensitive: row.try_get(4)?,
        warning: row.try_get(5)?,
        deleted: row.try_get::<_, Option<site_api::js::At>>(6)?.is_some(),
        audience: row.try_get(7)?,
        unlock_price: row.try_get(8)?,
        created_at: row.try_get(9)?,
        updated_at: row.try_get(10)?,
        counts: (row.try_get(11)?, row.try_get(12)?, row.try_get(13)?),
        author: people.get(&user).map(|person| author(person)),
        poll: match question {
            Some(question) => Some((question, row.try_get(17)?)),
            None => None,
        },
        community: match community {
            Some(name) => Some((name, row.try_get::<_, Option<bool>>(15)? == Some(true))),
            None => None,
        },
        original,
    }))
}

async fn card(env: Arc<Env>, ctx: Ctx, story: bool) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let found = stored(&ctx, &id).await?;
    let drawn = if story {
        post::draw_story(&env, post::story(&id, found)).await
    } else {
        post::draw_landscape(&env, post::landscape(&id, found)).await
    };
    Ok(png(drawn.map_err(undrawn)?, TEN_MINUTES_HOUR_DAY))
}
