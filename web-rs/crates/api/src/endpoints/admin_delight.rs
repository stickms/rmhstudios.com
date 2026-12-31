//! The desk's small delights (`lib/delight/*.server.ts`): the April Fools switch, the site-wide hunt, the museum's
//! eras and the community's translations. Only admins reach any of these.

use http::{Method, StatusCode, header};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, object, one_of, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    const TRANSLATIONS: &str = "/api/admin/delight/translations";
    vec![
        endpoint(Method::GET, "/api/admin/delight/fools", fools).limit(READ),
        endpoint(Method::POST, "/api/admin/delight/fools", set_fools).limit(WRITE),
        endpoint(Method::GET, "/api/admin/delight/hunts", hunts).limit(READ),
        endpoint(Method::POST, "/api/admin/delight/hunts", create_hunt).limit(WRITE),
        endpoint(Method::PATCH, "/api/admin/delight/hunts/$id", switch_hunt).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/delight/hunts/$id", delete_hunt).limit(WRITE),
        endpoint(Method::POST, "/api/admin/delight/museum", create_era).limit(WRITE),
        endpoint(Method::PUT, "/api/admin/delight/museum/$id", update_era).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/delight/museum/$id", delete_era).limit(WRITE),
        endpoint(Method::GET, TRANSLATIONS, suggestions).limit(READ),
        endpoint(Method::POST, "/api/admin/delight/translations/$id", review).limit(WRITE),
        endpoint(Method::GET, "/api/admin/delight/translations/export", export).limit(READ),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

const CONFIG: &str = "delight:config";
const MUSEUM: &str = "delight:museum";

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

#[derive(Serialize)]
struct Made {
    id: String,
}

fn made(id: String) -> Result<Reply, Fail> {
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

// --- April Fools ---------------------------------------------------------------------------------------------------

/// `getDelightConfig`, kept as Node keeps it.
#[derive(Serialize, Deserialize)]
struct Config {
    fools: bool,
    hunt: bool,
}

#[derive(Serialize)]
struct Fools {
    fools: bool,
}

async fn fools(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = r#"select coalesce((select value = '1' from delight_setting where key = 'aprilfools'), false),
            exists (select 1 from hunt where active)"#;
        let row = ctx.db.one("delightSetting.config", sql, &[]).await?;
        let row = row.ok_or_else(|| Fail::broke("no config"))?;
        Ok::<_, Fail>(Config { fools: row.try_get(0)?, hunt: row.try_get(1)? })
    };
    let config = ctx.cache.get(CONFIG, Keep::ms(60_000).here(), load).await?;
    Reply::json(&Fools { fools: config.fools })
}

struct Switch {
    on: bool,
}

impl Input for Switch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Switch { on: object(given.body)?.must("on", boolean)? })
    }
}

async fn set_fools(ctx: Ctx, Switch { on }: Switch) -> Result<Reply, Fail> {
    let value = if on { "1" } else { "0" };
    let sql = r#"insert into delight_setting (key, value, "updatedAt") values ('aprilfools', $1, $2)
        on conflict (key) do update set value = excluded.value, "updatedAt" = excluded."updatedAt""#;
    ctx.db.all("delightSetting.set", sql, &[&value, &At::now()]).await?;
    ctx.cache.drop_key(CONFIG).await;
    Reply::json(&Fools { fools: on })
}

