//! A member's saved school lists (`features/medschools/api/lists.server.ts`). Every statement reaches a list only
//! through a row that carries the member's id, so another's list is answered like a missing one. The caps are counted
//! under the member's lock, in the same transaction as the write. Copying a list into the tracker stays Node's: the
//! tracker has one writer.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::med::{self, ITEMS_PER_LIST, LIST_NAME, LISTS, NOTE};
use crate::db::{Args, Db, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, object, one_of, text};

const READS: Limit = Limit::new("medschools-me-read", READ.most, 60_000).by_member();
const WRITES: Limit = Limit::new("mutation:medschools/lists", WRITE.most, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/medschools/me/lists", lists).limit(READS),
        endpoint(Method::POST, "/api/medschools/me/lists", create).limit(WRITES),
        endpoint(Method::PATCH, "/api/medschools/me/lists/$id", rename).limit(WRITES),
        endpoint(Method::DELETE, "/api/medschools/me/lists/$id", remove).limit(WRITES),
        endpoint(Method::PUT, "/api/medschools/me/list-order", order_lists).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/list-items", save_item).limit(WRITES),
        endpoint(Method::PATCH, "/api/medschools/me/lists/$id/items/$itemId", patch_item).limit(WRITES),
        endpoint(Method::DELETE, "/api/medschools/me/lists/$id/items/$itemId", remove_item).limit(WRITES),
        endpoint(Method::PUT, "/api/medschools/me/lists/$id/item-order", order_items).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/lists/import/save", import_save).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/list-builder/save", save_built).limit(WRITES),
    ]
}

// What the bodies may say (`me-schemas.ts`, `import-schemas.ts`, `stats-schemas.ts`).

/// `listName`: at most 304 units, and something of at most 60 code points after cleaning.
fn list_name(value: &Json) -> Result<&str, No> {
    let name = text(0..=LIST_NAME * 4 + 64)(value)?;
    med::clean_text(name, LIST_NAME).map(|_| name).ok_or(No)
}

fn row_id(value: &Json) -> Result<String, No> {
    text(1..=100)(value).map(str::to_owned)
}

fn slug(value: &Json) -> Result<String, No> {
    value.as_str().filter(|slug| med::is_slug(slug)).map(str::to_owned).ok_or(No)
}

fn program(value: &Json) -> Result<&'static str, No> {
    one_of(&["ANY", "REG", "PHD"])(value)
}

struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(object(given.body)?.only(&["name"])?.must("name", list_name)?.to_owned()))
    }
}

struct Order(Vec<String>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.only(&["ids"])?.must("ids", array(0..=ITEMS_PER_LIST, row_id))?;
        Ok(Order(ids))
    }
}

struct SaveItem {
    school: String,
    program: Option<&'static str>,
    list: Option<String>,
    new_list: Option<String>,
}

impl Input for SaveItem {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["schoolSlug", "program", "listId", "newListName"])?;
        let item = SaveItem {
            school: fields.must("schoolSlug", slug)?,
            program: fields.maybe("program", program)?,
            list: fields.maybe("listId", row_id)?,
            new_list: fields.maybe("newListName", list_name)?.map(str::to_owned),
        };
        if item.list.is_some() && item.new_list.is_some() { Err(Invalid::Body) } else { Ok(item) }
    }
}

struct PatchItem {
    /// Not there, or what the note becomes.
    note: Option<Option<String>>,
    program: Option<&'static str>,
}

fn note(value: &Json) -> Result<&str, No> {
    let note = text(0..=NOTE * 4 + 64)(value)?;
    let fits = med::clean_text(note, NOTE).is_some() || med::clean_text(note, usize::MAX).is_none();
    if fits { Ok(note) } else { Err(No) }
}

