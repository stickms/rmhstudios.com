//! Emoji and sticker packs (`lib/emoji/packs.server.ts`, `packs.ts`). Making one takes a plan, which the endpoint says;
//! installing one does not. Who owns a pack, what moderation says of it and its counts are checked here.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;
use unicode_normalization::UnicodeNormalization;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::entitle::STICKER_PACKS;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{READ, UPLOAD, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/emoji-packs", browse).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/emoji-packs", create).feature(STICKER_PACKS).limit(WRITE),
        endpoint(Method::GET, "/api/emoji-packs/installed", installed).limit(READ),
        endpoint(Method::GET, "/api/emoji-packs/$slug", one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/emoji-packs/$slug/items", add_item).feature(STICKER_PACKS).limit(UPLOAD),
        endpoint(Method::DELETE, "/api/emoji-packs/$slug/items", remove_item).feature(STICKER_PACKS).limit(WRITE),
        endpoint(Method::POST, "/api/emoji-packs/$slug/subscribe", subscribe).limit(WRITE),
        endpoint(Method::DELETE, "/api/emoji-packs/$slug/subscribe", unsubscribe).limit(WRITE),
    ]
}

const MOST_ITEMS: i32 = 100;
const MOST_PACKS: i64 = 25;
const MOST_INSTALLED: i64 = 200;

const NO_PACK: &str = "Pack not found.";

#[derive(Serialize)]
struct Owner {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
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
    #[serde(skip)]
    status: String,
    #[serde(skip)]
    visibility: String,
}

impl Pack {
    /// `packUsableBy`.
    fn is_usable_by(&self, viewer: Option<&str>) -> bool {
        viewer == Some(self.owner.id.as_str()) || self.status == "APPROVED" && self.visibility != "private"
    }
}

/// What `pack` reads, of `emoji_pack k join "user" u`.
const PACK: &str = r#"k.id, k.slug, k.name, k.description, k.kind, k."coverUrl", k."itemCount", k."subscriberCount",
    k."ownerId", k.status, k.visibility, u.name, u.handle"#;
const PACKS: &str = r#"emoji_pack k join "user" u on u.id = k."ownerId""#;

fn pack(row: &Row) -> Result<Pack, Fail> {
    Ok(Pack {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        name: row.try_get(2)?,
        description: row.try_get(3)?,
        kind: row.try_get(4)?,
        cover_url: row.try_get(5)?,
        item_count: row.try_get(6)?,
        subscriber_count: row.try_get(7)?,
        owner: Owner { id: row.try_get(8)?, name: row.try_get(11)?, handle: row.try_get(12)? },
        status: row.try_get(9)?,
        visibility: row.try_get(10)?,
        subscribed: None,
        items: None,
    })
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

/// The items of these packs, each pack's in its own order.
async fn items(ctx: &Ctx, packs: &[&str]) -> Result<HashMap<String, Vec<Item>>, Fail> {
    let sql = r#"select "packId", id, name, kind, url, alt, animated from emoji_pack_item where "packId" = any($1)
        order by position, id"#;
    let mut all: HashMap<String, Vec<Item>> = HashMap::new();
    for row in ctx.db.all("emojiPackItem.ofPacks", sql, &[&packs]).await? {
        all.entry(row.try_get(0)?).or_default().push(Item {
            id: row.try_get(1)?,
            name: row.try_get(2)?,
            kind: row.try_get(3)?,
            url: row.try_get(4)?,
            alt: row.try_get(5)?,
            animated: row.try_get(6)?,
        });
    }
    Ok(all)
}

#[derive(Serialize)]
struct Packs {
    packs: Vec<Pack>,
}

struct Browse {
    q: Option<String>,
    cursor: Option<String>,
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let q = given.query.trimmed("q", 0..=60)?.filter(|q| !q.is_empty()).map(str::to_owned);
        let cursor = given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned);
        Ok(Browse { q, cursor })
    }
}

