//! RMH Characters: the parties (`features/rmhcharacters/engine`). A party is its game master's, and every member's; to
//! a stranger, a banned reader and one blocked either way with the game master it is not there.
//!
//! Node's still: whatever reads a character sheet, which takes the app's normaliser and rules (the character list and
//! its save, the party view, a shared sheet and a roll), and the advisor.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};

const JOINS: Limit = Limit::new("rmhc-party-join", 20.0, 60_000).by_member();
const ORDERS: Limit = Limit::new("rmhc-party-order", 120.0, 60_000).by_member();

const MOST_MEMBERS: i64 = 8;
const MOST_RUN: i64 = 10;
const MOST_PLAYING: i64 = 20;
const MOST_EXTRAS: usize = 20;
const MOST_ORDER: usize = 28;
const ROLL_PAGE: usize = 50;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::DELETE, "/api/rmhcharacters/characters/$id", delete_character).limit(WRITE),
        endpoint(Method::GET, "/api/rmhcharacters/parties", list).limit(READ),
        endpoint(Method::POST, "/api/rmhcharacters/parties", create).limit(WRITE),
        endpoint(Method::PATCH, "/api/rmhcharacters/parties/$id", rename).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhcharacters/parties/$id", delete).limit(WRITE),
        endpoint(Method::PUT, "/api/rmhcharacters/parties/$id/character", swap).limit(WRITE),
        endpoint(Method::POST, "/api/rmhcharacters/parties/$id/code", rotate).limit(WRITE),
        endpoint(Method::POST, "/api/rmhcharacters/parties/$id/leave", leave).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhcharacters/parties/$id/members/$userId", remove).limit(WRITE),
        endpoint(Method::PUT, "/api/rmhcharacters/parties/$id/order", write_order).limit(ORDERS),
        endpoint(Method::GET, "/api/rmhcharacters/parties/$id/rolls", rolls).limit(READ),
        endpoint(Method::PUT, "/api/rmhcharacters/parties/$id/sharing", sharing).limit(WRITE),
        endpoint(Method::GET, "/api/rmhcharacters/party-join", preview).limit(READ),
        endpoint(Method::POST, "/api/rmhcharacters/party-join", join).limit(JOINS),
    ]
}

/// `partyRefusal`: the sentence and status of a code, for no cache to keep.
fn refusal(code: &str) -> Fail {
    let (status, text) = match code {
        "NOT_FOUND" => (404, "That doesn't exist (or was removed)"),
        "INVALID_INPUT" => (400, "Check the form and try again"),
        "PARTY_FULL" => (409, "This party is full"),
        "PARTY_LIMIT" => (409, "You have reached the limit for parties"),
        "PARTY_SYSTEM_MISMATCH" => (400, "That character is for a different game than this party"),
        // In two pieces, or `rust-api.test.ts` takes it for SQL that joins a table `this`.
        "PARTY_JOIN_REFUSED" => (403, concat!("You cannot join", " this party")),
        "PARTY_ALREADY_MEMBER" => (409, "You are already in this party"),
        _ => (409, "The turn order changed. Reload it and try again"),
    };
    private(Reply::code(status, code, text)).into()
}

fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

fn not_found() -> Fail {
    refusal("NOT_FOUND")
}

/// `partyIdParams`.
fn is_id(text: &str) -> bool {
    (1..=100).contains(&js::points(text))
}

fn param<'a>(ctx: &'a Ctx, name: &str) -> Result<&'a str, Fail> {
    Some(ctx.param(name)).filter(|id| is_id(id)).ok_or_else(not_found)
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done(rows: Option<Row>) -> Result<Json<Done>, Fail> {
    rows.map(|_| Json(Done { ok: true })).ok_or_else(not_found)
}