// --- the hunt ------------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Finishers {
    progress: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Clue {
    position: i32,
    clue_text: String,
    hint: String,
    answer: String,
    hidden_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hunt {
    id: String,
    title: String,
    active: bool,
    created_at: At,
    #[serde(rename = "_count")]
    count: Finishers,
    clues: Vec<Clue>,
}

#[derive(Serialize)]
struct Hunts {
    hunts: Vec<Hunt>,
}

async fn hunts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select h.id, h.title, h.active, h."createdAt",
        (select count(*) from hunt_progress p where p."huntId" = h.id and p."finishedAt" is not null)
        from hunt h order by h."createdAt" desc, h.id limit 20"#;
    let mut hunts = Vec::new();
    for row in ctx.db.all("hunt.list", sql, &[]).await? {
        hunts.push(Hunt {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            active: row.try_get(2)?,
            created_at: row.try_get(3)?,
            count: Finishers { progress: row.try_get(4)? },
            clues: Vec::new(),
        });
    }
    let ids: Vec<String> = hunts.iter().map(|hunt| hunt.id.clone()).collect();
    let sql = r#"select "huntId", position, "clueText", hint, answer, "hiddenPath" from hunt_clue
        where "huntId" = any($1) order by position"#;
    for row in ctx.db.all("huntClue.of", sql, &[&ids]).await? {
        let of: String = row.try_get(0)?;
        if let Some(hunt) = hunts.iter_mut().find(|hunt| hunt.id == of) {
            hunt.clues.push(Clue {
                position: row.try_get(1)?,
                clue_text: row.try_get(2)?,
                hint: row.try_get(3)?,
                answer: row.try_get(4)?,
                hidden_path: row.try_get(5)?,
            });
        }
    }
    Reply::json(&Hunts { hunts })
}

/// `normalizeAnswer`: small letters, nothing but letters, numbers and single spaces.
fn normalized(answer: &str) -> String {
    let lower = answer.to_lowercase();
    let kept: String = lower.chars().filter(|c| js::is_letter(*c) || js::is_number(*c) || js::is_space(*c)).collect();
    kept.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

struct NewClue {
    clue_text: String,
    hint: String,
    answer: String,
    hidden_path: String,
}

struct NewHunt {
    title: String,
    clues: Vec<NewClue>,
}

/// `sitePathSchema`: a path of this site.
fn is_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b))
}

impl Input for NewHunt {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let clue = |value| {
            let fields = object(value)?;
            Ok(NewClue {
                clue_text: fields.must("clueText", trimmed(2..=500))?.to_owned(),
                hint: fields.maybe("hint", trimmed(0..=300))?.unwrap_or("").to_owned(),
                answer: fields.must("answer", trimmed(1..=120))?.to_owned(),
                hidden_path: {
                    let path = fields.must("hiddenPath", trimmed(1..=200))?;
                    Some(path).filter(|path| is_path(path)).ok_or(No)?.to_owned()
                },
            })
        };
        Ok(NewHunt {
            title: fields.must("title", trimmed(2..=120))?.to_owned(),
            clues: fields.must("clues", array(1..=20, clue))?,
        })
    }
}

async fn create_hunt(ctx: Ctx, new: NewHunt) -> Result<Reply, Fail> {
    let hunt = id::cuid();
    let tx = ctx.db.begin().await?;
    tx.all("hunt.create", "insert into hunt (id, title) values ($1, $2)", &[&hunt, &new.title]).await?;
    for (at, clue) in new.clues.iter().enumerate() {
        let sql = r#"insert into hunt_clue (id, "huntId", position, "clueText", hint, answer, "hiddenPath")
            values ($1, $2, $3, $4, $5, $6, $7)"#;
        let position = i32::try_from(at + 1).map_err(Fail::broke)?;
        let answer = normalized(&clue.answer);
        let args = [
            &id::cuid() as _,
            &hunt as _,
            &position as _,
            &clue.clue_text as _,
            &clue.hint as _,
            &answer as _,
            &clue.hidden_path as _,
        ];
        tx.all("huntClue.create", sql, &args).await?;
    }
    tx.commit().await?;
    made(hunt)
}

struct Activation {
    active: bool,
}

impl Input for Activation {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Activation { active: object(given.body)?.must("active", boolean)? })
    }
}

async fn switch_hunt(ctx: Ctx, Activation { active }: Activation) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if ctx.db.one("hunt.exists", "select id from hunt where id = $1", &[&id]).await?.is_none() {
        return Ok(not_found());
    }
    let tx = ctx.db.begin().await?;
    if active {
        tx.all("hunt.stopOthers", "update hunt set active = false where active", &[]).await?;
    }
    let sql = "update hunt set active = $2 where id = $1 returning id";
    // It may have been removed meanwhile, which Node's `update` throws for, undoing the rest.
    if tx.all("hunt.switch", sql, &[&id, &active]).await?.is_empty() {
        return Err(Fail::broke("the hunt is not there any more"));
    }
    tx.commit().await?;
    ctx.cache.drop_key(CONFIG).await;
    done()
}