/// Only approved, public packs.
async fn browse(ctx: Ctx, asked: Browse) -> Result<Reply, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select {PACK} from {PACKS} where k.status = 'APPROVED' and k.visibility = 'public' and k."itemCount" > 0"#
    ));
    if let Some(q) = &asked.q {
        // As Node builds it, `%` and `_` in the query stand for anything.
        let like = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and (k.name ilike {like} or k.description ilike {like})"));
    }
    if let Some(cursor) = &asked.cursor {
        let cursor = sql.arg(cursor.clone());
        let at = |column: &str| format!(r#"(select c.{column} from emoji_pack c where c.id = {cursor})"#);
        let (count, made, id) = (at(r#""subscriberCount""#), at(r#""createdAt""#), at("id"));
        sql.push(&format!(
            r#" and (k."subscriberCount" < {count} or (k."subscriberCount" = {count} and (k."createdAt" < {made}
                or (k."createdAt" = {made} and k.id >= {id}))))"#
        ));
    }
    sql.push(r#" order by k."subscriberCount" desc, k."createdAt" desc, k.id limit 30"#);
    if asked.cursor.is_some() {
        sql.push(" offset 1");
    }
    let mut packs = sql.all(&ctx.db, "emojiPack.browse").await?.iter().map(pack).collect::<Result<Vec<_>, _>>()?;
    let mut installed = HashSet::new();
    if let Some(viewer) = ctx.member() {
        let ids: Vec<&str> = packs.iter().map(|pack| pack.id.as_str()).collect();
        let sql = r#"select "packId" from emoji_pack_subscription where "userId" = $1 and "packId" = any($2)"#;
        let args: [&dyn Arg; 2] = [&viewer.id, &ids];
        for row in ctx.db.all("emojiPackSubscription.among", sql, &args).await? {
            installed.insert(row.try_get::<_, String>(0)?);
        }
    }
    for pack in &mut packs {
        pack.subscribed = Some(installed.contains(&pack.id));
    }
    Reply::json(&Packs { packs })
}

#[derive(Serialize)]
struct Installed {
    installed: Vec<Pack>,
    owned: Vec<Pack>,
}

async fn installed(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let subscribed = format!(
        r#"select {PACK} from emoji_pack_subscription s join emoji_pack k on k.id = s."packId"
            join "user" u on u.id = k."ownerId" where s."userId" = $1 order by s.position, s."packId""#
    );
    let owned = format!(r#"select {PACK} from {PACKS} where k."ownerId" = $1 order by k."createdAt" desc, k.id"#);
    let args: [&dyn Arg; 1] = [me];
    let (subscribed, owned) = tokio::try_join!(
        ctx.db.all("emojiPackSubscription.mine", &subscribed, &args),
        ctx.db.all("emojiPack.owned", &owned, &args),
    )?;
    let owned = owned.iter().map(pack).collect::<Result<Vec<_>, _>>()?;
    // A pack that moderation took away after it was installed stops here.
    let mut installed = subscribed.iter().map(pack).collect::<Result<Vec<_>, _>>()?;
    installed.retain(|pack| pack.is_usable_by(Some(me)));
    let ids: Vec<&str> = installed.iter().map(|pack| pack.id.as_str()).collect();
    let mut all = items(&ctx, &ids).await?;
    for pack in &mut installed {
        pack.subscribed = Some(true);
        pack.items = Some(all.remove(&pack.id).unwrap_or_default());
    }
    Reply::json(&Installed { installed, owned })
}

#[derive(Serialize)]
struct One {
    pack: Pack,
}

async fn by_slug(ctx: &Ctx, slug: &str) -> Result<Option<Pack>, Fail> {
    let sql = format!("select {PACK} from {PACKS} where k.slug = $1");
    ctx.db.one("emojiPack.bySlug", &sql, &[&slug]).await?.map(|row| pack(&row)).transpose()
}

async fn is_installed(ctx: &Ctx, pack: &str, member: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from emoji_pack_subscription where "packId" = $1 and "userId" = $2"#;
    Ok(ctx.db.one("emojiPackSubscription.one", sql, &[&pack, &member]).await?.is_some())
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let found = by_slug(&ctx, ctx.param("slug")).await?.filter(|pack| pack.is_usable_by(viewer));
    let Some(mut pack) = found else { return Ok(Reply::error(404, "Pack not found")) };
    pack.subscribed = Some(match viewer {
        Some(viewer) => is_installed(&ctx, &pack.id, viewer).await?,
        None => false,
    });
    pack.items = Some(items(&ctx, &[&pack.id]).await?.remove(&pack.id).unwrap_or_default());
    Reply::json(&One { pack })
}

struct NewPack {
    name: String,
    description: Option<String>,
    kind: &'static str,
    visibility: &'static str,
}

impl Input for NewPack {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(NewPack {
            name: fields.must("name", valid::trimmed(1..=60))?.to_owned(),
            description: fields.maybe("description", valid::trimmed(0..=300))?.map(str::to_owned),
            kind: fields.maybe("kind", valid::one_of(&["emoji", "sticker", "mixed"]))?.unwrap_or("emoji"),
            visibility: fields
                .maybe("visibility", valid::one_of(&["public", "unlisted", "private"]))?
                .unwrap_or("public"),
        })
    }
}