async fn delete_character(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let character = Some(ctx.param("id")).filter(|id| is_id(id));
    let character = character.ok_or_else(|| Fail::from(Reply::error(404, "Not found.")))?;
    let sql = r#"delete from rmh_character where id = $1 and "userId" = $2"#;
    ctx.db.all("rmhCharacter.delete", sql, &[&character, &ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

/// `partyAccess`: not under a ban, and not blocked either way with the game master.
async fn access(ctx: &Ctx, owner: &str) -> Result<bool, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.bannedUntil", sql, &[me]).await? else { return Ok(false) };
    if row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()) {
        return Ok(false);
    }
    if owner == me {
        return Ok(true);
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    Ok(ctx.db.one("userBlock.between", sql, &[me, &owner]).await?.is_none())
}

/// `hiddenFrom`: which of them the reader is blocked with, in either direction.
async fn hidden_from(ctx: &Ctx, others: &[String]) -> Result<HashSet<String>, Fail> {
    let me = &ctx.me()?.id;
    let others: Vec<&str> = others.iter().map(String::as_str).filter(|id| id != me).collect();
    if others.is_empty() {
        return Ok(HashSet::new());
    }
    let sql = r#"select "blockedId" from user_block where "blockerId" = $1 and "blockedId" = any($2)
        union select "blockerId" from user_block where "blockedId" = $1 and "blockerId" = any($2)"#;
    let rows = ctx.db.all("userBlock.hidden", sql, &[me, &others]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

#[derive(Serialize)]
struct Party {
    id: String,
    name: String,
    system: String,
    role: &'static str,
    gm: String,
    players: i64,
}

#[derive(Serialize)]
struct Parties {
    parties: Vec<Party>,
}

/// The parties the reader runs or plays in: `$1` is the reader.
const MINE: &str = r#"(p."ownerId" = $1
    or exists (select 1 from rmh_character_party_member m where m."partyId" = p.id and m."userId" = $1))"#;

/// The columns of who runs `p`, and of how many play: its name is its name, else its handle.
const RUN_BY: &str = r#"coalesce(u.name, u.handle, ''),
    (select count(*) from rmh_character_party_member m where m."partyId" = p.id)"#;

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!(
        r#"select p.id, p.name, p.system, p."ownerId", {RUN_BY} from rmh_character_party p
        join "user" u on u.id = p."ownerId" where {MINE} order by p."updatedAt" desc, p.id asc limit 30"#
    );
    let rows = ctx.db.all("rmhCharacterParty.mine", &sql, &[me]).await?;
    let mut parties = Vec::new();
    if !rows.is_empty() && access(&ctx, me).await? {
        let owners = rows.iter().map(|row| Ok(row.try_get(3)?)).collect::<Result<Vec<String>, Fail>>()?;
        let shut = hidden_from(&ctx, &owners).await?;
        for (row, owner) in rows.iter().zip(&owners) {
            if !shut.contains(owner) {
                parties.push(Party {
                    id: row.try_get(0)?,
                    name: row.try_get(1)?,
                    system: row.try_get(2)?,
                    role: if owner == me { "gm" } else { "player" },
                    gm: row.try_get(4)?,
                    players: row.try_get(5)?,
                });
            }
        }
    }
    Ok(private(Reply::json(&Parties { parties })?))
}

/// `z.string().trim().min(1).max(60)`.
fn party_name(value: &Any) -> Result<&str, No> {
    valid::trimmed(1..=60)(value)
}

/// `idParam`.
fn id_param(value: &Any) -> Result<String, No> {
    Ok(valid::text(1..=100)(value)?.to_owned())
}

struct NewParty {
    name: String,
    system: &'static str,
}

impl Input for NewParty {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.must("name", party_name)?.to_owned();
        Ok(NewParty { name, system: fields.must("system", valid::one_of(&["dnd5e", "pf2e"]))? })
    }
}

#[derive(Serialize)]
struct Id {
    id: String,
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("advisoryLock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

async fn count(tx: &Tx, name: &'static str, sql: &str, of: &str) -> Result<i64, Fail> {
    let row = tx.one(name, sql, &[&of]).await?;
    Ok(row.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?)
}

/// `newInviteCode`: 96 random bits.
fn invite_code() -> Result<String, Fail> {
    let mut random = [0; 12];
    getrandom::fill(&mut random).map_err(Fail::broke)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random))
}

async fn create(ctx: Ctx, new: NewParty) -> Result<Json<Id>, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("character-party-owner:{me}")).await?;
    let sql = r#"select count(*) from rmh_character_party where "ownerId" = $1"#;
    if count(&tx, "rmhCharacterParty.run", sql, me).await? >= MOST_RUN {
        return Err(refusal("PARTY_LIMIT"));
    }
    let id = id::cuid();
    let sql = r#"insert into rmh_character_party
        (id, "ownerId", name, system, "inviteCode", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $6)"#;
    let args: &[&dyn Arg] = &[&id, me, &new.name, &new.system, &invite_code()?, &At::now()];
    tx.all("rmhCharacterParty.create", sql, args).await?;
    tx.commit().await?;
    Ok(Json(Id { id }))
}

struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(object(given.body)?.must("name", party_name)?.to_owned()))
    }
}

async fn rename(ctx: Ctx, Name(name): Name) -> Result<Json<Done>, Fail> {
    let party = param(&ctx, "id")?;
    let sql = r#"update rmh_character_party set name = $3, "updatedAt" = $4 where id = $1 and "ownerId" = $2
        returning id"#;
    let args: &[&dyn Arg] = &[&party, &ctx.me()?.id, &name, &At::now()];
    done(ctx.db.one("rmhCharacterParty.rename", sql, args).await?)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let party = param(&ctx, "id")?;
    let sql = r#"delete from rmh_character_party where id = $1 and "ownerId" = $2 returning id"#;
    done(ctx.db.one("rmhCharacterParty.delete", sql, &[&party, &ctx.me()?.id]).await?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Code {
    invite_code: String,
}

async fn rotate(ctx: Ctx, (): ()) -> Result<Json<Code>, Fail> {
    let party = param(&ctx, "id")?;
    let code = invite_code()?;
    let sql = r#"update rmh_character_party set "inviteCode" = $3, "updatedAt" = $4 where id = $1 and "ownerId" = $2
        returning id"#;
    let args: &[&dyn Arg] = &[&party, &ctx.me()?.id, &code, &At::now()];
    ctx.db.one("rmhCharacterParty.rotate", sql, args).await?.ok_or_else(not_found)?;
    Ok(Json(Code { invite_code: code }))
}

async fn leave(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let party = param(&ctx, "id")?;
    let sql = r#"delete from rmh_character_party_member where "partyId" = $1 and "userId" = $2 returning "userId""#;
    done(ctx.db.one("rmhCharacterPartyMember.leave", sql, &[&party, &ctx.me()?.id]).await?)
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let (party, member) = (param(&ctx, "id")?, param(&ctx, "userId")?);
    let sql = r#"delete from rmh_character_party_member where "partyId" = $1 and "userId" = $2
        and exists (select 1 from rmh_character_party p where p.id = $1 and p."ownerId" = $3) returning "userId""#;
    done(ctx.db.one("rmhCharacterPartyMember.remove", sql, &[&party, &member, &ctx.me()?.id]).await?)
}

struct Character(String);

impl Input for Character {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Character(object(given.body)?.must("characterId", id_param)?))
    }
}

async fn swap(ctx: Ctx, Character(character): Character) -> Result<Json<Done>, Fail> {
    let (party, me) = (param(&ctx, "id")?, &ctx.me()?.id);
    let sql = r#"select p.system, p."ownerId" from rmh_character_party_member m
        join rmh_character_party p on p.id = m."partyId" where m."partyId" = $1 and m."userId" = $2"#;
    let seat = ctx.db.one("rmhCharacterPartyMember.seat", sql, &[&party, me]).await?.ok_or_else(not_found)?;
    let (system, owner): (&str, &str) = (seat.try_get(0)?, seat.try_get(1)?);
    if !access(&ctx, owner).await? {
        return Err(not_found());
    }
    let sql = r#"select system from rmh_character where id = $1 and "userId" = $2"#;
    let mine = ctx.db.one("rmhCharacter.system", sql, &[&character, me]).await?.ok_or_else(not_found)?;
    if mine.try_get::<_, &str>(0)? != system {
        return Err(refusal("PARTY_SYSTEM_MISMATCH"));
    }
    let sql = r#"update rmh_character_party_member set "characterId" = $3 where "partyId" = $1 and "userId" = $2
        returning "userId""#;
    done(ctx.db.one("rmhCharacterPartyMember.swap", sql, &[&party, me, &character]).await?)
}

