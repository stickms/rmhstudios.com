//! Packs of a member's own emoji and stickers (`lib/emoji/packs.server.ts`). Uploading a picture is Node's; adding an
//! uploaded one to a pack is here.

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;
use unicode_normalization::UnicodeNormalization;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::entitle;
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY};
use crate::limit::{READ, UPLOAD, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/emoji-packs", browse).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/emoji-packs", create).feature(entitle::STICKER_PACKS).limit(WRITE),
        endpoint(Method::GET, "/api/emoji-packs/installed", installed).limit(READ),
        endpoint(Method::GET, "/api/emoji-packs/$slug", one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/emoji-packs/$slug/items", remove_item)
            .feature(entitle::STICKER_PACKS)
            .limit(WRITE),
        endpoint(Method::POST, "/api/emoji-packs/$slug/subscribe", subscribe).limit(WRITE),
        endpoint(Method::DELETE, "/api/emoji-packs/$slug/subscribe", unsubscribe).limit(WRITE),
        endpoint(Method::POST, "/api/emoji-packs/$slug/items", add_item).feature(entitle::STICKER_PACKS).limit(UPLOAD),
    ]
}

const MOST_PACKS: i64 = 25;
const MOST_INSTALLED: i64 = 200;

/// A pack `k` with its owner `u`, as `Summary::read` wants them.
const COLUMNS: &str = r#"k.id, k.slug, k.name, k.description, k.kind, k."coverUrl", k."itemCount",
    k."subscriberCount", k."ownerId", u.name, u.handle, k.status, k.visibility"#;
const FROM: &str = r#"emoji_pack k join "user" u on u.id = k."ownerId""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    kind: String,
    cover_url: Option<String>,
    item_count: i32,
    subscriber_count: i32,
    owner: Owner,
    #[serde(skip_serializing_if = "Option::is_none")]
    subscribed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<Item>>,
}

