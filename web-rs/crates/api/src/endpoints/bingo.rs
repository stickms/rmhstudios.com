//! Bingo sets saved to an account (`lib/toolbox/bingo-sets.server.ts`) and how one is drawn in a list: the reading and
//! the dealing of `lib/toolbox/bingo.ts`. Inviting somebody tells them, and stays Node's.

use std::collections::HashSet;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{No, boolean, integer, object, one_of, text};
use crate::visible;

const MOST_SETS: i64 = 100;
const PUBLIC_PAGE: usize = 24;
const ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
const ACCENT: &str = "#b33507";
const KINDS: &[&str] = &["words", "balls75", "balls90"];
const GOALS: &[&str] = &["line", "two-lines", "corners", "full"];
const VISIBILITIES: &[&str] = &["PRIVATE", "INVITED", "UNLISTED", "PUBLIC"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/toolbox/bingo-sets", mine).limit(READ),
        endpoint(Method::POST, "/api/toolbox/bingo-sets", create).limit(WRITE),
        endpoint(Method::GET, "/api/toolbox/bingo-sets/public", public).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/toolbox/bingo-sets/$id", open).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/toolbox/bingo-sets/$id", save).limit(Limit::new("bingo-set-save", 90.0, 60_000)),
        endpoint(Method::PATCH, "/api/toolbox/bingo-sets/$id", show).limit(WRITE),
        endpoint(Method::DELETE, "/api/toolbox/bingo-sets/$id", remove).limit(WRITE),
        endpoint(Method::GET, "/api/toolbox/bingo-sets/$id/people", people_of).limit(READ),
        endpoint(Method::DELETE, "/api/toolbox/bingo-sets/$id/people", leave).limit(WRITE),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

// ── A setup ──

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    kind: &'static str,
    title: String,
    header: String,
    text: String,
    size: i64,
    free: bool,
    free_text: String,
    cards: i64,
    accent: String,
    goal: &'static str,
    seed: String,
}