async fn delete_hunt(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    ctx.db.all("hunt.delete", "delete from hunt where id = $1", &[&ctx.param("id")]).await?;
    ctx.cache.drop_key(CONFIG).await;
    done()
}

// --- the museum ----------------------------------------------------------------------------------------------------

struct Era {
    date: String,
    title: String,
    body: String,
    image_url: Option<String>,
}

impl Input for Era {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let day = |value: &'_ js::Json| {
            let text = value.as_str().ok_or(No)?;
            let shaped = text.len() == 10
                && text.bytes().enumerate().all(|(at, b)| {
                    if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() }
                });
            Some(text.to_owned()).filter(|_| shaped).ok_or(No)
        };
        let image = fields.nullable("imageUrl", |value| {
            let text = trimmed(0..=500)(value)?;
            let fine = text.starts_with("https://") && url::Url::parse(text).is_ok();
            Some(text.to_owned()).filter(|_| fine).ok_or(No)
        })?;
        Ok(Era {
            date: fields.must("eraDate", day)?,
            title: fields.must("title", trimmed(2..=120))?.to_owned(),
            body: fields.must("body", trimmed(2..=2000))?.to_owned(),
            image_url: image.flatten(),
        })
    }
}

impl Era {
    /// `new Date(`${eraDate}T00:00:00Z`)`: a day past the month's end runs on, and a month that there is not fails.
    fn at(&self) -> Result<At, Fail> {
        At::parse(&format!("{}T00:00:00Z", self.date)).ok_or_else(|| Fail::broke("no such day"))
    }
}

async fn create_era(ctx: Ctx, era: Era) -> Result<Reply, Fail> {
    let id = id::cuid();
    let sql = r#"insert into site_era (id, "eraDate", title, body, "imageUrl")
        values ($1, $2::timestamp::date, $3, $4, $5)"#;
    ctx.db.all("siteEra.create", sql, &[&id, &era.at()?, &era.title, &era.body, &era.image_url]).await?;
    ctx.cache.drop_key(MUSEUM).await;
    made(id)
}

async fn update_era(ctx: Ctx, era: Era) -> Result<Reply, Fail> {
    let sql = r#"update site_era set "eraDate" = $2::timestamp::date, title = $3, body = $4, "imageUrl" = $5
        where id = $1 returning id"#;
    let args = [&ctx.param("id") as _, &era.at()? as _, &era.title as _, &era.body as _, &era.image_url as _];
    let rows = ctx.db.all("siteEra.update", sql, &args).await?;
    ctx.cache.drop_key(MUSEUM).await;
    if rows.is_empty() {
        return Ok(not_found());
    }
    done()
}

async fn delete_era(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    ctx.db.all("siteEra.delete", "delete from site_era where id = $1", &[&ctx.param("id")]).await?;
    ctx.cache.drop_key(MUSEUM).await;
    done()
}

// --- translations --------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Suggestion {
    id: String,
    ns: String,
    key: String,
    text: String,
    votes: i32,
}

#[derive(Serialize)]
struct Queue {
    suggestions: Vec<Suggestion>,
}

struct Locale(String);

impl Input for Locale {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("locale", 0..=8)?.map(|locale| Locale(locale.to_owned())).ok_or(Invalid::Query)
    }
}

async fn suggestions(ctx: Ctx, Locale(locale): Locale) -> Result<Reply, Fail> {
    if locale == "en" || !ctx.build.locales.contains(&locale) {
        return Ok(Reply::error(400, "Unknown locale"));
    }
    let sql = r#"select id, ns, key, text, votes from translation_suggestion where locale = $1 and status = 'open'
        order by votes desc, "createdAt", id limit 100"#;
    let mut suggestions = Vec::new();
    for row in ctx.db.all("translationSuggestion.queue", sql, &[&locale]).await? {
        suggestions.push(Suggestion {
            id: row.try_get(0)?,
            ns: row.try_get(1)?,
            key: row.try_get(2)?,
            text: row.try_get(3)?,
            votes: row.try_get(4)?,
        });
    }
    Reply::json(&Queue { suggestions })
}

