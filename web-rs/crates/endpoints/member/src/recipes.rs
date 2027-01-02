//! A member's recipes, "when X then Y" (`lib/developer/recipes.server.ts`): made, paused and removed. Listing them
//! needs the labels and choices that only the TypeScript catalogues make, and stays Node's. Nothing is sent from here.

use http::{Method, StatusCode};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json as Value};
use crate::limit::WRITE;
use crate::reply::{Json, Reply};
use crate::valid::{boolean, integer, object, one_of, trimmed};

const MOST: i64 = 10;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/recipes", create).limit(WRITE),
        endpoint(Method::PATCH, "/api/recipes/$id", enable).limit(WRITE),
        endpoint(Method::DELETE, "/api/recipes/$id", remove).limit(WRITE),
    ]
}

struct Recipe {
    name: String,
    trigger: &'static str,
    game: Option<String>,
    item: Option<String>,
    price: Option<i64>,
    action: &'static str,
    url: Option<String>,
}

/// `DISCORD_WEBHOOK_RE`: a Discord webhook and nothing else, so the action is no general caller of addresses.
fn is_webhook(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let rest = rest.strip_prefix("canary.").or_else(|| rest.strip_prefix("ptb.")).unwrap_or(rest);
    let Some(rest) = rest.strip_prefix("discord.com").or_else(|| rest.strip_prefix("discordapp.com")) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix("/api/webhooks/") else { return false };
    let Some((number, token)) = rest.split_once('/') else { return false };
    (5..=25).contains(&number.len())
        && number.bytes().all(|b| b.is_ascii_digit())
        && (20..=120).contains(&token.len())
        && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Input for Recipe {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let owned = |name: &str, most: usize| fields.maybe(name, trimmed(1..=most)).map(|text| text.map(str::to_owned));
        let recipe = Recipe {
            name: fields.must("name", trimmed(1..=80))?.to_owned(),
            trigger: fields.must("trigger", one_of(&["new_follower", "new_pb", "price_below"]))?,
            game: owned("gameId", 64)?,
            item: owned("itemId", 64)?,
            price: fields.maybe("maxPrice", integer(1..=1_000_000_000))?,
            action: fields.must("action", one_of(&["discord_webhook", "dm_self"]))?,
            url: fields.maybe("discordUrl", trimmed(0..=300))?.map(str::to_owned),
        };
        let lacking = (recipe.trigger == "new_pb" && recipe.game.is_none())
            || (recipe.trigger == "price_below" && (recipe.item.is_none() || recipe.price.is_none()))
            || (recipe.action == "discord_webhook" && !recipe.url.as_deref().is_some_and(is_webhook));
        if lacking {
            return Err(Invalid::Body);
        }
        Ok(recipe)
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, recipe: Recipe) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if recipe.trigger == "new_pb" && !recipe.game.as_ref().is_some_and(|id| ctx.build.games.contains_key(id)) {
        return Err(Reply::error(400, "Unknown game").into());
    }
    let known = |id: &String| {
        ctx.build.shop.items.iter().any(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
    };
    if recipe.trigger == "price_below" && !recipe.item.as_ref().is_some_and(known) {
        return Err(Reply::error(400, "Unknown item").into());
    }
    let count = r#"select count(*) from dev_recipe where "userId" = $1"#;
    let held: i64 = match ctx.db.one("devRecipe.count", count, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if held >= MOST {
        return Err(Reply::error(400, "You can have at most 10 recipes.").into());
    }
    let trigger = match recipe.trigger {
        "new_pb" => vec![("gameId".to_owned(), Value::String(recipe.game.unwrap_or_default()))],
        "price_below" => vec![
            ("itemId".to_owned(), Value::String(recipe.item.unwrap_or_default())),
            ("maxPrice".to_owned(), Value::Number(recipe.price.unwrap_or_default() as f64)),
        ],
        _ => Vec::new(),
    };
    let action = match recipe.action {
        "discord_webhook" => vec![("url".to_owned(), Value::String(recipe.url.unwrap_or_default()))],
        _ => Vec::new(),
    };
    let id = id::cuid();
    let sql = r#"insert into dev_recipe (id, "userId", name, trigger, "triggerConfig", action, "actionConfig")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] =
        [&id, me, &recipe.name, &recipe.trigger, &Value::Object(trigger), &recipe.action, &Value::Object(action)];
    ctx.db.all("devRecipe.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

struct Enabled(bool);

impl Input for Enabled {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Enabled(object(given.body)?.must("enabled", boolean)?))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done(rows: Vec<tokio_postgres::Row>) -> Result<Json<Done>, Fail> {
    if rows.is_empty() { Err(Reply::error(404, "Not found").into()) } else { Ok(Json(Done { ok: true })) }
}

async fn enable(ctx: Ctx, Enabled(enabled): Enabled) -> Result<Json<Done>, Fail> {
    let (id, me) = (ctx.param("id").to_owned(), ctx.me()?.id.clone());
    // Switched on again it starts from now, so a paused recipe does not replay what happened meanwhile.
    let rows = if enabled {
        let sql = r#"update dev_recipe set enabled = true, "lastCheckedAt" = $1, "lastError" = null
            where id = $2 and "userId" = $3 returning id"#;
        ctx.db.all("devRecipe.enable", sql, &[&At::now(), &id, &me]).await?
    } else {
        let sql = r#"update dev_recipe set enabled = false where id = $1 and "userId" = $2 returning id"#;
        ctx.db.all("devRecipe.disable", sql, &[&id, &me]).await?
    };
    done(rows)
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from dev_recipe where id = $1 and "userId" = $2 returning id"#;
    done(ctx.db.all("devRecipe.delete", sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?)
}