fn accent(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn seed(text: &str) -> bool {
    (1..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// `parseSetup`: each field is checked and falls back on its own.
fn parse(stored: &Any, title: &str) -> Setup {
    let text = |name: &str, most: usize, fallback: &str| {
        stored
            .get(name)
            .and_then(Any::as_str)
            .map_or_else(|| fallback.to_owned(), |text| js::head(text, most).to_owned())
    };
    let named = |name: &str, list: &'static [&'static str]| {
        let held = stored.get(name).and_then(Any::as_str);
        list.iter().find(|known| held == Some(**known)).copied().unwrap_or(list[0])
    };
    let cards = stored.get("cards").and_then(Any::as_f64).filter(|n| n.is_finite()).map_or(10, |n| n.floor() as i64);
    let size = stored.get("size").and_then(Any::as_f64);
    Setup {
        kind: named("kind", KINDS),
        title: js::head(title, 80).to_owned(),
        header: text("header", 24, "BINGO"),
        text: text("text", 40_000, ""),
        size: [3, 4, 5].into_iter().find(|known| size == Some(f64::from(*known))).map_or(5, i64::from),
        free: stored.get("free").and_then(Any::as_bool).unwrap_or(true),
        free_text: text("freeText", 40, ""),
        cards: cards.clamp(1, 200),
        accent: stored.get("accent").and_then(Any::as_str).filter(|text| accent(text)).unwrap_or(ACCENT).to_owned(),
        goal: named("goal", GOALS),
        seed: stored.get("seed").and_then(Any::as_str).filter(|text| seed(text)).unwrap_or("start").to_owned(),
    }
}

/// `parseBingoItems`: one square a line, repeats dropped whatever their case; a single line is split on commas.
fn items(text: &str) -> Vec<String> {
    let mut lines = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
    let filled: Vec<&str> = lines.by_ref().filter(|line| !js::trim(line).is_empty()).collect();
    let parts: Vec<&str> = match filled.as_slice() {
        [only] if only.contains([',', ';']) => only.split([',', ';']).collect(),
        _ => text.split('\n').collect(),
    };
    let mut seen = HashSet::new();
    parts
        .iter()
        .map(|part| js::trim(part))
        .filter(|part| !part.is_empty() && seen.insert(part.to_lowercase()))
        .take(500)
        .map(str::to_owned)
        .collect()
}

fn has_free(kind: &str, size: i64, free: bool) -> bool {
    kind != "balls90" && free && (kind == "balls75" || size % 2 == 1)
}

/// `storedSetup`: what its kind uses and the defaults do not say.
fn stored(setup: &Setup) -> Result<Any, Fail> {
    let mut fields: Vec<(String, Any)> = Vec::new();
    let mut put = |name: &str, value: Result<Vec<u8>, serde_json::Error>| -> Result<(), Fail> {
        let value = Any::parse(&value?).ok_or_else(|| Fail::broke("no JSON"))?;
        fields.push((name.to_owned(), value));
        Ok(())
    };
    let words = setup.kind == "words";
    if !words {
        put("kind", js::stringify(setup.kind))?;
    }
    put("seed", js::stringify(&setup.seed))?;
    if setup.header != "BINGO" {
        put("header", js::stringify(&setup.header))?;
    }
    if setup.cards != 10 {
        put("cards", js::stringify(&setup.cards))?;
    }
    if setup.accent != ACCENT {
        put("accent", js::stringify(&setup.accent))?;
    }
    if setup.goal != "line" {
        put("goal", js::stringify(setup.goal))?;
    }
    if words {
        if setup.size != 5 {
            put("size", js::stringify(&setup.size))?;
        }
        let list = items(&setup.text).join("\n");
        if !list.is_empty() {
            put("text", js::stringify(&list))?;
        }
    }
    if has_free(setup.kind, setup.size, true) && !setup.free {
        put("free", js::stringify(&false))?;
    }
    if has_free(setup.kind, setup.size, setup.free) && !setup.free_text.is_empty() {
        put("freeText", js::stringify(&setup.free_text))?;
    }
    Ok(Any::Object(fields))
}

// ── Dealing its first card ──

/// The site's seeded generator (`mulberry32`), started from an FNV-1a hash of the key, as 32-bit words.
struct Words(u32);

impl Words {
    fn of(key: &str) -> Words {
        let hash = key.encode_utf16().fold(2_166_136_261_u32, |h, unit| (h ^ u32::from(unit)).wrapping_mul(16_777_619));
        Words(hash)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        u64::from(t ^ (t >> 14))
    }

    /// `randomInt`.
    fn below(&mut self, most: usize) -> usize {
        const RANGE: u64 = 1 << 32;
        let most = most as u64;
        let limit = RANGE - RANGE % most;
        loop {
            let word = self.next();
            if word < limit {
                return (word % most) as usize;
            }
        }
    }

    /// `secureShuffle`.
    fn shuffled<T>(&mut self, mut list: Vec<T>) -> Vec<T> {
        for at in (1..list.len()).rev() {
            list.swap(at, self.below(at + 1));
        }
        list
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Cell {
    Item { value: String },
    Free,
    Blank,
}

#[derive(Serialize)]
struct Card {
    rows: usize,
    cols: usize,
    cells: Vec<Cell>,
}

fn item(value: impl ToString) -> Cell {
    Cell::Item { value: value.to_string() }
}

/// `dealCards` for one card.
fn deal(setup: &Setup) -> Option<Card> {
    let free = has_free(setup.kind, setup.size, setup.free);
    let mut source = Words::of(&format!("{}:0", setup.seed));
    match setup.kind {
        "words" => {
            let pool = items(&setup.text);
            let size = setup.size as usize;
            let needed = size * size - usize::from(free);
            if pool.len() < needed {
                return None;
            }
            let mut cells: Vec<Cell> = source.shuffled(pool).into_iter().take(needed).map(item).collect();
            if free {
                cells.insert(size * size / 2, Cell::Free);
            }
            Some(Card { rows: size, cols: size, cells })
        }
        "balls75" => {
            let columns: Vec<Vec<usize>> = (0..5)
                .map(|c| source.shuffled((c * 15 + 1..=c * 15 + 15).collect()).into_iter().take(5).collect())
                .collect();
            let cells =
                (0..25).map(|i| if free && i == 12 { Cell::Free } else { item(columns[i % 5][i / 5]) }).collect();
            Some(Card { rows: 5, cols: 5, cells })
        }
        _ => {
            let mut counts = [1_usize; 9];
            let mut left = 6;
            while left > 0 {
                let c = source.below(9);
                if counts[c] >= 3 {
                    continue;
                }
                counts[c] += 1;
                left -= 1;
            }
            let mut cells = vec![Cell::Blank; 27];
            let mut room = [5_usize; 3];
            let mut order = source.shuffled((0..9).collect::<Vec<usize>>());
            order.sort_by(|a, b| counts[*b].cmp(&counts[*a]));
            for c in order {
                let mut rows = source.shuffled(vec![0, 1, 2]);
                rows.sort_by(|a, b| room[*b].cmp(&room[*a]));
                rows.truncate(counts[c]);
                rows.sort_unstable();
                let from = if c == 0 { 1 } else { c * 10 };
                let to = if c == 8 { 90 } else { c * 10 + 9 };
                let mut numbers = source.shuffled((from..=to).collect::<Vec<usize>>());
                numbers.truncate(rows.len());
                numbers.sort_unstable();
                for (row, number) in rows.into_iter().zip(numbers) {
                    room[row] -= 1;
                    cells[row * 9 + c] = item(number);
                }
            }
            Some(Card { rows: 3, cols: 9, cells })
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Face {
    header: String,
    free_text: String,
    accent: String,
    seed: String,
    card: Option<Card>,
}

fn face(setup: Setup) -> Face {
    let card = deal(&setup);
    Face { header: setup.header, free_text: setup.free_text, accent: setup.accent, seed: setup.seed, card }
}

// ── Lists ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    title: String,
    visibility: String,
    role: &'static str,
    updated_at: At,
    face: Face,
    owner: Option<Person>,
}

/// A set `s`, its owner as a person, and whether the reader edits it.
fn select(extra: &str) -> String {
    format!(
        r#"select s.id, s.title, s.visibility::text, s.setup, s."updatedAt", s."userId", {extra}, {}
            from bingo_set s join {} on u.id = s."userId""#,
        people::COLUMNS,
        people::FROM
    )
}
const PERSON: usize = 7;

fn listed(ctx: &Ctx, row: &Row, role: &'static str) -> Result<Listed, Fail> {
    let title: String = row.try_get(1)?;
    let setup = parse(&row.try_get::<_, Any>(3)?, &title);
    Ok(Listed {
        id: row.try_get(0)?,
        visibility: row.try_get(2)?,
        role,
        updated_at: row.try_get(4)?,
        face: face(setup),
        owner: match role {
            "owner" => None,
            _ => Some(Person::read(&ctx.app, row, PERSON)?),
        },
        title,
    })
}

/// An owner whose sets others may open, at `now`.
fn live(now: &str) -> String {
    format!(r#"(u."bannedUntil" is null or u."bannedUntil" <= {now})"#)
}

#[derive(Serialize)]
struct Sets {
    sets: Vec<Listed>,
}

async fn mine(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let own = format!(r#"{} where s."userId" = $1 order by s."updatedAt" desc, s.id asc limit 100"#, select("false"));
    let shared = format!(
        r#"{} join bingo_set_member m on m."setId" = s.id and m."userId" = $1
            where not s.hidden and {} and (m.editor or s.visibility::text <> 'PRIVATE')
            order by s."updatedAt" desc, s.id asc limit 100"#,
        select("m.editor"),
        live("$2")
    );
    let now = At::now();
    let args: [&dyn Arg; 2] = [&me, &now];
    let (own, shared) = tokio::try_join!(
        ctx.db.all("bingoSet.mine", &own, &args[..1]),
        ctx.db.all("bingoSet.shared", &shared, &args),
    )?;
    let mut sets = Vec::new();
    for row in &own {
        sets.push(listed(&ctx, row, "owner")?);
    }
    for row in &shared {
        let role = if row.try_get(6)? { "editor" } else { "viewer" };
        sets.push(listed(&ctx, row, role)?);
    }
    sets.sort_by_key(|set| std::cmp::Reverse(set.updated_at));
    private(&Sets { sets })
}

struct After(Option<String>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(After(given.query.text("cursor", 0..=10)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Page {
    sets: Vec<Listed>,
    next: Option<String>,
}

async fn public(ctx: Ctx, After(cursor): After) -> Result<Reply, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let blocked = visible::blocked(&ctx.app, me.as_deref()).await?;
    let mut sql = Sql::new(&select("false"));
    let now = sql.arg(At::now());
    sql.push(&format!(r#" where s.visibility::text = 'PUBLIC' and not s.hidden and {}"#, live(&now)));
    visible::not_by(&mut sql, "s", blocked);
    // A cursor is the place of its row, wherever that is, and one row from there on is dropped.
    let skip = usize::from(cursor.is_some());
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and (s."updatedAt", s.id) <= (select "updatedAt", id from bingo_set where id = {cursor})"#
        ));
    }
    sql.push(&format!(r#" order by s."updatedAt" desc, s.id desc limit {}"#, PUBLIC_PAGE + 1 + skip));
    let rows = sql.all(&ctx.db, "bingoSet.public").await?;
    let rows: Vec<&Row> = rows.iter().skip(skip).collect();
    let mut sets = Vec::new();
    for row in rows.iter().take(PUBLIC_PAGE) {
        let owner: String = row.try_get(5)?;
        let set = listed(&ctx, row, if me.as_deref() == Some(owner.as_str()) { "owner" } else { "viewer" })?;
        if set.face.card.is_some() {
            sets.push(set);
        }
    }
    let next = match rows.len() > PUBLIC_PAGE {
        true => Some(rows[PUBLIC_PAGE - 1].try_get(0)?),
        false => None,
    };
    private(&Page { sets, next })
}

// ── One set ──

struct Since(Option<String>);

impl Input for Since {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Since(given.query.text("since", 0..=40)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct View {
    setup: Setup,
    visibility: String,
    role: &'static str,
    version: At,
    tag: String,
    owner: Option<Person>,
    member: bool,
    shared: bool,
    hidden: bool,
}

#[derive(Serialize)]
struct Opened {
    set: Option<View>,
}

async fn open(ctx: Ctx, Since(since): Since) -> Result<Reply, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let id = ctx.param("id").to_owned();
    let sql = format!(
        r#"select s.id, s.title, s.visibility::text, s.setup, s."updatedAt", s."userId", s.hidden, u."bannedUntil",
            (select m.editor from bingo_set_member m where m."setId" = s.id and m."userId" = $2),
            (select count(*) from bingo_set_member m where m."setId" = s.id), {}
            from bingo_set s join {} on u.id = s."userId" where s.id = $1"#,
        people::COLUMNS,
        people::FROM
    );
    let viewer = me.clone().unwrap_or_default();
    let row = ctx.db.one("bingoSet.byId", &sql, &[&id, &viewer]).await?.ok_or_else(not_found)?;
    let visibility: String = row.try_get(2)?;
    let owner: String = row.try_get(5)?;
    let hidden: bool = row.try_get(6)?;
    let banned: Option<At> = row.try_get(7)?;
    let invited: Option<bool> = row.try_get(8)?;
    let members: i64 = row.try_get(9)?;

    // `roleIn`.
    let role = if me.as_deref() == Some(owner.as_str()) {
        "owner"
    } else {
        if hidden || banned.is_some_and(|until| until > At::now()) {
            return Err(not_found());
        }
        let open = matches!(visibility.as_str(), "UNLISTED" | "PUBLIC");
        let editor = invited == Some(true);
        if !open && !editor && !(invited.is_some() && visibility == "INVITED") {
            return Err(not_found());
        }
        if let Some(me) = &me {
            let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
                or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
            if ctx.db.one("userBlock.either", sql, &[&owner, me]).await?.is_some() {
                return Err(not_found());
            }
        }
        if editor { "editor" } else { "viewer" }
    };
    let version: At = row.try_get(4)?;
    let tag = format!("{}-{role}-{members}", version.0);
    if since.as_deref() == Some(tag.as_str()) {
        return private(&Opened { set: None });
    }
    let title: String = row.try_get(1)?;
    let named = role == "owner" || invited.is_some() || visibility == "PUBLIC";
    private(&Opened {
        set: Some(View {
            setup: parse(&row.try_get::<_, Any>(3)?, &title),
            owner: match named {
                true => Some(Person::read(&ctx.app, &row, 10)?),
                false => None,
            },
            member: role != "owner" && invited.is_some(),
            shared: role != "owner" || members > 0,
            hidden,
            visibility,
            role,
            version,
            tag,
        }),
    })
}

/// `setup` of a body: every field there and as the schema says.
fn sent(value: &Any) -> Result<Setup, No> {
    let fields = object(value)?;
    let whole = |name: &str, most: usize| fields.must(name, text(0..=most)).map(str::to_owned);
    let held = |name: &str, fits: fn(&str) -> bool| {
        fields.must(name, |value| value.as_str().filter(|text| fits(text)).map(str::to_owned).ok_or(No))
    };
    Ok(Setup {
        kind: fields.must("kind", one_of(KINDS))?,
        title: whole("title", 80)?,
        header: whole("header", 24)?,
        text: whole("text", 40_000)?,
        size: fields.must("size", integer(3..=5))?,
        free: fields.must("free", boolean)?,
        free_text: whole("freeText", 40)?,
        cards: fields.must("cards", integer(1..=200))?,
        accent: held("accent", accent)?,
        goal: fields.must("goal", one_of(GOALS))?,
        seed: held("seed", seed)?,
    })
}

/// `z.iso.datetime()`: a day and a time to the second, in UTC.
fn moment(value: &Any) -> Result<At, No> {
    let written = value.as_str().ok_or(No)?;
    let body = written.strip_suffix('Z').ok_or(No)?;
    let (clock, fraction) = body.split_once('.').map_or((body, None), |(clock, rest)| (clock, Some(rest)));
    let shaped = clock.len() == 19
        && clock.bytes().enumerate().all(|(at, b)| match at {
            4 | 7 => b == b'-',
            10 => b == b'T',
            13 | 16 => b == b':',
            _ => b.is_ascii_digit(),
        })
        && fraction.is_none_or(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
    if !shaped || crate::zone::parse_key(&clock[..10]).is_none() || &clock[11..13] > "23" {
        return Err(No);
    }
    At::parse(written).ok_or(No)
}

struct NewSet(Setup);

impl Input for NewSet {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewSet(object(given.body)?.must("setup", sent)?))
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

/// Ten characters of the alphabet, each as likely as the next.
fn new_id() -> String {
    let most = 256 - 256 % ALPHABET.len();
    let mut id = String::new();
    while id.len() < 10 {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
        for byte in bytes {
            if id.len() < 10 && usize::from(byte) < most {
                id.push(char::from(ALPHABET[usize::from(byte) % ALPHABET.len()]));
            }
        }
    }
    id
}

async fn create(ctx: Ctx, NewSet(setup): NewSet) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("bingoSet.lock", lock, &[&format!("bingo-sets:{me}")]).await?;
    let count = r#"select count(*) from bingo_set where "userId" = $1"#;
    let held: i64 = match tx.one("bingoSet.count", count, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if held >= MOST_SETS {
        return Ok(Reply::error(409, "This account holds as many bingo sets as it can"));
    }
    let id = new_id();
    let sql = r#"insert into bingo_set (id, "userId", title, setup, "updatedAt") values ($1, $2, $3, $4, $5)"#;
    let args: [&dyn Arg; 5] = [&id, &me, &js::trim(&setup.title).to_owned(), &stored(&setup)?, &At::now()];
    tx.all("bingoSet.create", sql, &args).await?;
    tx.commit().await?;
    Reply::json(&Made { id })
}

struct Saved(Setup, At);

impl Input for Saved {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Saved(fields.must("setup", sent)?, fields.must("base", moment)?))
    }
}

#[derive(Serialize)]
struct Version {
    version: At,
}

/// The set `id` that `me` may change: their own, or one they edit that is still open to others.
fn editable() -> String {
    format!(
        r#"s.id = $1 and (s."userId" = $2 or (not s.hidden
            and exists (select 1 from "user" u where u.id = s."userId" and {})
            and exists (select 1 from bingo_set_member m where m."setId" = s.id and m."userId" = $2 and m.editor)))"#,
        live("$3")
    )
}

async fn may_change(ctx: &Ctx, id: &String, me: &String) -> Result<bool, Fail> {
    let sql = format!("select 1 from bingo_set s where {}", editable());
    Ok(ctx.db.one("bingoSet.editable", &sql, &[id, me, &At::now()]).await?.is_some())
}

async fn save(ctx: Ctx, Saved(setup, base): Saved) -> Result<Reply, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let now = At::now();
    // Later than the version it replaces even on a clock that is behind.
    let at = At(now.0.max(base.0 + 1));
    let sql = format!(
        r#"update bingo_set s set title = $4, setup = $5, "updatedAt" = $6 where {} and s."updatedAt" = $7 returning 1"#,
        editable()
    );
    let args: [&dyn Arg; 7] = [&id, &me, &now, &js::trim(&setup.title).to_owned(), &stored(&setup)?, &at, &base];
    if !ctx.db.all("bingoSet.save", &sql, &args).await?.is_empty() {
        return Reply::json(&Version { version: at });
    }
    match may_change(&ctx, &id, &me).await? {
        true => Ok(Reply::error(409, "This set has changed since")),
        false => Err(not_found()),
    }
}

struct Visibility(&'static str);

impl Input for Visibility {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Visibility(object(given.body)?.must("visibility", one_of(VISIBILITIES))?))
    }
}

async fn show(ctx: Ctx, Visibility(visibility): Visibility) -> Result<Reply, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"update bingo_set set visibility = $3::text::"BingoVisibility", "updatedAt" = $4
        where id = $1 and "userId" = $2 and not hidden returning "updatedAt""#;
    let args: [&dyn Arg; 4] = [&id, &me, &visibility, &At::now()];
    let row = ctx.db.one("bingoSet.visibility", sql, &args).await?.ok_or_else(not_found)?;
    Reply::json(&Version { version: row.try_get(0)? })
}

#[derive(Serialize)]
struct Ok_ {
    ok: bool,
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    ctx.db.all("bingoSet.delete", r#"delete from bingo_set where id = $1 and "userId" = $2"#, &[&id, &me]).await?;
    Reply::json(&Ok_ { ok: true })
}

#[derive(Serialize)]
struct Invited {
    editor: bool,
    user: Person,
}

#[derive(Serialize)]
struct People {
    people: Vec<Invited>,
}

async fn people_of(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if !may_change(&ctx, &id, &me).await? {
        return Err(not_found());
    }
    let sql = format!(
        r#"select m.editor, {} from bingo_set_member m join {} on u.id = m."userId" where m."setId" = $1
            order by m.editor desc, m."userId" asc limit 30"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("bingoSetMember.of", &sql, &[&id]).await?;
    let people = rows
        .iter()
        .map(|row| Ok(Invited { editor: row.try_get(0)?, user: Person::read(&ctx.app, row, 1)? }))
        .collect::<Result<_, Fail>>()?;
    private(&People { people })
}

struct Leaving(String);

impl Input for Leaving {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Leaving(object(given.body)?.must("userId", text(1..=64))?.to_owned()))
    }
}

async fn leave(ctx: Ctx, Leaving(user): Leaving) -> Result<Reply, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"delete from bingo_set_member m where m."setId" = $1 and m."userId" = $2
        and ($2 = $3 or exists (select 1 from bingo_set s where s.id = m."setId" and s."userId" = $3))"#;
    ctx.db.all("bingoSetMember.remove", sql, &[&id, &user, &me]).await?;
    Reply::json(&Ok_ { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_read_by_its_lines_or_by_its_commas() {
        assert_eq!(items("a\r\nB\n\nb\n c "), ["a", "B", "c"]);
        assert_eq!(items("x, y;z,"), ["x", "y", "z"]);
        assert_eq!(items("x, y\nz"), ["x, y", "z"]);
    }
}