impl Input for PatchItem {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["note", "program"])?;
        let patch = PatchItem {
            note: fields.nullable("note", note)?.map(|note| note.and_then(|note| med::clean_text(note, NOTE))),
            program: fields.maybe("program", program)?,
        };
        if patch.note.is_none() && patch.program.is_none() { Err(Invalid::Body) } else { Ok(patch) }
    }
}

#[derive(Clone)]
struct Wanted {
    slug: String,
    program: Option<&'static str>,
}

fn wanted(value: &Json) -> Result<Wanted, No> {
    let fields = object(value)?.only(&["slug", "program"])?;
    Ok(Wanted { slug: fields.must("slug", slug)?, program: fields.maybe("program", program)? })
}

enum Target {
    List(String),
    New(String),
}

fn target(value: &Json) -> Result<Target, No> {
    let by_id = || object(value)?.only(&["listId"])?.must("listId", row_id).map(Target::List);
    let new = || {
        let name = object(value)?.only(&["newList"])?.must("newList", list_name)?;
        Ok(Target::New(name.to_owned()))
    };
    by_id().or_else(|_: No| new())
}

struct Import {
    target: Target,
    items: Vec<Wanted>,
}

impl Input for Import {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["target", "items"])?;
        let item = |value: &Json| {
            let item = wanted(value)?;
            if item.program.is_none() { Err(No) } else { Ok(item) }
        };
        Ok(Import { target: fields.must("target", target)?, items: fields.must("items", array(1..=200, item))? })
    }
}

struct Built {
    name: String,
    items: Vec<Wanted>,
}

/// `z.string().trim().min(1).max(60)` with no control character but the newline, the return and the tab.
fn built_name(value: &Json) -> Result<&str, No> {
    let name = value.as_str().map(js::trim).filter(|name| (1..=60).contains(&js::points(name))).ok_or(No)?;
    if name.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) { Err(No) } else { Ok(name) }
}

impl Input for Built {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["name", "items"])?;
        Ok(Built {
            name: fields.must("name", built_name)?.to_owned(),
            items: fields.must("items", array(1..=60, wanted))?,
        })
    }
}

// What is answered.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct School {
    slug: String,
    name: String,
    short_name: String,
    degree: String,
    state: String,
    active: bool,
}

#[derive(Serialize)]
struct Item {
    id: String,
    school: School,
    program: String,
    note: Option<String>,
    position: i32,
}

#[derive(Serialize)]
struct List {
    id: String,
    name: String,
    position: i32,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Serialize)]
struct Capped {
    error: String,
    code: &'static str,
    max: usize,
}

fn capped(code: &'static str, error: String, max: usize) -> Result<Reply, Fail> {
    Ok(Reply::json(&Capped { error, code, max })?.status(StatusCode::CONFLICT))
}

fn list_cap() -> Result<Reply, Fail> {
    capped("MEDSCHOOLS_LIST_CAP", format!("You can keep up to {LISTS} lists"), LISTS)
}

fn item_cap() -> Result<Reply, Fail> {
    capped("MEDSCHOOLS_ITEM_CAP", format!("A list holds up to {ITEMS_PER_LIST} schools"), ITEMS_PER_LIST)
}

fn stale() -> Result<Reply, Fail> {
    let text = "Your lists changed in another tab. Reload to see them";
    Ok(Reply::code(409, "MEDSCHOOLS_STALE_ORDER", text))
}

fn not_found() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Not found"))
}

fn bad_input() -> Result<Reply, Fail> {
    Ok(Reply::error(400, "Invalid input"))
}

// Reads.

/// The database, or a transaction on it.
#[derive(Clone, Copy)]
enum On<'a> {
    Db(&'a Db),
    Tx(&'a Tx),
}

impl On<'_> {
    async fn all(self, name: &'static str, sql: &str, args: Args<'_>) -> Result<Vec<Row>, Fail> {
        match self {
            On::Db(db) => db.all(name, sql, args).await,
            On::Tx(tx) => tx.all(name, sql, args).await,
        }
    }
}