/// As their account has them, and not as their profile shows them.
#[derive(Serialize)]
struct Owner {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
struct Item {
    id: String,
    name: String,
    kind: String,
    url: String,
    alt: String,
    animated: bool,
}

impl Summary {
    fn read(row: &Row) -> Result<Summary, Fail> {
        Ok(Summary {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            description: row.try_get(3)?,
            kind: row.try_get(4)?,
            cover_url: row.try_get(5)?,
            item_count: row.try_get(6)?,
            subscriber_count: row.try_get(7)?,
            owner: Owner { id: row.try_get(8)?, name: row.try_get(9)?, handle: row.try_get(10)? },
            subscribed: None,
            items: None,
        })
    }
}

/// `packUsableBy`: their own, or approved and not private.
fn is_usable(row: &Row, viewer: Option<&str>) -> Result<bool, Fail> {
    let (owner, status, visibility): (&str, &str, &str) = (row.try_get(8)?, row.try_get(11)?, row.try_get(12)?);
    Ok(viewer == Some(owner) || status == "APPROVED" && visibility != "private")
}

async fn items(ctx: &Ctx, packs: &[String]) -> Result<Vec<(String, Item)>, Fail> {
    let sql = r#"select "packId", id, name, kind, url, alt, animated from emoji_pack_item where "packId" = any($1)
        order by position, id"#;
    let rows = ctx.db.all("emojiPackItem.ofPacks", sql, &[&packs]).await?;
    rows.iter()
        .map(|row| {
            let item = Item {
                id: row.try_get(1)?,
                name: row.try_get(2)?,
                kind: row.try_get(3)?,
                url: row.try_get(4)?,
                alt: row.try_get(5)?,
                animated: row.try_get(6)?,
            };
            Ok((row.try_get(0)?, item))
        })
        .collect()
}

struct Browse {
    filter: String,
    cursor: Option<String>,
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Browse {
            filter: given.query.trimmed("q", 0..=60)?.unwrap_or_default().to_owned(),
            cursor: given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Packs {
    packs: Vec<Summary>,
}

async fn browse(ctx: Ctx, asked: Browse) -> Result<Json<Packs>, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select {COLUMNS} from {FROM} where k.status = 'APPROVED' and k.visibility = 'public' and k."itemCount" > 0"#
    ));
    if !asked.filter.is_empty() {
        let like = sql.arg(format!("%{}%", asked.filter));
        sql.push(&format!(" and (k.name ilike {like} or k.description ilike {like})"));
    }
    let skip = i32::from(asked.cursor.is_some());
    if let Some(cursor) = asked.cursor {
        // From the cursor's own place on, whether or not it is still in the list.
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and exists (select 1 from emoji_pack c where c.id = {cursor} and (k."subscriberCount" < c."subscriberCount"
                or k."subscriberCount" = c."subscriberCount" and (k."createdAt" < c."createdAt"
                    or k."createdAt" = c."createdAt" and k.id >= c.id)))"#
        ));
    }
    sql.push(&format!(r#" order by k."subscriberCount" desc, k."createdAt" desc, k.id limit 30 offset {skip}"#));
    let rows = sql.all(&ctx.db, "emojiPack.browse").await?;
    let mut packs = rows.iter().map(Summary::read).collect::<Result<Vec<_>, _>>()?;
    let mine = match ctx.member() {
        Some(me) => {
            let ids: Vec<&str> = packs.iter().map(|pack| pack.id.as_str()).collect();
            let sql = r#"select "packId" from emoji_pack_subscription where "userId" = $1 and "packId" = any($2)"#;
            let rows = ctx.db.all("emojiPackSubscription.ofThese", sql, &[&me.id, &ids]).await?;
            rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?
        }
        None => Vec::new(),
    };
    for pack in &mut packs {
        pack.subscribed = Some(mine.contains(&pack.id));
    }
    Ok(Json(Packs { packs }))
}

#[derive(Serialize)]
struct Installed {
    installed: Vec<Summary>,
    owned: Vec<Summary>,
}

async fn installed(ctx: Ctx, (): ()) -> Result<Json<Installed>, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!(
        r#"select {COLUMNS} from emoji_pack_subscription s join emoji_pack k on k.id = s."packId"
        join "user" u on u.id = k."ownerId" where s."userId" = $1 order by s.position, s."packId""#
    );
    let rows = ctx.db.all("emojiPackSubscription.installed", &sql, &[me]).await?;
    // A pack that moderation removed since stops being there.
    let mut installed = Vec::new();
    for row in &rows {
        if is_usable(row, Some(me))? {
            installed.push(Summary::read(row)?);
        }
    }
    let ids: Vec<String> = installed.iter().map(|pack| pack.id.clone()).collect();
    let mut found = items(&ctx, &ids).await?;
    for pack in &mut installed {
        let (mine, rest): (Vec<_>, Vec<_>) = found.into_iter().partition(|(of, _)| *of == pack.id);
        found = rest;
        pack.subscribed = Some(true);
        pack.items = Some(mine.into_iter().map(|(_, item)| item).collect());
    }
    let sql = format!(r#"select {COLUMNS} from {FROM} where k."ownerId" = $1 order by k."createdAt" desc, k.id"#);
    let owned = ctx.db.all("emojiPack.owned", &sql, &[me]).await?;
    Ok(Json(Installed { installed, owned: owned.iter().map(Summary::read).collect::<Result<_, _>>()? }))
}

fn missing(error: &str) -> Fail {
    Reply::error(404, error).into()
}

#[derive(Serialize)]
struct Pack {
    pack: Summary,
}

async fn one(ctx: Ctx, (): ()) -> Result<Json<Pack>, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let sql = format!("select {COLUMNS} from {FROM} where k.slug = $1");
    let row = ctx.db.one("emojiPack.bySlug", &sql, &[&ctx.param("slug")]).await?;
    let row = row.ok_or_else(|| missing("Pack not found"))?;
    if !is_usable(&row, viewer)? {
        return Err(missing("Pack not found"));
    }
    let mut pack = Summary::read(&row)?;
    let subscribed = match viewer {
        Some(me) => {
            let sql = r#"select 1 from emoji_pack_subscription where "packId" = $1 and "userId" = $2"#;
            ctx.db.one("emojiPackSubscription.one", sql, &[&pack.id, &me]).await?.is_some()
        }
        None => false,
    };
    pack.subscribed = Some(subscribed);
    let found = items(&ctx, std::slice::from_ref(&pack.id)).await?;
    pack.items = Some(found.into_iter().map(|(_, item)| item).collect());
    Ok(Json(Pack { pack }))
}

