//! Paying coins to open a post or a build, or to own a theme (`app/routes/api/rmharks/$id/unlock.ts`,
//! `app/routes/api/user-builds/$id/unlock.ts`, `buyTheme` of `lib/themes/themes.server.ts`). The charge and what it
//! buys are one transaction, under the ledger's key, so a press twice pays once.

use http::Method;
use serde::Serialize;

use crate::client_ip::limited;
use crate::coins::{self, Kind, Move};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, Json as Any};
use crate::limit::Limit;
use crate::notify::{self, Notice, Param, Preview, Type};
use crate::progress;
use crate::reply::{Json, Reply};
use crate::valid::{integer, object};
use crate::visible;

const POST: Limit = Limit::new("post-unlock", 20.0, 60_000);
const BUILD: Limit = Limit::new("build-unlock", 20.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/rmharks/$id/unlock", post),
        // Node's handler reads the body itself.
        endpoint(Method::POST, "/api/user-builds/$id/unlock", build).own_body(),
        endpoint(Method::POST, "/api/themes/$id/buy", theme).limit(Limit::new("theme-buy", 20.0, 60_000)),
    ]
}

fn refused(status: u16, code: &str, error: &str) -> Fail {
    Reply::code(status, code, error).into()
}

fn poor() -> Fail {
    refused(400, "COINS_NOT_ENOUGH", "Not enough coins")
}