/// A list's row without its items, in the order they are shown.
async fn list_rows(on: On<'_>, member: &str) -> Result<Vec<List>, Fail> {
    let sql = r#"select id, name, position from med_school_list where "userId" = $1
        order by position, id collate "C""#;
    let rows = on.all("medSchoolList.ofMember", sql, &[&member]).await?;
    rows.iter()
        .map(|row| {
            Ok(List { id: row.try_get(0)?, name: row.try_get(1)?, position: row.try_get(2)?, items: Vec::new() })
        })
        .collect()
}

async fn with_items(on: On<'_>, mut lists: Vec<List>) -> Result<Vec<List>, Fail> {
    if lists.is_empty() {
        return Ok(lists);
    }
    let ids: Vec<String> = lists.iter().map(|list| list.id.clone()).collect();
    let sql = r#"select i."listId", i.id, i.program::text, i.note, i.position,
            s.slug, s.name, s."shortName", s.degree::text, s.state, s.active
        from med_school_list_item i join med_school s on s.id = i."schoolId"
        where i."listId" = any($1) order by i.position, i.id collate "C""#;
    for row in on.all("medSchoolListItem.ofLists", sql, &[&ids]).await? {
        let list: String = row.try_get(0)?;
        let item = Item {
            id: row.try_get(1)?,
            program: row.try_get(2)?,
            note: row.try_get(3)?,
            position: row.try_get(4)?,
            school: School {
                slug: row.try_get(5)?,
                name: row.try_get(6)?,
                short_name: row.try_get(7)?,
                degree: row.try_get(8)?,
                state: row.try_get(9)?,
                active: row.try_get(10)?,
            },
        };
        if let Some(list) = lists.iter_mut().find(|known| known.id == list) {
            list.items.push(item);
        }
    }
    Ok(lists)
}

async fn one_list(on: On<'_>, member: &str, id: &str) -> Result<Option<List>, Fail> {
    let sql = r#"select id, name, position from med_school_list where id = $1 and "userId" = $2"#;
    let Some(row) = on.all("medSchoolList.own", sql, &[&id, &member]).await?.pop() else { return Ok(None) };
    let list = List { id: row.try_get(0)?, name: row.try_get(1)?, position: row.try_get(2)?, items: Vec::new() };
    Ok(with_items(on, vec![list]).await?.pop())
}

fn shown(list: Option<List>) -> Result<Reply, Fail> {
    match list {
        Some(list) => Reply::json(&list),
        None => not_found(),
    }
}

async fn lists(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let on = On::Db(&ctx.db);
    let lists = list_rows(on, &ctx.me()?.id).await?;
    Reply::json(&Lists { lists: with_items(on, lists).await? })
}

// Writes. Each takes the member's lock first; one that changes nothing is committed too, which gives the lock and the
// connection back.

async fn locked(ctx: &Ctx) -> Result<(Tx, String), Fail> {
    let member = ctx.me()?.id.clone();
    let tx = ctx.db.begin().await?;
    med::lock(&tx, &format!("med-lists:{member}")).await?;
    Ok((tx, member))
}

async fn done(tx: Tx, reply: Result<Reply, Fail>) -> Result<Reply, Fail> {
    tx.commit().await?;
    reply
}

async fn owns(tx: &Tx, member: &str, list: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from med_school_list where id = $1 and "userId" = $2"#;
    Ok(tx.one("medSchoolList.owned", sql, &[&list, &member]).await?.is_some())
}

/// Its id.
async fn new_list(tx: &Tx, member: &str, name: &str, position: usize, made: Option<At>) -> Result<String, Fail> {
    let id = cuid();
    let now = At::now();
    let position = position as i32;
    let sql = r#"insert into med_school_list (id, "userId", name, position, "createdAt", "updatedAt")
        values ($1, $2, $3, $4, coalesce($5, now()), $6)"#;
    tx.all("medSchoolList.create", sql, &[&id, &member, &name, &position, &made, &now]).await?;
    Ok(id)
}