struct New {
    name: String,
    description: Option<String>,
    kind: &'static str,
    visibility: &'static str,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(New {
            name: fields.must("name", trimmed(1..=60))?.to_owned(),
            description: fields.maybe("description", trimmed(0..=300))?.map(str::to_owned),
            kind: fields.maybe("kind", one_of(&["emoji", "sticker", "mixed"]))?.unwrap_or("emoji"),
            visibility: fields.maybe("visibility", one_of(&["public", "unlisted", "private"]))?.unwrap_or("public"),
        })
    }
}

/// `slugifyPackName`.
fn slug_of(name: &str) -> String {
    let mut base = String::new();
    let mut gap = false;
    for c in name.to_lowercase().nfkd() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !base.is_empty() {
                base.push('-');
            }
            gap = false;
            base.push(c);
        } else {
            gap = true;
        }
    }
    base.truncate(48);
    if base.len() >= 2 {
        return base;
    }
    let hash = name.encode_utf16().fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)));
    format!("pack-{}", i64::from(hash).abs() % 100_000)
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let refused = |error: &str| Ok(Reply::error(400, error));
    let sql = r#"select count(*) from emoji_pack where "ownerId" = $1"#;
    let count: i64 = ctx.db.one("emojiPack.count", sql, &[me]).await?.map_or(Ok(0), |row| row.try_get(0))?;
    if count >= MOST_PACKS {
        return refused("You can have at most 25 packs.");
    }
    let base = slug_of(&new.name);
    let mut slug = base.clone();
    let id = cuid();
    // Nobody else can use it until it has been through moderation. A slug taken at this very moment is taken: with a look
    // first and a write after it, the second of two presses at once would find an error instead of the next slug.
    let sql = r#"insert into emoji_pack (id, "ownerId", slug, name, description, kind, visibility, status, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, 'PENDING', $8) on conflict (slug) do nothing returning id"#;
    let now = At::now();
    let mut attempt = 1;
    loop {
        let args: [&dyn Arg; 8] = [&id, me, &slug, &new.name, &new.description, &new.kind, &new.visibility, &now];
        if ctx.db.one("emojiPack.create", sql, &args).await?.is_some() {
            break;
        }
        if attempt == 20 {
            return refused("Could not allocate a slug for that name.");
        }
        attempt += 1;
        slug = js::head(&format!("{base}-{attempt}"), 48).to_owned();
    }
    let sql = format!("select {COLUMNS} from {FROM} where k.id = $1");
    let row = ctx.db.one("emojiPack.created", &sql, &[&id]).await?;
    let pack = Summary::read(&row.ok_or_else(|| Fail::broke("nothing was written"))?)?;
    Ok(Reply::json(&Pack { pack })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

struct ItemId(String);

impl Input for ItemId {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(ItemId(object(given.body)?.must("itemId", text(1..=64))?.to_owned()))
    }
}

async fn remove_item(ctx: Ctx, ItemId(item): ItemId) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let (pack, _) = owned(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select 1 from emoji_pack_item where id = $1 and "packId" = $2"#;
    if ctx.db.one("emojiPackItem.ofPack", sql, &[&item, &pack]).await?.is_none() {
        return Err(missing("Item not found."));
    }
    let tx = ctx.db.begin().await?;
    tx.must("emojiPackItem.delete", "delete from emoji_pack_item where id = $1 returning id", &[&item]).await?;
    let sql = r#"update emoji_pack set "itemCount" = "itemCount" - 1, "updatedAt" = $2 where id = $1 returning id"#;
    tx.must("emojiPack.lessItems", sql, &[&pack, &At::now()]).await?;
    tx.commit().await?;
    Ok(Json(Done { ok: true }))
}