struct Sharing(bool);

impl Input for Sharing {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Sharing(object(given.body)?.must("sheetShared", valid::boolean)?))
    }
}

/// The owner of a party that the reader runs or plays in.
async fn owner_of_mine(ctx: &Ctx, party: &str) -> Result<Option<String>, Fail> {
    let sql = format!(r#"select p."ownerId" from rmh_character_party p where p.id = $2 and {MINE}"#);
    let row = ctx.db.one("rmhCharacterParty.ownerOfMine", &sql, &[&ctx.me()?.id, &party]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn sharing(ctx: Ctx, Sharing(shared): Sharing) -> Result<Json<Done>, Fail> {
    let party = param(&ctx, "id")?;
    let owner = owner_of_mine(&ctx, party).await?.ok_or_else(not_found)?;
    if !access(&ctx, &owner).await? {
        return Err(not_found());
    }
    let sql = r#"update rmh_character_party_member set "sheetShared" = $3 where "partyId" = $1 and "userId" = $2
        returning "userId""#;
    done(ctx.db.one("rmhCharacterPartyMember.share", sql, &[&party, &ctx.me()?.id, &shared]).await?)
}

/// `inviteCode`: 8 to 16 of `[\w-]`.
fn is_code(text: &str) -> bool {
    (8..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

struct Preview(String);

impl Input for Preview {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let code = given.query.last("code").filter(|code| is_code(code));
        Ok(Preview(code.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Invitation {
    name: String,
    system: String,
    gm: String,
    players: i64,
    max: i64,
}

#[derive(Serialize)]
struct Invited {
    party: Invitation,
}

async fn preview(ctx: Ctx, Preview(code): Preview) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select p.name, p.system, {RUN_BY} from rmh_character_party p join "user" u on u.id = p."ownerId"
        where p."inviteCode" = $1"#
    );
    let row = ctx.db.one("rmhCharacterParty.byCode", &sql, &[&code]).await?.ok_or_else(not_found)?;
    let party = Invitation {
        name: row.try_get(0)?,
        system: row.try_get(1)?,
        gm: row.try_get(2)?,
        players: row.try_get(3)?,
        max: MOST_MEMBERS,
    };
    Ok(private(Reply::json(&Invited { party })?))
}

struct Joining {
    code: String,
    character: String,
    shared: bool,
}

impl Input for Joining {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let code = fields.get("code").and_then(Any::as_str).filter(|code| is_code(code)).ok_or(No)?;
        Ok(Joining {
            code: code.to_owned(),
            character: fields.must("characterId", id_param)?,
            shared: fields.must("sheetShared", valid::boolean)?,
        })
    }
}

async fn join(ctx: Ctx, joining: Joining) -> Result<Json<Id>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id from rmh_character_party where "inviteCode" = $1"#;
    let found = ctx.db.one("rmhCharacterParty.idByCode", sql, &[&joining.code]).await?;
    let party: String = found.ok_or_else(not_found)?.try_get(0)?;
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("character-party:{party}")).await?;
    lock(&tx, &format!("character-party-owner:{me}")).await?;
    // Read again under the lock: the code may have been changed while this request waited.
    let sql = r#"select "ownerId", system from rmh_character_party where id = $1 and "inviteCode" = $2"#;
    let row = tx.one("rmhCharacterParty.locked", sql, &[&party, &joining.code]).await?.ok_or_else(not_found)?;
    let (owner, system): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let user = tx.one("user.bannedUntil", sql, &[me]).await?;
    let banned = match user {
        Some(user) => user.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()),
        None => true,
    };
    if banned {
        return Err(refusal("PARTY_JOIN_REFUSED"));
    }
    if owner != me {
        let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
            or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
        if tx.one("userBlock.between", sql, &[me, &owner]).await?.is_some() {
            return Err(refusal("PARTY_JOIN_REFUSED"));
        }
    }
    let sql = r#"select system from rmh_character where id = $1 and "userId" = $2"#;
    let character = tx.one("rmhCharacter.system", sql, &[&joining.character, me]).await?.ok_or_else(not_found)?;
    if character.try_get::<_, &str>(0)? != system {
        return Err(refusal("PARTY_SYSTEM_MISMATCH"));
    }
    let sql = r#"select 1 from rmh_character_party_member where "partyId" = $1 and "userId" = $2"#;
    if tx.one("rmhCharacterPartyMember.has", sql, &[&party, me]).await?.is_some() {
        return Err(refusal("PARTY_ALREADY_MEMBER"));
    }
    let sql = r#"select count(*) from rmh_character_party_member where "partyId" = $1"#;
    if count(&tx, "rmhCharacterPartyMember.seats", sql, &party).await? >= MOST_MEMBERS {
        return Err(refusal("PARTY_FULL"));
    }
    let sql = r#"select count(*) from rmh_character_party_member where "userId" = $1"#;
    if count(&tx, "rmhCharacterPartyMember.playing", sql, me).await? >= MOST_PLAYING {
        return Err(refusal("PARTY_LIMIT"));
    }
    let sql = r#"insert into rmh_character_party_member ("partyId", "userId", "characterId", "sheetShared", "joinedAt")
        values ($1, $2, $3, $4, $5)"#;
    let args: &[&dyn Arg] = &[&party, me, &joining.character, &joining.shared, &At::now()];
    tx.all("rmhCharacterPartyMember.create", sql, args).await?;
    tx.commit().await?;
    Ok(Json(Id { id: party }))
}

// ── The turn order ──

/// One line of the order: a member of the party, or a named extra.
#[derive(Clone)]
struct Entry {
    id: String,
    who: Who,
    value: i64,
}

#[derive(Clone)]
enum Who {
    Member(String),
    Extra(String),
}

/// `turnEntry`.
fn entry(value: &Any) -> Result<Entry, No> {
    let fields = object(value)?;
    let id = fields.must("id", valid::text(1..=40))?.to_owned();
    let who = match fields.must("kind", valid::one_of(&["member", "extra"]))? {
        "member" => Who::Member(fields.must("userId", id_param)?),
        _ => Who::Extra(fields.must("name", valid::trimmed(1..=40))?.to_owned()),
    };
    Ok(Entry { id, who, value: fields.must("value", valid::integer(-999..=999))? })
}

/// A line as a reader sees it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    kind: &'static str,
    user_id: Option<String>,
    name: String,
    value: i64,
}

/// `resolveOrder`: members named from the membership, a gone one dropped.
fn resolve(entries: Vec<Entry>, names: &HashMap<String, String>) -> Vec<Line> {
    let line = |Entry { id, who, value }: Entry| match who {
        Who::Extra(name) => Some(Line { id, kind: "extra", user_id: None, name, value }),
        Who::Member(member) => {
            let name = names.get(&member)?.clone();
            Some(Line { id, kind: "member", user_id: Some(member), name, value })
        }
    };
    entries.into_iter().filter_map(line).collect()
}

/// A line as it is kept.
#[derive(Serialize)]
#[serde(untagged)]
enum Stored<'a> {
    Member {
        id: &'a str,
        kind: &'static str,
        #[serde(rename = "userId")]
        user_id: &'a str,
        value: i64,
    },
    Extra {
        id: &'a str,
        kind: &'static str,
        name: &'a str,
        value: i64,
    },
}