async fn new_item(tx: &Tx, list: &str, school: &str, program: &str, position: usize) -> Result<(), Fail> {
    let position = position as i32;
    let sql = r#"insert into med_school_list_item (id, "listId", "schoolId", program, position)
        values ($1, $2, $3, $4::text::"MedListProgram", $5)"#;
    tx.all("medSchoolListItem.create", sql, &[&cuid(), &list, &school, &program, &position]).await?;
    Ok(())
}

/// These schools and programs in this order, the first at `first`, in one statement.
async fn new_items(tx: &Tx, list: &str, items: &[(&str, &str)], first: usize) -> Result<(), Fail> {
    if items.is_empty() {
        return Ok(());
    }
    let ids: Vec<String> = items.iter().map(|_| cuid()).collect();
    let (schools, programs): (Vec<&str>, Vec<&str>) = items.iter().copied().unzip();
    let sql = r#"insert into med_school_list_item (id, "listId", "schoolId", program, position)
        select n.id, $1, n.school, n.program::"MedListProgram", $5::int4 + n.place::int4 - 1
        from unnest($2::text[], $3::text[], $4::text[]) with ordinality as n(id, school, program, place)"#;
    tx.all("medSchoolListItem.createMany", sql, &[&list, &ids, &schools, &programs, &(first as i32)]).await?;
    Ok(())
}

/// Dense positions, 0 and up, in the order of `ids`.
async fn renumber_lists(tx: &Tx, ids: &[String]) -> Result<(), Fail> {
    let sql = r#"update med_school_list l set position = n.place - 1, "updatedAt" = $2
        from unnest($1) with ordinality as n(id, place) where l.id = n.id"#;
    tx.all("medSchoolList.renumber", sql, &[&ids, &At::now()]).await?;
    Ok(())
}

async fn renumber_items(tx: &Tx, ids: &[String]) -> Result<(), Fail> {
    let sql = r#"update med_school_list_item i set position = n.place - 1
        from unnest($1) with ordinality as n(id, place) where i.id = n.id"#;
    tx.all("medSchoolListItem.renumber", sql, &[&ids]).await?;
    Ok(())
}