async fn subscribe(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!("select {COLUMNS} from {FROM} where k.slug = $1");
    let row = ctx.db.one("emojiPack.bySlug", &sql, &[&ctx.param("slug")]).await?;
    let row = row.ok_or_else(|| missing("Pack not found."))?;
    if !is_usable(&row, Some(me))? {
        return Err(missing("Pack not found."));
    }
    let pack: String = row.try_get(0)?;
    let sql = r#"select count(*) from emoji_pack_subscription where "userId" = $1"#;
    let count: i64 =
        ctx.db.one("emojiPackSubscription.count", sql, &[me]).await?.map_or(Ok(0), |row| row.try_get(0))?;
    if count >= MOST_INSTALLED {
        return Err(Reply::error(400, "You can install at most 200 packs.").into());
    }
    let sql = r#"select 1 from emoji_pack_subscription where "packId" = $1 and "userId" = $2"#;
    if ctx.db.one("emojiPackSubscription.one", sql, &[&pack, me]).await?.is_none() {
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into emoji_pack_subscription ("packId", "userId", position) values ($1, $2, $3)
            returning "packId""#;
        tx.must("emojiPackSubscription.create", sql, &[&pack, me, &(count as i32)]).await?;
        let sql = r#"update emoji_pack set "subscriberCount" = "subscriberCount" + 1, "updatedAt" = $2
            where id = $1 returning id"#;
        tx.must("emojiPack.moreSubscribers", sql, &[&pack, &At::now()]).await?;
        tx.commit().await?;
    }
    Ok(Json(Done { ok: true }))
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let sql = "select id from emoji_pack where slug = $1";
    let Some(row) = ctx.db.one("emojiPack.idBySlug", sql, &[&ctx.param("slug")]).await? else {
        return Ok(Json(Done { ok: true }));
    };
    let pack: String = row.try_get(0)?;
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from emoji_pack_subscription where "packId" = $1 and "userId" = $2 returning "packId""#;
    if tx.one("emojiPackSubscription.delete", sql, &[&pack, me]).await?.is_some() {
        let sql = r#"update emoji_pack set "subscriberCount" = "subscriberCount" - 1, "updatedAt" = $2
            where id = $1 returning id"#;
        tx.must("emojiPack.fewerSubscribers", sql, &[&pack, &At::now()]).await?;
    }
    tx.commit().await?;
    Ok(Json(Done { ok: true }))
}

/// `assertOwned`: somebody else's pack reads as missing. Its id, and how many items it has.
async fn owned(ctx: &Ctx, slug: &str, me: &str) -> Result<(String, i32), Fail> {
    let sql = r#"select id, "ownerId", status, "itemCount" from emoji_pack where slug = $1"#;
    let row = ctx.db.one("emojiPack.owned", sql, &[&slug]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(1).is_ok_and(|owner| owner == me)) else {
        return Err(missing("Pack not found."));
    };
    if row.try_get::<_, &str>(2)? == "REMOVED" {
        return Err(Reply::error(403, "This pack was removed by moderation.").into());
    }
    Ok((row.try_get(0)?, row.try_get(3)?))
}

const MOST_ITEMS: i32 = 100;

struct NewItem {
    name: String,
    kind: &'static str,
    media: String,
    alt: String,
}

/// `^[a-z0-9][a-z0-9_+-]{1,31}$`.
fn is_shortcode(name: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    (2..=32).contains(&name.len())
        && name.starts_with(is_plain)
        && name.chars().all(|c| is_plain(c) || matches!(c, '_' | '+' | '-'))
}