/// `slugifyPackName`.
fn slugify(name: &str) -> String {
    let folded: String = name.to_lowercase().nfkd().collect();
    let words = folded.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()));
    let joined = words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join("-");
    let base = js::head(&joined, 48);
    if base.len() >= 2 {
        return base.to_owned();
    }
    let hash = name.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)));
    format!("pack-{}", i64::from(hash).abs() % 100_000)
}

async fn create(ctx: Ctx, new: NewPack) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from emoji_pack where "ownerId" = $1"#;
    let row = ctx.db.one("emojiPack.count", sql, &[me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_PACKS {
        return Ok(Reply::error(400, "You can have at most 25 packs."));
    }
    // Slugs are everybody's: a taken one gets a number.
    let base = slugify(&new.name);
    let mut slug = base.clone();
    for attempt in 1..=20 {
        let taken = ctx.db.one("emojiPack.slug", "select 1 from emoji_pack where slug = $1", &[&slug]).await?;
        if taken.is_none() {
            break;
        }
        slug = js::head(&format!("{base}-{}", attempt + 1), 48).to_owned();
        if attempt == 20 {
            return Ok(Reply::error(400, "Could not allocate a slug for that name."));
        }
    }
    let (id, now) = (id::cuid(), At::now());
    // Nobody else may use it until it has been through moderation.
    let sql = r#"insert into emoji_pack (id, "ownerId", slug, name, description, kind, visibility, status, "itemCount",
        "subscriberCount", "createdAt", "updatedAt") values ($1, $2, $3, $4, $5, $6, $7, 'PENDING', 0, 0, $8, $8)"#;
    let args: [&dyn Arg; 8] = [&id, me, &slug, &new.name, &new.description, &new.kind, &new.visibility, &now];
    ctx.db.all("emojiPack.create", sql, &args).await?;
    let sql = format!("select {PACK} from {PACKS} where k.id = $1");
    let row = ctx.db.one("emojiPack.made", &sql, &[&id]).await?;
    let row = row.ok_or_else(|| Fail::broke("the new pack is not there"))?;
    Ok(Reply::json(&One { pack: pack(&row)? })?.status(StatusCode::CREATED))
}

