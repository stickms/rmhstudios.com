//! The admin desk over the library of books (`lib/library`): the list, a book's facts, their order, and the appeals
//! for a higher upload quota. Removing a book and the storage check reach the file store, and stay Node's.

use http::Method;
use serde::Serialize;

use super::admin_desk_ops::audit;
use super::library::{BOOK, Book};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, boolean, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/library", list).for_whom(Who::Admin),
        endpoint(Method::PATCH, "/api/admin/library/$id", edit).for_whom(Who::Admin).empty_body(),
        endpoint(Method::POST, "/api/admin/library/reorder", reorder).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/library/quota-requests", quota_requests).for_whom(Who::Admin),
        endpoint(Method::POST, "/api/admin/library/quota-requests", decide_quota).for_whom(Who::Admin),
    ]
}

/// `LIBRARY_USER_QUOTA` (`lib/library/upload-validation.ts`).
const USER_QUOTA: i32 = 20;

#[derive(Serialize)]
struct Books {
    books: Vec<Book>,
}

/// `listAllBooksForAdmin`, hidden ones too.
async fn list(ctx: Ctx, (): ()) -> Result<Json<Books>, Fail> {
    let sql = format!(
        r#"select {BOOK}, d.toc, d.hidden from library_document d left join "user" u on u.id = d."uploadedByUserId"
            order by d.title collate "en-x-icu", d.position, d."createdAt" desc, d.id"#
    );
    let mut books = Vec::new();
    for row in &ctx.db.all("libraryDocument.admin", &sql, &[]).await? {
        let mut book = Book::read(row, row.try_get(14)?)?;
        book.hidden = row.try_get(15)?;
        books.push(book);
    }
    Ok(Json(Books { books }))
}

/// `isSafeLibraryId`.
fn safe(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `z.record(z.string(), z.unknown())`: any object, read field by field.
struct Patch(Vec<(String, Any)>);

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        match given.body {
            Any::Object(fields) => Ok(Patch(fields.clone())),
            _ => Err(Invalid::Saying(Box::new(Reply::error(400, "Nothing to update.")))),
        }
    }
}

#[derive(Serialize)]
struct Slug {
    ok: bool,
    slug: String,
}

async fn edit(ctx: Ctx, Patch(body): Patch) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let missing = || Reply::error(404, "Not found.");
    if !safe(id) {
        return Ok(missing());
    }
    let sql = "select slug from library_document where id = $1";
    let Some(row) = ctx.db.one("libraryDocument.byId", sql, &[&id]).await? else { return Ok(missing()) };
    let slug: String = row.try_get(0)?;
    let field = |name: &str| body.iter().find(|(known, _)| known == name).map(|(_, value)| value);
    let mut title = None;
    let mut description = None;
    let mut names = Vec::new();
    if let Some(wanted) = field("title").and_then(Any::as_str) {
        let wanted = js::trim(wanted);
        if wanted.is_empty() {
            return Ok(Reply::error(422, "A title is required."));
        }
        if js::len(wanted) > 200 {
            return Ok(Reply::error(422, "Title must be 200 characters or fewer."));
        }
        title = Some(wanted.to_owned());
        names.push("title");
    }
    if let Some(wanted) = field("description").and_then(Any::as_str) {
        if js::len(wanted) > 1000 {
            return Ok(Reply::error(422, "Description must be 1000 characters or fewer."));
        }
        description = Some(js::trim(wanted).to_owned());
        names.push("description");
    }
    let mut flag = |name: &'static str| {
        let value = field(name).and_then(Any::as_bool);
        if value.is_some() {
            names.push(name);
        }
        value
    };
    let (official, hidden, reported) = (flag("official"), flag("hidden"), flag("reported"));
    if names.is_empty() {
        return Ok(Reply::error(400, "Nothing to update."));
    }
    let sql = r#"update library_document set title = coalesce($2, title), description = coalesce($3, description),
        official = coalesce($4, official), hidden = coalesce($5, hidden), reported = coalesce($6, reported)
        where id = $1 returning id"#;
    let done =
        ctx.db.all("libraryDocument.update", sql, &[&id, &title, &description, &official, &hidden, &reported]).await?;
    if done.is_empty() {
        return Err(Fail::broke("the book went while it was being changed"));
    }
    let me = ctx.me()?.id.clone();
    audit(&ctx, &me, "library.edit", "LibraryDocument", Some(id), Some(&names.join(","))).await;
    Reply::json(&Slug { ok: true, slug })
}