impl Input for NewItem {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.must("name", |value| value.as_str().ok_or(crate::valid::No))?;
        let name = js::trim(name).to_lowercase();
        if !is_shortcode(&name) {
            return Err(Invalid::Body);
        }
        Ok(NewItem {
            name,
            kind: fields.maybe("kind", one_of(&["emoji", "sticker"]))?.unwrap_or("emoji"),
            media: fields.must("mediaId", text(1..=64))?.to_owned(),
            alt: fields.must("alt", trimmed(1..=140))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Added {
    item: Item,
}

async fn add_item(ctx: Ctx, new: NewItem) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (pack, item_count) = owned(&ctx, ctx.param("slug"), me).await?;
    if item_count >= MOST_ITEMS {
        return Ok(Reply::error(400, "A pack can hold at most 100 items."));
    }
    // An upload of their own that nothing has yet, so that no item points at a picture of elsewhere.
    let sql = r#"select "userId", url, status::text, "contentType", "createdAt" from "Media" where id = $1"#;
    let missing = || Reply::error(404, "Media not found.");
    let Some(row) = ctx.db.one("media.forPack", sql, &[&new.media]).await? else { return Ok(missing()) };
    if row.try_get::<_, String>(0)? != *me {
        return Ok(missing());
    }
    let used = || Reply::error(400, "That upload is already in use.");
    if row.try_get::<_, String>(2)? != "PENDING" {
        return Ok(used());
    }
    if row.try_get::<_, At>(4)? < At::now().plus(-DAY) {
        return Ok(missing());
    }
    let url: String = row.try_get(1)?;
    let animated = matches!(row.try_get::<_, &str>(3)?, "image/gif" | "image/webp");
    let sql = r#"select 1 from emoji_pack_item where "packId" = $1 and name = $2"#;
    if ctx.db.one("emojiPackItem.byName", sql, &[&pack, &new.name]).await?.is_some() {
        return Ok(Reply::error(409, &format!("\":{}:\" is already used in this pack.", new.name)));
    }

    let tx = ctx.db.begin().await?;
    let sql = r#"update "Media" set status = 'ATTACHED' where id = $1 and status::text = 'PENDING' returning id"#;
    if tx.all("media.claim", sql, &[&new.media]).await?.is_empty() {
        return Ok(used());
    }
    let (id, now) = (cuid(), At::now());
    let sql = r#"insert into emoji_pack_item (id, "packId", name, kind, url, alt, animated, position, "usageCount",
        "createdAt") values ($1, $2, $3, $4, $5, $6, $7, $8, 0, $9)"#;
    let args: [&dyn Arg; 9] = [&id, &pack, &new.name, &new.kind, &url, &new.alt, &animated, &item_count, &now];
    tx.all("emojiPackItem.create", sql, &args).await?;
    // Any change sends the pack back to be looked at: it must not be approved empty and filled afterwards.
    let sql = r#"update emoji_pack set "itemCount" = "itemCount" + 1, status = 'PENDING', "updatedAt" = $2
        where id = $1 returning id"#;
    if tx.all("emojiPack.filled", sql, &[&pack, &now]).await?.is_empty() {
        return Err(Fail::broke("the pack is gone"));
    }
    tx.commit().await?;
    let item = Item { id, name: new.name, kind: new.kind.to_owned(), url, alt: new.alt, animated };
    Ok(Reply::json(&Added { item })?.status(StatusCode::CREATED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_makes_a_slug() {
        for (name, slug) in [("Café Créme!", "cafe-cre-me"), ("  A--B  ", "a-b"), ("Ｆｕｌｌ １２", "full-12")]
        {
            assert_eq!(slug_of(name), slug, "{name}");
        }
        // hashString("é") is 233; an emoji is two units.
        assert_eq!(
            (slug_of("é"), slug_of("👍")),
            ("pack-233".to_owned(), format!("pack-{}", (0xd83d * 31 + 0xdc4d) % 100_000))
        );
        assert_eq!(slug_of(&"x".repeat(60)).len(), 48);
    }
}