struct Review {
    status: &'static str,
}

impl Input for Review {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Review { status: object(given.body)?.must("status", one_of(&["accepted", "rejected"]))? })
    }
}

async fn review(ctx: Ctx, Review { status }: Review) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = "select locale, ns, key from translation_suggestion where id = $1";
    let Some(found) = ctx.db.one("translationSuggestion.of", sql, &[&id]).await? else { return Ok(not_found()) };
    let (locale, ns, key): (String, String, String) = (found.try_get(0)?, found.try_get(1)?, found.try_get(2)?);
    let tx = ctx.db.begin().await?;
    if status == "accepted" {
        // One accepted wording per string.
        let sql = r#"update translation_suggestion set status = 'rejected'
            where locale = $1 and ns = $2 and key = $3 and status = 'accepted' and id <> $4"#;
        tx.all("translationSuggestion.replace", sql, &[&locale, &ns, &key, &id]).await?;
    }
    let sql = "update translation_suggestion set status = $2 where id = $1 returning id";
    if tx.all("translationSuggestion.review", sql, &[&id, &status]).await?.is_empty() {
        return Err(Fail::broke("the suggestion is not there any more"));
    }
    tx.commit().await?;
    done()
}

/// The members of an object in the order they were put there, as `JSON.stringify` writes them: names that are list
/// indexes first, by their number.
struct Object<T>(Vec<(String, T)>);

impl<T> Object<T> {
    /// The member `name`. Whatever is put in comes sorted, so it is the last one or a new one.
    fn entry(&mut self, name: &str, empty: impl FnOnce() -> T) -> Option<&mut T> {
        if self.0.last().is_none_or(|(known, _)| known != name) {
            self.0.push((name.to_owned(), empty()));
        }
        self.0.last_mut().map(|(_, value)| value)
    }
}

impl<T: Serialize> Serialize for Object<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let index = |name: &str| name.parse::<u32>().ok().filter(|n| *n < u32::MAX && n.to_string() == name);
        let mut indexed: Vec<_> = self.0.iter().filter_map(|pair| Some((index(&pair.0)?, pair))).collect();
        indexed.sort_by_key(|(n, _)| *n);
        let named = self.0.iter().filter(|pair| index(&pair.0).is_none());
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in indexed.into_iter().map(|(_, pair)| pair).chain(named) {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

struct Exported(Option<String>);

impl Input for Exported {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Exported(given.query.text("locale", 0..=8)?.filter(|locale| !locale.is_empty()).map(str::to_owned)))
    }
}

async fn export(ctx: Ctx, Exported(locale): Exported) -> Result<Reply, Fail> {
    let sql = r#"select locale, ns, key, text from translation_suggestion
        where status = 'accepted' and ($1::text is null or locale = $1) order by locale, ns, key, id limit 20000"#;
    let mut all: Object<Object<Object<String>>> = Object(Vec::new());
    for row in ctx.db.all("translationSuggestion.accepted", sql, &[&locale]).await? {
        let (locale, ns, key): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let text: String = row.try_get(3)?;
        let by_ns = all.entry(&locale, || Object(Vec::new()));
        let by_key = by_ns.and_then(|by_ns| by_ns.entry(&ns, || Object(Vec::new())));
        if let Some(value) = by_key.and_then(|by_key| by_key.entry(&key, String::new)) {
            *value = text;
        }
    }
    let body = serde_json::to_string_pretty(&all).map_err(Fail::broke)?;
    let mut reply = Reply { status: StatusCode::OK, headers: Default::default(), body: body.into() };
    reply = reply.header(header::CONTENT_TYPE, "application/json");
    Ok(reply.header(header::CONTENT_DISPOSITION, r#"attachment; filename="community-translations.json""#))
}