/// The limit these two handlers keep themselves, which refuses without a header.
fn too_often(ctx: &Ctx, limit: &Limit) -> Result<(), Fail> {
    match ctx.limiter.check_here(limit, &limited(&ctx.ip())) {
        Some(_) => Err(Reply::error(429, "Too many requests").into()),
        None => Ok(()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    success: bool,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    already_unlocked: Option<bool>,
}

async fn post(ctx: Ctx, (): ()) -> Result<Json<Content>, Fail> {
    let user = ctx.me()?;
    let me = &user.id;
    too_often(&ctx, &POST)?;
    let id = ctx.param("id");
    // The text is given out below, so the reader must be allowed to see the post at all.
    let mut sql = crate::db::Sql::new(r#"select p."userId", p."unlockPrice", p.content from rmheet p where p.id = "#);
    let arg = sql.arg(id.to_owned());
    sql.push(&arg);
    visible::posts(&ctx, &mut sql, "p", Some(me), false).await?;
    let row = sql.one(&ctx.db, "rmheet.unlockable").await?;
    let row = row.ok_or_else(|| refused(404, "POST_NOT_FOUND", "Post not found"))?;
    let (author, price, content): (String, Option<i32>, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let had = Json(Content { success: true, content: content.clone(), already_unlocked: Some(true) });
    let Some(price) = price.filter(|price| *price > 0 && author != *me).map(i64::from) else { return Ok(had) };
    let sql = r#"select id from post_unlock where "userId" = $1 and "rmheetId" = $2"#;
    if ctx.db.one("postUnlock.mine", sql, &[me, &id]).await?.is_some() {
        return Ok(had);
    }

    let tx = ctx.db.begin().await?;
    let key = format!("post-unlock:{me}:{id}");
    let paying = Move::new(Kind::Purchase).note("Post unlock").about("rmhark", id).key(&key);
    match coins::transfer(&tx, me, &author, price, 0, paying).await {
        Ok(_) => {}
        Err(coins::Error::Insufficient { .. }) => return Err(poor()),
        Err(error) => return Err(error.into()),
    }
    let sql = r#"insert into post_unlock (id, "userId", "rmheetId", "pricePaid") values ($1, $2, $3, $4)"#;
    tx.all("postUnlock.create", sql, &[&cuid(), me, &id, &(price as i32)]).await?;
    tx.commit().await?;

    let name = user.name.clone().unwrap_or_else(|| "Someone".to_owned());
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(me),
            entity: Some(("rmhark", id)),
            preview: Preview::key("post-unlocked", vec![("name", Param::from(name)), ("price", Param::from(price))]),
            ..Notice::new(&author, Type::System)
        },
    )
    .await;
    Ok(Json(Content { success: true, content, already_unlocked: None }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reveal {
    success: bool,
    readme: Option<String>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    already_unlocked: Option<bool>,
}

#[derive(Serialize)]
struct Changed {
    error: &'static str,
    code: &'static str,
    price: i32,
}

fn price_changed(code: &'static str, error: &'static str, price: i32) -> Fail {
    match Reply::json(&Changed { error, code, price }) {
        Ok(reply) => reply.status(http::StatusCode::CONFLICT).into(),
        Err(fail) => fail,
    }
}

async fn build(ctx: Ctx, body: Any) -> Result<Json<Reveal>, Fail> {
    let user = ctx.me()?;
    let me = &user.id;
    too_often(&ctx, &BUILD)?;
    let expected = object(&body).and_then(|body| body.must("expectedPrice", integer(0..=1_000_000)));
    let expected = expected.map_err(|_| refused(400, "INVALID_INPUT", "Check the form and try again"))?;

    const BY_ID: &str = r#"select id, "userId", price, visibility::text, readme, "repoUrl", "demoUrl"
        from user_build where id = $1"#;
    const BY_SLUG: &str = r#"select id, "userId", price, visibility::text, readme, "repoUrl", "demoUrl"
        from user_build where slug = $1"#;
    let asked = ctx.param("id");
    let row = match ctx.db.one("userBuild.unlockable", BY_ID, &[&asked]).await? {
        Some(row) => Some(row),
        None => ctx.db.one("userBuild.unlockableBySlug", BY_SLUG, &[&asked]).await?,
    };
    let missing = || refused(404, "BUILD_NOT_FOUND", "Build not found");
    let row = row.ok_or_else(missing)?;
    let (id, seller, price): (String, String, Option<i32>) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    // A private build looks like a missing one to all but its owner and an admin.
    if row.try_get::<_, String>(3)? == "PRIVATE" && seller != *me && !user.is_admin {
        return Err(missing());
    }
    let mut reveal = Reveal {
        success: true,
        readme: row.try_get(4)?,
        repo_url: row.try_get(5)?,
        demo_url: row.try_get(6)?,
        already_unlocked: Some(true),
    };
    if seller == *me || price.unwrap_or(0) <= 0 {
        return Ok(Json(reveal));
    }
    let sql = r#"select id from build_unlock where "userId" = $1 and "buildId" = $2"#;
    if ctx.db.one("buildUnlock.mine", sql, &[me, &id]).await?.is_some() {
        return Ok(Json(reveal));
    }

    let tx = ctx.db.begin().await?;
    // Read again under the row's lock: the charge is the price the buyer was shown, or nothing.
    let sql = r#"select price, "userId" from user_build where id = $1 for update"#;
    let locked = tx.one("userBuild.lock", sql, &[&id]).await?;
    let current: i32 = match &locked {
        Some(row) => row.try_get::<_, Option<i32>>(0)?.unwrap_or(0),
        None => 0,
    };
    let Some(row) = locked.filter(|_| i64::from(current) == expected) else {
        return Err(price_changed(
            "BUILD_PRICE_CHANGED",
            "The price of this build changed. Check the new price and try again",
            current,
        ));
    };
    let seller: String = row.try_get(1)?;
    if current <= 0 || seller == *me {
        tx.commit().await?;
        return Ok(Json(reveal));
    }
    let amount = i64::from(current);
    let fee = (f64::from(current) * 0.1).floor() as i64;
    let key = format!("build-unlock:{me}:{id}");
    let paying = Move::new(Kind::Purchase).note("Build unlock").about("build", &id).key(&key);
    match coins::transfer(&tx, me, &seller, amount, fee, paying).await {
        Ok(_) => {}
        Err(coins::Error::Insufficient { .. }) => return Err(poor()),
        Err(error) => return Err(error.into()),
    }
    let sql = r#"insert into build_unlock (id, "userId", "buildId", "pricePaid") values ($1, $2, $3, $4)"#;
    tx.all("buildUnlock.create", sql, &[&cuid(), me, &id, &current]).await?;
    tx.commit().await?;

    let name = user.name.clone().unwrap_or_else(|| "Someone".to_owned());
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(me),
            entity: Some(("build", &id)),
            preview: Preview::key("build-unlocked", vec![("name", Param::from(name)), ("price", Param::from(amount))]),
            ..Notice::new(&seller, Type::System)
        },
    )
    .await;
    progress::grant_achievement(&ctx.app, &seller, "creator.first_sale").await;
    reveal.already_unlocked = None;
    Ok(Json(reveal))
}

/// The price the buyer was shown.
struct Expected(i64);

impl Input for Expected {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Expected(object(given.body)?.must("expectedPrice", integer(1..=1_000_000))?))
    }
}

#[derive(Serialize)]
struct Bought {
    ok: bool,
    balance: i64,
}

fn not_bought(status: u16, why: &str) -> Fail {
    Reply::error(status, why).into()
}

/// Whether the theme is on sale at `expected`, or why it is not to be had.
fn on_sale(row: Option<&tokio_postgres::Row>, expected: i64) -> Result<(), Fail> {
    let not_for_sale = || not_bought(404, "NOT_FOR_SALE");
    let row = row.ok_or_else(not_for_sale)?;
    let price: Option<i32> = row.try_get(0)?;
    let price = price.filter(|_| row.try_get::<_, &str>(1).is_ok_and(|status| status == "PUBLISHED"));
    let price = price.ok_or_else(not_for_sale)?;
    if i64::from(price) != expected {
        return Err(price_changed("PRICE_CHANGED", "The price changed. Check the new price and try again", price));
    }
    Ok(())
}

async fn theme(ctx: Ctx, Expected(expected): Expected) -> Result<Json<Bought>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"select "priceCoins", status::text, "authorId", name from user_theme where id = $1"#;
    let row = ctx.db.one("userTheme.forSale", sql, &[&id]).await?;
    // Node asks for what is not for sale before whose it is, and whose before the price.
    let Some(row) = row else { return Err(not_bought(404, "NOT_FOR_SALE")) };
    let (price, status): (Option<i32>, &str) = (row.try_get(0)?, row.try_get(1)?);
    if status != "PUBLISHED" || price.is_none() {
        return Err(not_bought(404, "NOT_FOR_SALE"));
    }
    let author: String = row.try_get(2)?;
    if author == *me {
        return Err(not_bought(400, "OWN_THEME"));
    }
    on_sale(Some(&row), expected)?;
    let item = format!("user:{id}");
    let sql = r#"select 1 from user_inventory where "userId" = $1 and "itemId" = $2 limit 1"#;
    if !ctx.db.all("userInventory.owns", sql, &[me, &item]).await?.is_empty() {
        return Err(not_bought(400, "ALREADY_OWNED"));
    }

    let bought = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"select "priceCoins", status::text from user_theme where id = $1 for update"#;
        on_sale(tx.one("userTheme.lock", sql, &[&id]).await?.as_ref(), expected)?;
        let fee = (expected as f64 * 0.1).floor() as i64;
        let key = format!("theme-buy:{me}:{id}");
        let note = format!("Theme: {}", row.try_get::<_, &str>(3)?);
        let paying = Move::new(Kind::Purchase).note(&note).about("user_theme", id).key(&key);
        let paid = match coins::transfer(&tx, me, &author, expected, fee, paying).await {
            Ok(paid) => paid,
            Err(coins::Error::Insufficient { .. }) => return Err(not_bought(400, "INSUFFICIENT_COINS")),
            Err(error) => return Err(error.into()),
        };
        let sql = r#"insert into user_inventory (id, "userId", "itemId", kind)
            values ($1, $2, $3, 'THEME') on conflict ("userId", "itemId") do nothing"#;
        tx.all("userInventory.grant", sql, &[&cuid(), me, &item]).await?;
        if paid.applied {
            let sql = r#"update user_theme set sales = sales + 1, "updatedAt" = $2 where id = $1 returning 1"#;
            tx.must("userTheme.sold", sql, &[&id, &At::now()]).await?;
        }
        let sql = r#"select coins from user_profile where "userId" = $1"#;
        let balance = match tx.one("userProfile.coins", sql, &[me]).await? {
            Some(row) => row.try_get::<_, i64>(0)?,
            None => 0,
        };
        tx.commit().await?;
        Ok::<i64, Fail>(balance)
    };
    match bought.await {
        Ok(balance) => Ok(Json(Bought { ok: true, balance })),
        // The loser of two presses at once.
        Err(fail) if fail.is_unique_violation() => Err(not_bought(400, "ALREADY_OWNED")),
        Err(fail) => Err(fail),
    }
}