async fn item_ids(tx: &Tx, list: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select id from med_school_list_item where "listId" = $1 order by position, id collate "C""#;
    let rows = tx.all("medSchoolListItem.ids", sql, &[&list]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/// `reorderIds`: `asked`, if it is `stored` in another order.
fn reordered(stored: &[String], asked: &[String]) -> bool {
    let have: HashSet<&String> = stored.iter().collect();
    let mut seen = HashSet::new();
    stored.len() == asked.len()
        && have.len() == stored.len()
        && asked.iter().all(|id| have.contains(id) && seen.insert(id))
}

async fn create(ctx: Ctx, new: Name) -> Result<Reply, Fail> {
    let Some(name) = med::clean_text(&new.0, LIST_NAME) else { return bad_input() };
    let (tx, member) = locked(&ctx).await?;
    let have = list_rows(On::Tx(&tx), &member).await?.len();
    if have >= LISTS {
        return done(tx, list_cap()).await;
    }
    let id = new_list(&tx, &member, &name, have, None).await?;
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

async fn rename(ctx: Ctx, new: Name) -> Result<Reply, Fail> {
    let Some(name) = med::clean_text(&new.0, LIST_NAME) else { return bad_input() };
    let id = ctx.param("id").to_owned();
    let (tx, member) = locked(&ctx).await?;
    if !owns(&tx, &member, &id).await? {
        return done(tx, not_found()).await;
    }
    let sql = r#"update med_school_list set name = $2, "updatedAt" = $3 where id = $1"#;
    tx.all("medSchoolList.rename", sql, &[&id, &name, &At::now()]).await?;
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

#[derive(Serialize)]
struct Gone {
    ok: bool,
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let (tx, member) = locked(&ctx).await?;
    if !owns(&tx, &member, &id).await? {
        return done(tx, not_found()).await;
    }
    let sql = r#"delete from med_school_list where id = $1 and "userId" = $2"#;
    tx.all("medSchoolList.delete", sql, &[&id, &member]).await?;
    let rest: Vec<String> = list_rows(On::Tx(&tx), &member).await?.into_iter().map(|list| list.id).collect();
    renumber_lists(&tx, &rest).await?;
    done(tx, Reply::json(&Gone { ok: true })).await
}

async fn order_lists(ctx: Ctx, order: Order) -> Result<Reply, Fail> {
    let (tx, member) = locked(&ctx).await?;
    let stored: Vec<String> = list_rows(On::Tx(&tx), &member).await?.into_iter().map(|list| list.id).collect();
    if !reordered(&stored, &order.0) {
        return done(tx, stale()).await;
    }
    renumber_lists(&tx, &order.0).await?;
    let rows = list_rows(On::Tx(&tx), &member).await?;
    let lists = with_items(On::Tx(&tx), rows).await?;
    done(tx, Reply::json(&Lists { lists })).await
}

async fn save_item(ctx: Ctx, new: SaveItem) -> Result<Reply, Fail> {
    let named = new.new_list.as_deref().map(|name| med::clean_text(name, LIST_NAME));
    if named == Some(None) {
        return bad_input();
    }
    let named = named.flatten();
    let (tx, member) = locked(&ctx).await?;
    let sql = r#"select id, active from med_school where slug = $1"#;
    let school = tx.one("medSchool.bySlug", sql, &[&new.school]).await?;
    let school: Option<(String, bool)> =
        school.map(|row| Ok::<_, Fail>((row.try_get(0)?, row.try_get(1)?))).transpose()?;
    let Some((school, true)) = school else { return done(tx, not_found()).await };
    let lists = list_rows(On::Tx(&tx), &member).await?;

    let list = if let Some(list) = &new.list {
        if !lists.iter().any(|known| known.id == *list) {
            return done(tx, not_found()).await;
        }
        list.clone()
    } else {
        let wanted = named.or_else(|| lists.is_empty().then(|| "My schools".to_owned()));
        let found = match &wanted {
            Some(wanted) => lists.iter().find(|list| list.name == *wanted),
            None => lists.first(),
        };
        match found {
            Some(list) => list.id.clone(),
            None if lists.len() >= LISTS => return done(tx, list_cap()).await,
            None => {
                let name = wanted.as_deref().unwrap_or("My schools");
                new_list(&tx, &member, name, lists.len(), None).await?
            }
        }
    };

    let program = new.program.unwrap_or("ANY");
    let sql = r#"select "schoolId", program::text from med_school_list_item where "listId" = $1"#;
    let here = tx.all("medSchoolListItem.schools", sql, &[&list]).await?;
    let mut already = false;
    for row in &here {
        already |= row.try_get::<_, String>(0)? == school && row.try_get::<_, String>(1)? == program;
    }
    if !already {
        if here.len() >= ITEMS_PER_LIST {
            // Node's transaction answers rather than throws, so a list made for this very save stays.
            return done(tx, item_cap()).await;
        }
        new_item(&tx, &list, &school, program, here.len()).await?;
    }
    let list = one_list(On::Tx(&tx), &member, &list).await?;
    done(tx, shown(list)).await
}

async fn patch_item(ctx: Ctx, patch: PatchItem) -> Result<Reply, Fail> {
    let (id, item) = (ctx.param("id").to_owned(), ctx.param("itemId").to_owned());
    let (tx, member) = locked(&ctx).await?;
    if !owns(&tx, &member, &id).await? {
        return done(tx, not_found()).await;
    }
    let sql = r#"select "schoolId", program::text from med_school_list_item where id = $1 and "listId" = $2"#;
    let Some(row) = tx.one("medSchoolListItem.own", sql, &[&item, &id]).await? else {
        return done(tx, not_found()).await;
    };
    let (school, program): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let change = patch.program.filter(|new| *new != program);
    if let Some(new) = change {
        let sql = r#"select 1 from med_school_list_item
            where "listId" = $1 and "schoolId" = $2 and program::text = $3 limit 1"#;
        if tx.one("medSchoolListItem.clash", sql, &[&id, &school, &new]).await?.is_some() {
            let text = "That school is already on this list";
            return done(tx, Ok(Reply::code(409, "MEDSCHOOLS_LIST_DUPLICATE", text))).await;
        }
    }
    if let Some(note) = &patch.note {
        let sql = "update med_school_list_item set note = $2 where id = $1";
        tx.all("medSchoolListItem.note", sql, &[&item, note]).await?;
    }
    if let Some(new) = change {
        let sql = r#"update med_school_list_item set program = $2::text::"MedListProgram" where id = $1"#;
        tx.all("medSchoolListItem.program", sql, &[&item, &new]).await?;
    }
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

async fn remove_item(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (id, item) = (ctx.param("id").to_owned(), ctx.param("itemId").to_owned());
    let (tx, member) = locked(&ctx).await?;
    if !owns(&tx, &member, &id).await? {
        return done(tx, not_found()).await;
    }
    let sql = r#"delete from med_school_list_item where id = $1 and "listId" = $2 returning id"#;
    if tx.all("medSchoolListItem.delete", sql, &[&item, &id]).await?.is_empty() {
        return done(tx, not_found()).await;
    }
    let rest = item_ids(&tx, &id).await?;
    renumber_items(&tx, &rest).await?;
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

async fn order_items(ctx: Ctx, order: Order) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let (tx, member) = locked(&ctx).await?;
    if !owns(&tx, &member, &id).await? {
        return done(tx, not_found()).await;
    }
    if !reordered(&item_ids(&tx, &id).await?, &order.0) {
        return done(tx, stale()).await;
    }
    renumber_items(&tx, &order.0).await?;
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

/// The id and whether it is open, of the schools named.
async fn schools(tx: &Tx, items: &[Wanted]) -> Result<Vec<(String, String, bool)>, Fail> {
    let slugs: Vec<String> = items.iter().map(|item| item.slug.clone()).collect();
    let sql = "select id, slug, active from med_school where slug = any($1)";
    let rows = tx.all("medSchool.bySlugs", sql, &[&slugs]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?))).collect()
}

/// The id of an open school by its slug.
fn open<'a>(schools: &'a [(String, String, bool)], slug: &str) -> Option<&'a str> {
    schools.iter().find(|(_, known, active)| known == slug && *active).map(|(id, ..)| id.as_str())
}

async fn save_built(ctx: Ctx, built: Built) -> Result<Reply, Fail> {
    let Some(name) = med::clean_text(&built.name, LIST_NAME) else { return bad_input() };
    let (tx, member) = locked(&ctx).await?;
    let have = list_rows(On::Tx(&tx), &member).await?.len();
    if have >= LISTS {
        return done(tx, list_cap()).await;
    }
    let schools = schools(&tx, &built.items).await?;
    let mut rows: Vec<(&str, &str)> = Vec::new();
    for item in &built.items {
        let program = item.program.unwrap_or("ANY");
        let Some(school) = open(&schools, &item.slug) else { continue };
        if !rows.contains(&(school, program)) && rows.len() < ITEMS_PER_LIST {
            rows.push((school, program));
        }
    }
    if rows.is_empty() {
        return done(tx, bad_input()).await;
    }
    let id = new_list(&tx, &member, &name, have, None).await?;
    new_items(&tx, &id, &rows, 0).await?;
    let list = one_list(On::Tx(&tx), &member, &id).await?;
    done(tx, shown(list)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Imported {
    list: List,
    added: usize,
    already_there: usize,
    invalid: usize,
}

/// A list of this name made in the last ten seconds that holds exactly these: the same import, sent twice.
async fn recent_same(
    tx: &Tx,
    member: &str,
    name: &str,
    wanted: &[(&str, &str)],
    now: At,
) -> Result<Option<List>, Fail> {
    let sql = r#"select id from med_school_list where "userId" = $1 and name = $2 and "createdAt" >= $3"#;
    let recent = tx.all("medSchoolList.recent", sql, &[&member, &name, &now.plus(-10_000)]).await?;
    let want: HashSet<String> = wanted.iter().map(|(school, program)| format!("{school}|{program}")).collect();
    let mut want: Vec<String> = want.into_iter().collect();
    want.sort();
    let recent = recent.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let sql =
        r#"select "listId", "schoolId" || '|' || program::text from med_school_list_item where "listId" = any($1)"#;
    let mut items: HashMap<String, Vec<String>> = HashMap::new();
    for row in &tx.all("medSchoolListItem.keysOf", sql, &[&recent]).await? {
        items.entry(row.try_get(0)?).or_default().push(row.try_get(1)?);
    }
    for id in &recent {
        let mut have = items.remove(id).unwrap_or_default();
        have.sort();
        if have == want {
            return one_list(On::Tx(tx), member, id).await;
        }
    }
    Ok(None)
}

async fn import_save(ctx: Ctx, import: Import) -> Result<Reply, Fail> {
    let named = match &import.target {
        Target::New(name) => match med::clean_text(name, LIST_NAME) {
            Some(name) => Some(name),
            None => return bad_input(),
        },
        Target::List(_) => None,
    };
    let now = At::now();
    let (tx, member) = locked(&ctx).await?;
    let lists = list_rows(On::Tx(&tx), &member).await?;
    if let Target::List(id) = &import.target
        && !lists.iter().any(|list| list.id == *id)
    {
        return done(tx, not_found()).await;
    }
    let schools = schools(&tx, &import.items).await?;
    let here: Vec<String> = match &import.target {
        Target::List(id) => {
            let sql = r#"select "schoolId" || '|' || program::text from med_school_list_item where "listId" = $1"#;
            let rows = tx.all("medSchoolListItem.keys", sql, &[id]).await?;
            rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?
        }
        Target::New(_) => Vec::new(),
    };
    let mut seen: HashSet<String> = here.iter().cloned().collect();
    let (mut invalid, mut already_there) = (0, 0);
    let mut to_add: Vec<(&str, &str)> = Vec::new();
    for item in &import.items {
        let program = item.program.unwrap_or("ANY");
        match open(&schools, &item.slug) {
            None => invalid += 1,
            Some(school) if !seen.insert(format!("{school}|{program}")) => already_there += 1,
            Some(school) => to_add.push((school, program)),
        }
    }
    if let Some(name) = &named {
        if let Some(list) = recent_same(&tx, &member, name, &to_add, now).await? {
            let already_there = already_there + to_add.len();
            return done(tx, Reply::json(&Imported { list, added: 0, already_there, invalid })).await;
        }
        if lists.len() >= LISTS {
            return done(tx, list_cap()).await;
        }
    }
    if here.len() + to_add.len() > ITEMS_PER_LIST {
        return done(tx, item_cap()).await;
    }
    let id = match (&import.target, &named) {
        (Target::List(id), _) => id.clone(),
        (Target::New(_), name) => {
            new_list(&tx, &member, name.as_deref().unwrap_or_default(), lists.len(), Some(now)).await?
        }
    };
    new_items(&tx, &id, &to_add, here.len()).await?;
    match one_list(On::Tx(&tx), &member, &id).await? {
        Some(list) => {
            let added = to_add.len();
            done(tx, Reply::json(&Imported { list, added, already_there, invalid })).await
        }
        None => done(tx, not_found()).await,
    }
}