struct Order(Vec<String>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Vec<String>, No> {
            let any = |value: &Any| value.as_str().map(str::to_owned).ok_or(No);
            object(given.body)?.must("ids", array(0..=usize::MAX, any))
        };
        read().map(Order).map_err(|No| Invalid::Saying(Box::new(Reply::error(400, "Invalid order."))))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn reorder(ctx: Ctx, Order(ids): Order) -> Result<Reply, Fail> {
    if ids.is_empty() || ids.len() > 5000 || !ids.iter().all(|id| safe(id)) {
        return Ok(Reply::error(400, "Invalid order."));
    }
    let tx = ctx.db.begin().await?;
    // One statement in place of one a book. A book named twice ends at its last place, and one that is not there
    // undoes it all, as the transaction of updates does.
    let sql = r#"with wanted as (select id, max(at) - 1 as at from unnest($1::text[]) with ordinality w(id, at) group by id),
        moved as (update library_document d set position = w.at::int from wanted w where d.id = w.id returning d.id)
        select (select count(*) from moved) = (select count(*) from wanted)"#;
    let all = tx.one("libraryDocument.reorder", sql, &[&ids]).await?;
    if !all.ok_or_else(|| Fail::broke("no count"))?.try_get::<_, bool>(0)? {
        return Err(Fail::broke("a book of the order is not there"));
    }
    tx.commit().await?;
    let me = ctx.me()?.id.clone();
    audit(&ctx, &me, "library.reorder", "LibraryDocument", None, Some(&format!("{} books", ids.len()))).await;
    Reply::json(&Done { ok: true })
}

#[derive(Serialize)]
struct Requests {
    requests: Vec<Request>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    requested_total: i32,
    reason: String,
    created_at: At,
    user: Asker,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Asker {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    used: i64,
    current_quota: i32,
}

async fn quota_requests(ctx: Ctx, (): ()) -> Result<Json<Requests>, Fail> {
    let sql = r#"select r.id, r."requestedTotal", r.reason, r."createdAt", u.id, u.handle, u.name,
        (select count(*) from library_document d where d."uploadedByUserId" = u.id), u."libraryUploadQuota"
        from library_quota_request r join "user" u on u.id = r."userId"
        where r.status = 'pending' order by r."createdAt", r.id"#;
    let mut requests = Vec::new();
    for row in &ctx.db.all("libraryQuotaRequest.pending", sql, &[]).await? {
        requests.push(Request {
            id: row.try_get(0)?,
            requested_total: row.try_get(1)?,
            reason: row.try_get(2)?,
            created_at: row.try_get(3)?,
            user: Asker {
                id: row.try_get(4)?,
                handle: row.try_get(5)?,
                name: row.try_get(6)?,
                used: row.try_get(7)?,
                current_quota: row.try_get::<_, Option<i32>>(8)?.unwrap_or(USER_QUOTA),
            },
        });
    }
    Ok(Json(Requests { requests }))
}

struct Decision {
    id: String,
    approve: bool,
    granted: Option<f64>,
}

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Decision, No> {
            let fields = object(given.body)?;
            let finite = |value: &Any| value.as_f64().filter(|n| n.is_finite()).ok_or(No);
            Ok(Decision {
                id: fields.must("id", text(0..=usize::MAX))?.to_owned(),
                approve: fields.must("approve", boolean)?,
                granted: fields.maybe("grantedTotal", finite)?,
            })
        };
        read().map_err(|No| Invalid::Saying(Box::new(Reply::error(400, "Missing request id."))))
    }
}

async fn decide_quota(ctx: Ctx, asked: Decision) -> Result<Reply, Fail> {
    let decided = || Reply::error(409, "Request was already decided.");
    let sql = r#"select "userId", "requestedTotal", status from library_quota_request where id = $1"#;
    let Some(row) = ctx.db.one("libraryQuotaRequest.byId", sql, &[&asked.id]).await? else {
        return Ok(Reply::error(404, "Request not found."));
    };
    let user: String = row.try_get(0)?;
    let requested: i32 = row.try_get(1)?;
    if row.try_get::<_, &str>(2)? != "pending" {
        return Ok(decided());
    }
    let me = ctx.me()?.id.clone();
    let status = if asked.approve { "approved" } else { "denied" };
    let now = At::now();
    // The claim on `pending` first: of two admins at once one decides, and only theirs raises the quota.
    let tx = ctx.db.begin().await?;
    let sql = r#"update library_quota_request set status = $2, "decidedByUserId" = $3, "decidedAt" = $4
        where id = $1 and status = 'pending' returning id"#;
    if tx.all("libraryQuotaRequest.claim", sql, &[&asked.id, &status, &me, &now]).await?.is_empty() {
        return Ok(decided());
    }
    let mut total = 0;
    if asked.approve {
        total = asked.granted.unwrap_or_else(|| f64::from(requested)).floor().clamp(1.0, 100_000.0) as i32;
        let sql = r#"update "user" set "libraryUploadQuota" = $2, "updatedAt" = $3 where id = $1 returning id"#;
        if tx.all("user.libraryQuota", sql, &[&user, &total, &now]).await?.is_empty() {
            return Err(Fail::broke("the member of the request is not there"));
        }
    }
    tx.commit().await?;
    if asked.approve {
        let detail = format!("→ {total}");
        audit(&ctx, &me, "library.quota.approve", "User", Some(&user), Some(&detail)).await;
    } else {
        audit(&ctx, &me, "library.quota.deny", "User", Some(&user), None).await;
    }
    Reply::json(&Done { ok: true })
}