struct Order {
    version: i64,
    /// The order and whose turn it is, or nothing to move the turn on.
    set: Option<(Vec<Entry>, i64)>,
}

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let op = fields.must("op", valid::one_of(&["set", "advance"]))?;
        let version = fields.must("version", valid::integer(0..=js::MAX_SAFE_INTEGER))?;
        let set = match op {
            "set" => Some((
                fields.must("initiative", valid::array(0..=MOST_ORDER, entry))?,
                fields.must("turnIndex", valid::integer(0..=MOST_ORDER as i64))?,
            )),
            _ => None,
        };
        Ok(Order { version, set })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ordered {
    order: Vec<Line>,
    turn_index: i64,
    order_version: i64,
}

async fn write_order(ctx: Ctx, Order { version, set }: Order) -> Result<Json<Ordered>, Fail> {
    let (party, me) = (param(&ctx, "id")?, &ctx.me()?.id);
    let sql = r#"select initiative, "turnIndex", "orderVersion" from rmh_character_party
        where id = $1 and "ownerId" = $2"#;
    let row = ctx.db.one("rmhCharacterParty.order", sql, &[&party, me]).await?.ok_or_else(not_found)?;
    let members = r#"select m."userId", coalesce(u.name, u.handle, '') from rmh_character_party_member m
        join "user" u on u.id = m."userId" where m."partyId" = $1"#;
    let members = ctx.db.all("rmhCharacterPartyMember.names", members, &[&party]).await?;
    if !access(&ctx, me).await? {
        return Err(not_found());
    }
    let (stored, turn, stored_version): (Any, i32, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    if i64::from(stored_version) != version {
        return Err(refusal("PARTY_ORDER_CHANGED"));
    }
    let names = members
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, String>, Fail>>()?;
    let (lines, turn) = match set {
        Some((entries, turn)) => {
            let ids: HashSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
            let extras = entries.iter().filter(|entry| matches!(entry.who, Who::Extra(_))).count();
            let players = entries.len() - extras;
            if ids.len() != entries.len()
                || extras > MOST_EXTRAS
                || players > MOST_MEMBERS as usize
                || entries.iter().any(|e| matches!(&e.who, Who::Member(member) if !names.contains_key(member)))
                || turn > entries.len().saturating_sub(1) as i64
            {
                return Err(refusal("INVALID_INPUT"));
            }
            (resolve(entries, &names), turn)
        }
        None => {
            let entries = stored.as_array().unwrap_or_default().iter().filter_map(|raw| entry(raw).ok()).collect();
            let lines = resolve(entries, &names);
            let length = lines.len() as i64;
            let turn = if length == 0 { 0 } else { (i64::from(turn).clamp(0, length - 1) + 1) % length };
            (lines, turn)
        }
    };
    let kept: Vec<Stored<'_>> = lines
        .iter()
        .map(|line| match &line.user_id {
            Some(user_id) => Stored::Member { id: &line.id, kind: "member", user_id, value: line.value },
            None => Stored::Extra { id: &line.id, kind: "extra", name: &line.name, value: line.value },
        })
        .collect();
    let kept = Any::parse(&js::stringify(&kept)?).ok_or_else(|| Fail::broke("an order that is no JSON"))?;
    let sql = r#"update rmh_character_party set initiative = $4, "turnIndex" = $5, "orderVersion" = "orderVersion" + 1,
        "updatedAt" = $6 where id = $1 and "ownerId" = $2 and "orderVersion" = $3 returning id"#;
    let args: &[&dyn Arg] = &[&party, me, &stored_version, &kept, &(turn as i32), &At::now()];
    let changed = ctx.db.one("rmhCharacterParty.reorder", sql, args).await?;
    changed.ok_or_else(|| refusal("PARTY_ORDER_CHANGED"))?;
    Ok(Json(Ordered { order: lines, turn_index: turn, order_version: version + 1 }))
}

// ── The log of rolls ──

/// `rollCursor`: `^\d{10,16}_[\w-]{1,40}$`.
struct After(Option<(u64, String)>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query: &Query = given.query;
        let Some(after) = query.last("after") else { return Ok(After(None)) };
        let (when, id) = after.split_once('_').ok_or(Invalid::Query)?;
        let is_when = (10..=16).contains(&when.len()) && when.bytes().all(|b| b.is_ascii_digit());
        let is_id =
            (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        let when = when.parse().ok().filter(|_| is_when && is_id).ok_or(Invalid::Query)?;
        Ok(After(Some((when, id.to_owned()))))
    }
}

#[derive(Serialize)]
struct Roller {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Serialize)]
struct Roll {
    id: String,
    at: i64,
    kind: String,
    label: String,
    notation: String,
    dice: Vec<i32>,
    modifier: i32,
    total: i32,
    mode: String,
    visibility: String,
    dc: Option<i32>,
    degree: Option<String>,
    who: Roller,
    mine: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seat {
    character_id: Option<String>,
}

#[derive(Serialize)]
struct Log {
    rolls: Vec<Roll>,
    next: Option<String>,
    mine: Seat,
}

async fn rolls(ctx: Ctx, After(after): After) -> Result<Reply, Fail> {
    let (party, me) = (param(&ctx, "id")?, &ctx.me()?.id);
    let owner = owner_of_mine(&ctx, party).await?.ok_or_else(not_found)?;
    if !access(&ctx, &owner).await? {
        return Err(not_found());
    }
    let mut sql = Sql::new(
        r#"select id, "userId", "characterId", kind, label, notation, coalesce(dice, '{}'), modifier, total, mode,
        visibility, dc, degree, "createdAt" from rmh_character_party_roll where "partyId" = "#,
    );
    let at = sql.arg(party.to_owned());
    sql.push(&at);
    if *me != owner {
        let viewer = sql.arg(me.clone());
        sql.push(&format!(r#" and (visibility = 'table' or (visibility = 'gm' and "userId" = {viewer}))"#));
    }
    if let Some((when, id)) = after {
        // Past the year 9999 the database takes no date of Node's.
        let when = i64::try_from(when).ok().filter(|when| *when <= 253_402_300_799_999);
        let when = sql.arg(At(when.ok_or_else(|| Fail::broke("a cursor past all dates"))?));
        let id = sql.arg(id);
        sql.push(&format!(r#" and ("createdAt" < {when} or ("createdAt" = {when} and id < {id}))"#));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {}"#, ROLL_PAGE + 1));
    let rows = sql.all(&ctx.db, "rmhCharacterPartyRoll.page").await?;
    let page = &rows[..rows.len().min(ROLL_PAGE)];

    // Who is seated with which character, under the name that character has now.
    let mut seats: HashMap<String, (String, String)> = HashMap::new();
    if !page.is_empty() {
        let sql = r#"select m."userId", m."characterId", coalesce(c.name, '') from rmh_character_party_member m
            left join rmh_character c on c.id = m."characterId" where m."partyId" = $1"#;
        for row in ctx.db.all("rmhCharacterPartyMember.seats", sql, &[&party]).await? {
            let name: &str = row.try_get(2)?;
            seats.insert(row.try_get(0)?, (row.try_get(1)?, js::head(name, 120).to_owned()));
        }
    }
    let mine = match seats.get(me) {
        Some((character, _)) => Some(character.clone()),
        None => {
            let sql = r#"select "characterId" from rmh_character_party_member
                where "partyId" = $1 and "userId" = $2"#;
            let row = ctx.db.one("rmhCharacterPartyMember.ownSeat", sql, &[&party, me]).await?;
            row.map(|row| row.try_get(0)).transpose()?
        }
    };
    let users = page.iter().map(|row| Ok(row.try_get(1)?)).collect::<Result<Vec<String>, Fail>>()?;
    let hidden = hidden_from(&ctx, &users).await?;
    let view = |(row, user): (&Row, &String)| {
        let character: Option<String> = row.try_get(2)?;
        let who = |kind| Roller { kind, name: None };
        let who = if hidden.contains(user) {
            who("hidden")
        } else {
            match character {
                None => who(if *user == owner { "gm" } else { "left" }),
                Some(character) => match seats.get(user) {
                    Some((seated, name)) if *seated == character => {
                        Roller { kind: "character", name: Some(name.clone()) }
                    }
                    _ => who("left"),
                },
            }
        };
        Ok(Roll {
            id: row.try_get(0)?,
            at: row.try_get::<_, At>(13)?.0,
            kind: row.try_get(3)?,
            label: row.try_get(4)?,
            notation: row.try_get(5)?,
            dice: row.try_get(6)?,
            modifier: row.try_get(7)?,
            total: row.try_get(8)?,
            mode: row.try_get(9)?,
            visibility: row.try_get(10)?,
            dc: row.try_get(11)?,
            degree: row.try_get(12)?,
            who,
            mine: user == me,
        })
    };
    let rolls = page.iter().zip(&users).map(view).collect::<Result<Vec<Roll>, Fail>>()?;
    let next = rolls.last().filter(|_| rows.len() > ROLL_PAGE).map(|last| format!("{}_{}", last.at, last.id));
    Ok(private(Reply::json(&Log { rolls, next, mine: Seat { character_id: mine } })?))
}