/// `assertOwned`: somebody else's pack reads as missing.
async fn owned(ctx: &Ctx, slug: &str, me: &str) -> Result<Pack, Fail> {
    let found = by_slug(ctx, slug).await?.filter(|pack| pack.owner.id == me);
    let pack = found.ok_or_else(|| Fail::from(Reply::error(404, NO_PACK)))?;
    if pack.status == "REMOVED" {
        return Err(Reply::error(403, "This pack was removed by moderation.").into());
    }
    Ok(pack)
}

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
        let fields = valid::object(given.body)?;
        let name = fields.must("name", |value| value.as_str().ok_or(valid::No))?;
        let name = js::trim(name).to_lowercase();
        if !is_shortcode(&name) {
            return Err(Invalid::Body);
        }
        Ok(NewItem {
            name,
            kind: fields.maybe("kind", valid::one_of(&["emoji", "sticker"]))?.unwrap_or("emoji"),
            media: fields.must("mediaId", valid::text(1..=64))?.to_owned(),
            alt: fields.must("alt", valid::trimmed(1..=140))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Added {
    item: Item,
}

async fn add_item(ctx: Ctx, new: NewItem) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let pack = owned(&ctx, ctx.param("slug"), me).await?;
    if pack.item_count >= MOST_ITEMS {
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
    if ctx.db.one("emojiPackItem.byName", sql, &[&pack.id, &new.name]).await?.is_some() {
        return Ok(Reply::error(409, &format!("\":{}:\" is already used in this pack.", new.name)));
    }

    let tx = ctx.db.begin().await?;
    let sql = r#"update "Media" set status = 'ATTACHED' where id = $1 and status::text = 'PENDING' returning id"#;
    if tx.all("media.claim", sql, &[&new.media]).await?.is_empty() {
        return Ok(used());
    }
    let (id, now) = (id::cuid(), At::now());
    let sql = r#"insert into emoji_pack_item (id, "packId", name, kind, url, alt, animated, position, "usageCount",
        "createdAt") values ($1, $2, $3, $4, $5, $6, $7, $8, 0, $9)"#;
    let args: [&dyn Arg; 9] = [&id, &pack.id, &new.name, &new.kind, &url, &new.alt, &animated, &pack.item_count, &now];
    tx.all("emojiPackItem.create", sql, &args).await?;
    // Any change sends the pack back to be looked at: it must not be approved empty and filled afterwards.
    let sql = r#"update emoji_pack set "itemCount" = "itemCount" + 1, status = 'PENDING', "updatedAt" = $2
        where id = $1 returning id"#;
    if tx.all("emojiPack.filled", sql, &[&pack.id, &now]).await?.is_empty() {
        return Err(Fail::broke("the pack is gone"));
    }
    tx.commit().await?;
    let item = Item { id, name: new.name, kind: new.kind.to_owned(), url, alt: new.alt, animated };
    Ok(Reply::json(&Added { item })?.status(StatusCode::CREATED))
}

struct Removed(String);

impl Input for Removed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Removed(valid::object(given.body)?.must("itemId", valid::text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Done = Done { ok: true };

async fn remove_item(ctx: Ctx, Removed(item): Removed) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let pack = owned(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select "packId" from emoji_pack_item where id = $1"#;
    let found = ctx.db.one("emojiPackItem.byId", sql, &[&item]).await?;
    if found.map(|row| row.try_get::<_, String>(0)).transpose()?.is_none_or(|of| of != pack.id) {
        return Ok(Reply::error(404, "Item not found."));
    }
    let tx = ctx.db.begin().await?;
    let sql = "delete from emoji_pack_item where id = $1 returning id";
    if tx.all("emojiPackItem.delete", sql, &[&item]).await?.is_empty() {
        return Err(Fail::broke("the item is gone"));
    }
    let sql = r#"update emoji_pack set "itemCount" = "itemCount" - 1, "updatedAt" = $2 where id = $1"#;
    tx.all("emojiPack.emptied", sql, &[&pack.id, &At::now()]).await?;
    tx.commit().await?;
    Reply::json(&DONE)
}

async fn subscribe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let found = by_slug(&ctx, ctx.param("slug")).await?.filter(|pack| pack.is_usable_by(Some(me)));
    let Some(pack) = found else { return Ok(Reply::error(404, NO_PACK)) };
    let sql = r#"select count(*) from emoji_pack_subscription where "userId" = $1"#;
    let row = ctx.db.one("emojiPackSubscription.count", sql, &[me]).await?;
    let count = row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))?;
    if count >= MOST_INSTALLED {
        return Ok(Reply::error(400, "You can install at most 200 packs."));
    }
    if !is_installed(&ctx, &pack.id, me).await? {
        let tx = ctx.db.begin().await?;
        let now = At::now();
        let sql = r#"insert into emoji_pack_subscription ("packId", "userId", position, "createdAt")
            values ($1, $2, $3, $4)"#;
        // Below `MOST_INSTALLED`, so it fits.
        tx.all("emojiPackSubscription.create", sql, &[&pack.id, me, &(count as i32), &now]).await?;
        let sql = r#"update emoji_pack set "subscriberCount" = "subscriberCount" + 1, "updatedAt" = $2 where id = $1"#;
        tx.all("emojiPack.installed", sql, &[&pack.id, &now]).await?;
        tx.commit().await?;
    }
    Reply::json(&DONE)
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(pack) = by_slug(&ctx, ctx.param("slug")).await? else { return Reply::json(&DONE) };
    if is_installed(&ctx, &pack.id, me).await? {
        let tx = ctx.db.begin().await?;
        let sql = r#"delete from emoji_pack_subscription where "packId" = $1 and "userId" = $2 returning "packId""#;
        if tx.all("emojiPackSubscription.delete", sql, &[&pack.id, me]).await?.is_empty() {
            return Err(Fail::broke("the subscription is gone"));
        }
        let sql = r#"update emoji_pack set "subscriberCount" = "subscriberCount" - 1, "updatedAt" = $2 where id = $1"#;
        tx.all("emojiPack.removed", sql, &[&pack.id, &At::now()]).await?;
        tx.commit().await?;
    }
    Reply::json(&DONE)
}
