//! The tracker's global pages (`meta.ts`, `meta.server.ts`, `lib/steam/news*.ts`): the community API's analytics and
//! builds, and Steam's news feed, each kept under Node's key by the page's own fixed choices.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{Request, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize};

use super::assets::{assets, proxied, show};
use super::{Client, Up, finite, num, object, rows};
use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::outbound;

const HOUR: u64 = 3_600_000;
const DAY_S: i64 = 86_400;

#[derive(Serialize, Deserialize, Clone)]
pub struct Filters {
    pub rank: String,
    pub window: String,
}

fn min_badge(rank: &str) -> u32 {
    match rank {
        "emissary" => 61,
        "oracle" => 81,
        "ascendant" => 101,
        _ => 0,
    }
}

fn key(part: &str, f: &Filters) -> String {
    format!("deadlock:meta:{part}:v1:{}:{}", f.rank, f.window)
}

/// A value that is not kept when it has nothing in it.
async fn kept<T, F>(
    app: &App,
    key: &str,
    ttl_ms: u64,
    full: impl Fn(&T) -> bool,
    load: impl FnOnce() -> F,
) -> Result<Arc<T>, Fail>
where
    F: Future<Output = Result<T, Fail>>,
    T: Serialize + serde::de::DeserializeOwned + Send + Sync + 'static,
{
    let keep = Keep::ms(ttl_ms);
    app.cache.through(key, keep, |v| if full(v) { keep.ttl } else { Duration::ZERO }, load).await
}

/// Seconds of the last big patch, from the API's list of them.
async fn last_big_patch(app: &App) -> Result<f64, Fail> {
    let load = async || {
        let days = Client::from_env().get_json("/v1/patches/big-days", 15_000).await?;
        let latest = days
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|d| At::parse(d.as_str()?))
            .map(|at| at.0)
            .max()
            .unwrap_or(0);
        Ok(latest.div_euclid(1000) as f64)
    };
    Ok(*app.cache.get("deadlock:meta:big-day:v1", Keep::ms(6 * HOUR), load).await?)
}

/// Where a window starts, on the hour so repeated reads ask the upstream the same question.
async fn window_start(app: &App, f: &Filters) -> f64 {
    let hour = (At::now().0.div_euclid(HOUR as i64) * 3600) as f64;
    match f.window.as_str() {
        "week" => return hour - (7 * DAY_S) as f64,
        "month" => return hour - (30 * DAY_S) as f64,
        _ => {}
    }
    let patch = last_big_patch(app).await.unwrap_or_else(|error| {
        eprintln!("[deadlock:big-day] {error:?}");
        0.0
    });
    // A patch older than 90 days (or none known) reads as the last 90 days.
    patch.max(hour - (90 * DAY_S) as f64)
}

fn scope(f: &Filters, since: f64) -> String {
    let mut q = format!("game_mode=normal&match_mode=ranked,unranked&min_unix_timestamp={}", show(since));
    let badge = min_badge(&f.rank);
    if badge > 0 {
        q.push_str(&format!("&min_average_badge={badge}"));
    }
    q
}

fn rate(wins: f64, games: f64) -> f64 {
    if games > 0.0 { wins / games } else { 0.0 }
}

// ── Heroes ──

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HeroRow {
    pub hero_id: f64,
    pub games: f64,
    pub wins: f64,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub kda: f64,
    pub souls: f64,
    pub damage: f64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HeroBoard {
    pub filters: Filters,
    pub since: f64,
    pub matches: f64,
    pub generated_at: f64,
    pub heroes: Vec<HeroRow>,
}

fn hero_rows(raw: &Json) -> (Vec<HeroRow>, f64) {
    let list: Vec<&Json> = rows(Some(raw)).filter(|r| num(r, "hero_id") > 0.0 && num(r, "matches") > 0.0).collect();
    let hero_games: f64 = list.iter().map(|r| num(r, "matches")).sum();
    // Deadlock is 6v6.
    let matches = (hero_games / 12.0 + 0.5).floor();
    let mut heroes: Vec<HeroRow> = list
        .iter()
        .map(|r| {
            let games = num(r, "matches");
            let kills = num(r, "total_kills") / games;
            let deaths = num(r, "total_deaths") / games;
            let assists = num(r, "total_assists") / games;
            HeroRow {
                hero_id: num(r, "hero_id"),
                games,
                wins: num(r, "wins"),
                win_rate: rate(num(r, "wins"), games),
                pick_rate: if matches > 0.0 { games / matches } else { 0.0 },
                kills,
                deaths,
                assists,
                kda: (kills + assists) / deaths.max(1.0),
                souls: num(r, "total_net_worth") / games,
                damage: num(r, "total_player_damage") / games,
            }
        })
        .collect();
    heroes.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate).then(b.games.total_cmp(&a.games)));
    (heroes, matches)
}

pub async fn hero_board(app: &App, f: &Filters) -> Result<Arc<HeroBoard>, Fail> {
    let load = async || {
        let since = window_start(app, f).await;
        let path = format!("/v1/analytics/hero-stats?{}", scope(f, since));
        let (heroes, matches) = hero_rows(&Client::from_env().get_json(&path, 45_000).await?);
        Ok(HeroBoard { filters: f.clone(), since, matches, generated_at: At::now().0 as f64, heroes })
    };
    kept(app, &key("heroes", f), HOUR, |v: &HeroBoard| !v.heroes.is_empty(), load).await
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Matchup {
    pub hero_id: f64,
    pub games: f64,
    pub win_rate: f64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Matchups {
    pub good: BTreeMap<u64, Vec<Matchup>>,
    pub bad: BTreeMap<u64, Vec<Matchup>>,
    pub with: BTreeMap<u64, Vec<Matchup>>,
}

fn matchups_against(raw: &Json, hero: f64) -> Vec<Matchup> {
    rows(Some(raw))
        .filter(|r| num(r, "hero_id") == hero && num(r, "enemy_hero_id") > 0.0 && num(r, "matches_played") >= 0.0)
        .map(|r| {
            let games = num(r, "matches_played");
            Matchup { hero_id: num(r, "enemy_hero_id"), games, win_rate: rate(num(r, "wins"), games) }
        })
        .collect()
}

fn matchups_with(raw: &Json, hero: f64) -> Vec<Matchup> {
    let mut out = Vec::new();
    for r in rows(Some(raw)) {
        let (a, b) = (num(r, "hero_id1"), num(r, "hero_id2"));
        let games = num(r, "matches_played");
        if (a != hero && b != hero) || games < 0.0 || a == b {
            continue;
        }
        out.push(Matchup { hero_id: if a == hero { b } else { a }, games, win_rate: rate(num(r, "wins"), games) });
    }
    out
}

/// The pairings with a fifth of the typical pairing's games, the strongest first.
fn counted(list: Vec<Matchup>) -> Vec<Matchup> {
    let mean = list.iter().map(|m| m.games).sum::<f64>() / list.len().max(1) as f64;
    let floor = if list.is_empty() { 0.0 } else { (mean / 5.0 + 0.5).floor().max(30.0) };
    let mut out: Vec<Matchup> = list.into_iter().filter(|m| m.games >= floor).collect();
    out.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate).then(b.games.total_cmp(&a.games)));
    out
}

pub async fn matchups(app: &App, f: &Filters) -> Result<Arc<Matchups>, Fail> {
    let load = async || {
        let since = window_start(app, f).await;
        let q = scope(f, since);
        let client = Client::from_env();
        let counter = client.get_json(&format!("/v1/analytics/hero-counter-stats?{q}&min_matches=30"), 60_000).await?;
        let synergy = client.get_json(&format!("/v1/analytics/hero-synergy-stats?{q}&min_matches=30"), 60_000).await?;
        let mut table = Matchups::default();
        for r in rows(Some(&counter)) {
            let id = r.get("hero_id").and_then(Json::as_f64).unwrap_or(0.0);
            if id <= 0.0 || id.fract() != 0.0 || table.good.contains_key(&(id as u64)) {
                continue;
            }
            let vs = counted(matchups_against(&counter, id));
            table.good.insert(id as u64, vs.iter().take(5).cloned().collect());
            table.bad.insert(id as u64, vs.iter().rev().take(5).cloned().collect());
            table.with.insert(id as u64, counted(matchups_with(&synergy, id)).into_iter().take(5).collect());
        }
        Ok(table)
    };
    app.cache.get(&key("matchups", f), Keep::ms(2 * HOUR), load).await
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Ability {
    pub id: f64,
    pub name: String,
    pub image: Option<String>,
    pub slot: Option<f64>,
}

/// A hero's abilities, ultimate last.
pub async fn abilities(app: &App, hero: i64) -> Result<Arc<Vec<Ability>>, Fail> {
    let load = async || {
        let raw = Client::from_env().get_json(&format!("/v1/assets/items/by-hero-id/{hero}"), 30_000).await?;
        let is = |r: &Json, name: &str, what: &str| r.get(name).and_then(Json::as_str) == Some(what);
        let mut found: Vec<(bool, Ability)> = rows(Some(&raw))
            .filter(|r| {
                is(r, "type", "ability") && (is(r, "ability_type", "signature") || is(r, "ability_type", "ultimate"))
            })
            .map(|r| {
                let text = |name: &str| r.get(name).and_then(Json::as_str);
                let ability = Ability {
                    id: r.get("id").and_then(Json::as_f64).unwrap_or(0.0),
                    name: text("name").unwrap_or_default().to_owned(),
                    image: proxied(text("image_webp").or_else(|| text("image"))),
                    slot: None,
                };
                (is(r, "ability_type", "ultimate"), ability)
            })
            .filter(|(_, a)| a.id > 0.0)
            .collect();
        found.sort_by_key(|(ultimate, _)| *ultimate);
        let numbered = found.into_iter().zip(1..).map(|((_, a), slot)| Ability { slot: Some(f64::from(slot)), ..a });
        Ok(numbered.collect())
    };
    app.cache.get(&format!("deadlock:meta:abilities:v1:{hero}"), Keep::ms(12 * HOUR), load).await
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Path {
    order: Vec<f64>,
    games: f64,
    win_rate: f64,
}

/// The most played orders of the first twelve points.
fn paths(raw: &Json) -> Vec<Path> {
    const DEPTH: usize = 12;
    let mut merged: Vec<(Vec<f64>, f64, f64)> = Vec::new();
    for r in rows(Some(raw)) {
        let order: Vec<f64> =
            r.get("abilities").and_then(Json::as_array).unwrap_or_default().iter().filter_map(Json::as_f64).collect();
        if order.len() < DEPTH {
            continue;
        }
        let head = &order[..DEPTH];
        let at = merged.iter().position(|m| m.0 == head).unwrap_or_else(|| {
            merged.push((head.to_vec(), 0.0, 0.0));
            merged.len() - 1
        });
        merged[at].1 += num(r, "matches");
        merged[at].2 += num(r, "wins");
    }
    merged.sort_by(|a, b| b.1.total_cmp(&a.1));
    merged.into_iter().take(5).map(|(order, games, wins)| Path { order, games, win_rate: rate(wins, games) }).collect()
}

async fn ability_paths(app: &App, f: &Filters, hero: i64) -> Result<Arc<Vec<Path>>, Fail> {
    let load = async || {
        let since = window_start(app, f).await;
        let path = format!("/v1/analytics/ability-order-stats?hero_id={hero}&{}&min_matches=20", scope(f, since));
        Ok(paths(&Client::from_env().get_json(&path, 45_000).await?))
    };
    app.cache.get(&format!("{}:{hero}", key("ability-paths", f)), Keep::ms(2 * HOUR), load).await
}

// ── Items ──

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ItemRow {
    pub item_id: f64,
    pub games: f64,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub buy_minute: f64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ItemBoard {
    filters: Filters,
    since: f64,
    matches: f64,
    generated_at: f64,
    hero_id: Option<f64>,
    base_win_rate: f64,
    pub items: Vec<ItemRow>,
}

fn item_rows(raw: &Json, scope_games: f64) -> Vec<ItemRow> {
    let mut out: Vec<ItemRow> = rows(Some(raw))
        .filter(|r| num(r, "item_id") > 0.0 && num(r, "matches") > 0.0)
        .map(|r| {
            let games = num(r, "matches");
            ItemRow {
                item_id: num(r, "item_id"),
                games,
                win_rate: rate(num(r, "wins"), games),
                pick_rate: if scope_games > 0.0 { (games / scope_games).min(1.0) } else { 0.0 },
                buy_minute: num(r, "avg_buy_time_s") / 60.0,
            }
        })
        .collect();
    out.sort_by(|a, b| b.games.total_cmp(&a.games));
    out
}

pub async fn item_board(app: &App, f: &Filters, hero: Option<i64>) -> Result<Arc<ItemBoard>, Fail> {
    let load = async || {
        let board = hero_board(app, f).await?;
        let assets = assets(app).await;
        let hero_id = hero.filter(|h| *h != 0).map(|h| h as f64);
        let own = hero_id.and_then(|id| board.heroes.iter().find(|h| h.hero_id == id));
        let scoped = |base_win_rate: f64, items: Vec<ItemRow>| ItemBoard {
            filters: board.filters.clone(),
            since: board.since,
            matches: board.matches,
            generated_at: board.generated_at,
            hero_id: hero.map(|h| h as f64),
            base_win_rate,
            items,
        };
        if hero_id.is_some() && own.is_none() {
            return Ok(scoped(0.0, Vec::new()));
        }
        let scope_games = own.map_or_else(|| board.heroes.iter().map(|h| h.games).sum(), |h| h.games);
        let least = (scope_games / 2000.0 + 0.5).floor().max(20.0);
        let of_hero = hero_id.map(|h| format!("&hero_id={}", show(h))).unwrap_or_default();
        let path = format!("/v1/analytics/item-stats?{}&min_matches={}{of_hero}", scope(f, board.since), show(least));
        let raw = Client::from_env().get_json(&path, 45_000).await?;
        let items = item_rows(&raw, scope_games).into_iter().filter(|i| assets.item(i.item_id).is_some()).collect();
        Ok(scoped(own.map_or(0.5, |h| h.win_rate), items))
    };
    let of = hero.map_or_else(|| "all".to_owned(), |h| h.to_string());
    let key = format!("{}:{of}", key("items", f));
    kept(app, &key, HOUR, |v: &ItemBoard| !v.items.is_empty(), load).await
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Against {
    pub items: Vec<ItemRow>,
    pub base_win_rate: f64,
}

/// Items over the games in which any of these was on the other team.
pub async fn items_against(app: &App, f: &Filters, hero: Option<i64>, enemies: &[i64]) -> Result<Arc<Against>, Fail> {
    let mut enemies = enemies.to_vec();
    enemies.sort_unstable();
    enemies.dedup();
    enemies.truncate(5);
    let listed = enemies.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let load = async || {
        let since = window_start(app, f).await;
        let of_hero = hero.map(|h| format!("&hero_id={h}")).unwrap_or_default();
        let path =
            format!("/v1/analytics/item-stats?{}&min_matches=50&enemy_hero_ids={listed}{of_hero}", scope(f, since));
        let items = item_rows(&Client::from_env().get_json(&path, 45_000).await?, 0.0);
        let total: f64 = items.iter().map(|r| r.games).sum();
        let wins: f64 = items.iter().map(|r| r.games * r.win_rate).sum();
        Ok(Against { base_win_rate: if total > 0.0 { wins / total } else { 0.5 }, items })
    };
    let of = hero.map_or_else(|| "all".to_owned(), |h| h.to_string());
    let key = format!("{}:{of}:{listed}", key("items-vs", f));
    kept(app, &key, HOUR, |v: &Against| !v.items.is_empty(), load).await
}

// ── One hero ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnHero {
    account_id: i64,
    name: String,
    games: i64,
    wins: i64,
}

/// Stack members' names as the stack page shows them.
async fn stack_names(app: &App) -> Result<Vec<(i64, String)>, Fail> {
    let sql = r#"select m."accountId"::int8, m."displayName", p."personaName"
        from deadlock_stack_member m join deadlock_player p on p."accountId" = m."accountId""#;
    let rows = app.db.all("deadlockStackMember.names", sql, &[]).await?;
    rows.iter()
        .map(|r| {
            let id: i64 = r.try_get(0)?;
            let name: Option<String> = r.try_get::<_, Option<String>>(1)?.or(r.try_get(2)?);
            Ok((id, name.unwrap_or_else(|| format!("Player {id}"))))
        })
        .collect()
}

/// The stack's own matchmade 6v6 games on a hero.
async fn stack_on_hero(app: &App, hero: i64) -> Result<Vec<OnHero>, Fail> {
    let sql = r#"select "accountId"::int8, count(*), count(*) filter (where won) from deadlock_player_match
        where "heroId" = $1 and "gameMode" = 1 and "matchMode" in (1, 4, 8) group by "accountId""#;
    let args: [&dyn crate::db::Arg; 1] = [&hero];
    let (rows, names) = tokio::try_join!(app.db.all("deadlockPlayerMatch.onHero", sql, &args), stack_names(app))?;
    let mut out = Vec::new();
    for r in rows {
        let account: i64 = r.try_get(0)?;
        if let Some((_, name)) = names.iter().find(|n| n.0 == account) {
            out.push(OnHero { account_id: account, name: name.clone(), games: r.try_get(1)?, wins: r.try_get(2)? });
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.games));
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    patch_id: String,
    title: String,
    date: f64,
    lines: Vec<String>,
}

/// A hero's lines in the patches: list items that open with its name and a colon.
fn changes(notes: &[Note], hero: &str) -> Vec<Change> {
    let prefix = format!("{}:", hero.to_lowercase());
    let mut out = Vec::new();
    for n in notes {
        let mut section: Option<&str> = None;
        let mut lines = Vec::new();
        for b in &n.blocks {
            if b.kind == "sub" || b.kind == "head" {
                section = Some(&b.text);
            } else if b.kind == "item" && b.text.to_lowercase().starts_with(&prefix) {
                let rest: String = b.text.chars().skip(prefix.chars().count()).collect();
                let line = js::trim(&rest);
                lines.push(match section {
                    Some(s) if s.to_lowercase().contains("street brawl") => format!("{s}: {line}"),
                    _ => line.to_owned(),
                });
            }
        }
        if !lines.is_empty() {
            out.push(Change { patch_id: n.id.clone(), title: n.title.clone(), date: n.date, lines });
        }
        if out.len() >= 4 {
            break;
        }
    }
    out
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroDetail {
    filters: Filters,
    since: f64,
    matches: f64,
    generated_at: f64,
    hero: Option<HeroRow>,
    win_rank: Option<usize>,
    hero_count: usize,
    good_against: Vec<Matchup>,
    bad_against: Vec<Matchup>,
    best_with: Vec<Matchup>,
    items: Vec<ItemRow>,
    abilities: Vec<Ability>,
    ability_paths: Vec<Path>,
    changes: Vec<Change>,
    stack: Vec<OnHero>,
}

/// A section that fails is left empty on the page.
fn or_empty<T>(part: &str, got: Result<T, Fail>) -> Option<T> {
    got.map_err(|error| eprintln!("[deadlock:hero-{part}] {error:?}")).ok()
}

/// One hero's page, or None for a hero the game does not have.
pub async fn hero_detail(app: &App, f: &Filters, hero: i64) -> Result<Option<HeroDetail>, Fail> {
    let assets = assets(app).await;
    let Some(asset) = assets.hero(hero as f64) else { return Ok(None) };
    let board = hero_board(app, f).await?;
    let index = board.heroes.iter().position(|h| h.hero_id == hero as f64);
    // One after another, not together: the community API sheds load.
    let table = or_empty("matchups", matchups(app, f).await);
    let items = or_empty("items", item_board(app, f, Some(hero)).await);
    let own = or_empty("abilities", abilities(app, hero).await);
    let orders = or_empty("paths", ability_paths(app, f, hero).await);
    let notes = or_empty("patches", patch_notes(app).await);
    let stack = or_empty("stack", stack_on_hero(app, hero).await);
    let of = |side: fn(&Matchups) -> &BTreeMap<u64, Vec<Matchup>>| {
        table.as_ref().and_then(|t| side(t).get(&(hero as u64)).cloned()).unwrap_or_default()
    };
    Ok(Some(HeroDetail {
        filters: board.filters.clone(),
        since: board.since,
        matches: board.matches,
        generated_at: board.generated_at,
        hero: index.map(|i| board.heroes[i].clone()),
        win_rank: index.map(|i| i + 1),
        hero_count: board.heroes.len(),
        good_against: of(|t| &t.good),
        bad_against: of(|t| &t.bad),
        best_with: of(|t| &t.with),
        items: items.map(|i| i.items.iter().take(40).cloned().collect()).unwrap_or_default(),
        abilities: own.map(|a| (*a).clone()).unwrap_or_default(),
        ability_paths: orders.map(|p| (*p).clone()).unwrap_or_default(),
        changes: changes(notes.as_deref().map_or(&[], Vec::as_slice), &asset.name),
        stack: stack.unwrap_or_default(),
    }))
}

// ── Builds ──

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BuildItem {
    item_id: f64,
    note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BuildPhase {
    name: String,
    note: Option<String>,
    items: Vec<BuildItem>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HeroBuild {
    build_id: f64,
    hero_id: f64,
    name: String,
    description: Option<String>,
    author_id: f64,
    version: f64,
    updated_at: f64,
    favorites: Option<f64>,
    weekly_favorites: Option<f64>,
    phases: Vec<BuildPhase>,
}

/// `str` of `meta.ts`: trimmed, and not empty.
fn trimmed<'a>(row: &'a Json, name: &str) -> Option<&'a str> {
    row.get(name).and_then(Json::as_str).map(js::trim).filter(|s| !s.is_empty())
}

fn cap(text: Option<&str>, most: usize) -> Option<String> {
    let flat = text?.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    Some(if js::len(&flat) > most {
        format!("{}…", js::head(&flat, most - 1).trim_end_matches(js::is_space))
    } else {
        flat
    })
}

/// One `/v1/builds` entry, or None when it has no hero or id.
pub fn to_build(entry: &Json) -> Option<HeroBuild> {
    let none = Json::Null;
    let b = entry.get("hero_build").unwrap_or(&none);
    let (build_id, hero_id) = (num(b, "hero_build_id"), num(b, "hero_id"));
    if build_id == 0.0 || hero_id == 0.0 {
        return None;
    }
    let phases = rows(b.get("details").and_then(|d| d.get("mod_categories")))
        .map(|c| BuildPhase {
            name: cap(trimmed(c, "name"), 40).unwrap_or_default(),
            note: cap(trimmed(c, "description"), 400),
            items: rows(c.get("mods"))
                .filter(|m| num(m, "ability_id") > 0.0)
                .map(|m| BuildItem { item_id: num(m, "ability_id"), note: cap(trimmed(m, "annotation"), 160) })
                .collect(),
        })
        .filter(|p| !p.items.is_empty())
        .collect();
    Some(HeroBuild {
        build_id,
        hero_id,
        name: cap(trimmed(b, "name"), 80).unwrap_or_else(|| format!("Build {}", show(build_id))),
        description: cap(trimmed(b, "description"), 600),
        author_id: num(b, "author_account_id"),
        version: num(b, "version"),
        updated_at: num(b, "last_updated_timestamp"),
        favorites: entry.get("num_favorites").and_then(Json::as_f64),
        weekly_favorites: entry.get("num_weekly_favorites").and_then(Json::as_f64),
        phases,
    })
}

#[derive(Serialize, Deserialize)]
pub struct BuildPage {
    builds: Vec<HeroBuild>,
    next: Option<i64>,
}

const BUILD_PAGE: usize = 12;

pub async fn builds(
    app: &App,
    hero: Option<i64>,
    sort: &str,
    lang: Option<&str>,
    search: &str,
    start: i64,
) -> Result<Arc<BuildPage>, Fail> {
    let search = search.to_lowercase();
    let key = format!(
        "deadlock:meta:builds:v2:{}:{sort}:{}:{start}:{}",
        hero.map_or_else(|| "all".to_owned(), |h| h.to_string()),
        lang.unwrap_or("any"),
        js::encode_component(&search)
    );
    let ttl = if search.is_empty() { 30 * 60_000 } else { 10 * 60_000 };
    let load = async || {
        let by = match sort {
            "favorites" => "favorites",
            "updated" => "updated_at",
            _ => "weekly_favorites",
        };
        let path = {
            let mut params = url::form_urlencoded::Serializer::new(String::new());
            params
                .append_pair("sort_by", by)
                .append_pair("sort_direction", "desc")
                .append_pair("only_latest", "true")
                .append_pair("limit", &(BUILD_PAGE + 1).to_string())
                .append_pair("start", &start.to_string());
            if let Some(hero) = hero {
                params.append_pair("hero_id", &hero.to_string());
            }
            if let Some(lang) = lang {
                params.append_pair("build_language", lang);
            }
            if !search.is_empty() {
                params.append_pair("search_name", &search);
            }
            format!("/v1/builds?{}", params.finish())
        };
        let raw = Client::from_env().get_json(&path, 30_000).await?;
        let mut builds: Vec<HeroBuild> = raw.as_array().unwrap_or_default().iter().filter_map(to_build).collect();
        let next = (builds.len() > BUILD_PAGE).then_some(start + BUILD_PAGE as i64);
        builds.truncate(BUILD_PAGE);
        Ok(BuildPage { builds, next })
    };
    app.cache.get(&key, Keep::ms(ttl), load).await
}

// ── Leaderboards, ranks, patches ──

/// The upstream board without the fields the page never reads.
fn trim_board(raw: &Json) -> Json {
    let entries = rows(raw.get("entries")).map(|e| {
        let kept = ["account_name", "possible_account_ids", "rank", "top_hero_ids"];
        Json::Object(kept.iter().filter_map(|k| Some(((*k).to_owned(), e.get(k)?.clone()))).collect())
    });
    object([("entries", Json::Array(entries.collect()))])
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptBoard {
    raw: Json,
    generated_at: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: f64,
    name: String,
    top_heroes: Vec<f64>,
    stack_account_id: Option<i64>,
    stack_name: Option<String>,
}

fn entries(raw: &Json, stack: &[(i64, String)]) -> Vec<Entry> {
    let numbers = |e: &Json, name: &str| -> Vec<f64> {
        e.get(name).and_then(Json::as_array).unwrap_or_default().iter().filter_map(Json::as_f64).collect()
    };
    let mut out: Vec<Entry> = rows(raw.get("entries"))
        .filter(|e| num(e, "rank") > 0.0)
        .map(|e| {
            let hit =
                numbers(e, "possible_account_ids").into_iter().find_map(|a| stack.iter().find(|s| s.0 as f64 == a));
            let mut top_heroes = numbers(e, "top_hero_ids");
            top_heroes.truncate(3);
            Entry {
                rank: num(e, "rank"),
                name: cap(trimmed(e, "account_name"), 40).unwrap_or_default(),
                top_heroes,
                stack_account_id: hit.map(|h| h.0),
                stack_name: hit.map(|h| h.1.clone()),
            }
        })
        .collect();
    out.sort_by(|a, b| a.rank.total_cmp(&b.rank));
    out
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RankShare {
    badge: f64,
    players: f64,
}

/// How many players hold each badge, over the last 30 days.
async fn rank_shares(app: &App) -> Result<Arc<Vec<RankShare>>, Fail> {
    let load = async || {
        let raw = Client::from_env().get_json("/v1/analytics/badge-distribution", 30_000).await?;
        let mut shares: Vec<RankShare> = rows(Some(&raw))
            .map(|r| RankShare { badge: num(r, "badge_level"), players: num(r, "unique_players") })
            .filter(|r| r.badge > 0.0 && r.players > 0.0)
            .collect();
        shares.sort_by(|a, b| a.badge.total_cmp(&b.badge));
        Ok(shares)
    };
    kept(app, "deadlock:meta:badges:v1", 6 * HOUR, |v: &Vec<RankShare>| !v.is_empty(), load).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboard {
    region: String,
    hero_id: Option<i64>,
    entries: Vec<Entry>,
    generated_at: f64,
    ranks: Vec<RankShare>,
}

pub async fn leaderboard(app: &App, region: &str, hero: Option<i64>) -> Result<Leaderboard, Fail> {
    let of = hero.map_or_else(|| "all".to_owned(), |h| h.to_string());
    let load = async || {
        let at = hero.map(|h| format!("/{h}")).unwrap_or_default();
        let raw = Client::from_env().get_json(&format!("/v1/leaderboard/{region}{at}"), 30_000).await?;
        Ok(KeptBoard { raw: trim_board(&raw), generated_at: At::now().0 as f64 })
    };
    let key = format!("deadlock:meta:leaderboard:v1:{region}:{of}");
    let board = app.cache.get(&key, Keep::ms(15 * 60_000), load).await?;
    // Matched to the stack on every read, so a member added a minute ago shows at once.
    let names = stack_names(app).await.unwrap_or_else(|error| {
        eprintln!("[deadlock:leaderboard-stack] {error:?}");
        Vec::new()
    });
    let ranks = match rank_shares(app).await {
        Ok(ranks) => (*ranks).clone(),
        Err(error) => {
            eprintln!("[deadlock:rank-shares] {error:?}");
            Vec::new()
        }
    };
    Ok(Leaderboard {
        region: region.to_owned(),
        hero_id: hero,
        entries: entries(&board.raw, &names),
        generated_at: board.generated_at,
        ranks,
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Block {
    kind: String,
    text: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Note {
    id: String,
    title: String,
    date: f64,
    url: String,
    blocks: Vec<Block>,
}

/// The game's latest patch notes from its Steam announcements, newest first.
pub async fn patch_notes(app: &App) -> Result<Arc<Vec<Note>>, Fail> {
    let load = async || news("https://api.steampowered.com").await.map_err(Fail::from);
    kept(app, "deadlock:meta:patches:v1", HOUR, |v: &Vec<Note>| !v.is_empty(), load).await
}

/// Deadlock's Steam app.
const APP: u32 = 1_422_450;

async fn news(steam: &str) -> Result<Vec<Note>, Up> {
    let url = format!(
        "{steam}/ISteamNews/GetNewsForApp/v2/?appid={APP}&count=40&maxlength=0\
         &feeds=steam_community_announcements&format=json"
    );
    let patience = Duration::from_secs(15);
    let request = Request::get(url)
        .header(header::USER_AGENT, "rmh-steam/1.0")
        .header(header::ACCEPT, "application/json")
        .body(Full::new(Bytes::new()))
        .map_err(Fail::broke)?;
    let response = outbound::send(request, patience).await?;
    if !response.status().is_success() {
        return Err(Fail::broke(format!("steam news {}", response.status())).into());
    }
    let body = outbound::read(response.into_body(), 16 << 20, patience).await?;
    let body = Json::parse(&body).ok_or_else(|| Fail::broke("steam news is no JSON"))?;
    Ok(notes(&body))
}

fn notes(body: &Json) -> Vec<Note> {
    let items = body.get("appnews").and_then(|a| a.get("newsitems"));
    let text = |r: &Json, name: &str| r.get(name).and_then(Json::as_str).unwrap_or_default().to_owned();
    let mut posts: Vec<&Json> =
        rows(items).filter(|r| !text(r, "gid").is_empty() && !text(r, "title").is_empty()).collect();
    let date = |r: &Json| finite(r.get("date")).unwrap_or(0.0);
    posts.sort_by(|a, b| date(b).total_cmp(&date(a)));
    posts
        .into_iter()
        .filter(|r| {
            let tagged = r.get("tags").and_then(Json::as_array).unwrap_or_default();
            let title = text(r, "title").to_lowercase();
            tagged.iter().any(|t| t.as_str() == Some("patchnotes"))
                || title.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == "update")
        })
        .take(20)
        .map(|r| {
            let id = text(r, "gid");
            Note {
                url: format!("https://store.steampowered.com/news/app/{APP}/view/{}", js::encode_component(&id)),
                title: js::trim(&text(r, "title")).to_owned(),
                date: date(r),
                blocks: parse_body(&text(r, "contents")),
                id,
            }
        })
        .filter(|n| !n.blocks.is_empty())
        .collect()
}

/// Every span that `find` names, by its bytes, replaced by what it says.
fn replace_spans(text: &str, find: impl Fn(&str) -> Option<(usize, String)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match find(rest) {
            Some((taken, with)) if taken > 0 => {
                out.push_str(&with);
                rest = &rest[taken..];
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

fn starts(text: &str, with: &str) -> bool {
    text.get(..with.len()).is_some_and(|head| head.eq_ignore_ascii_case(with))
}

fn find_ci(text: &str, what: &str) -> Option<usize> {
    text.to_ascii_lowercase().find(what)
}

fn clean(line: &str) -> String {
    let links = replace_spans(line, |s| {
        if !starts(s, "[url=") {
            return None;
        }
        let open = s.find(']')? + 1;
        let end = open + find_ci(&s[open..], "[/url]")?;
        Some((end + 6, s[open..end].to_owned()))
    });
    let tags = replace_spans(&links, |s| {
        let inner = s.strip_prefix('[')?;
        let inner = inner.strip_prefix('/').unwrap_or(inner);
        let name = inner.find(|c: char| !(c.is_ascii_alphanumeric() || c == '*')).unwrap_or(inner.len());
        let after = &inner[name..];
        let close = match after.chars().next()? {
            ']' => 0,
            ' ' | '=' => after.find(']')?,
            _ => return None,
        };
        (name > 0).then(|| (s.len() - after.len() + close + 1, String::new()))
    });
    let html =
        replace_spans(&tags, |s| s.strip_prefix('<').and_then(|r| r.find('>')).map(|at| (at + 2, String::new())));
    let entities = replace_spans(&html, |s| {
        let names =
            [("amp", "&"), ("lt", "<"), ("gt", ">"), ("quot", "\""), ("#39", "'"), ("apos", "'"), ("nbsp", " ")];
        let inner = s.strip_prefix('&')?;
        names.iter().find_map(|(name, with)| {
            inner.strip_prefix(name)?.starts_with(';').then(|| (name.len() + 2, (*with).to_owned()))
        })
    });
    entities.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// One post's BBCode body as heads, sub-heads, list items and paragraphs, at most 600.
pub fn parse_body(body: &str) -> Vec<Block> {
    let pictures = replace_spans(body, |s| {
        if !starts(s, "[img") {
            return None;
        }
        let open = s.find(']')? + 1;
        let end = open + find_ci(&s[open..], "[/img]")?;
        Some((end + 6, String::new()))
    });
    let pictures = replace_spans(&pictures, |s| {
        starts(s, "[img").then(|| s.find(']')).flatten().map(|at| (at + 1, String::new()))
    });
    let lines = pictures.replace("\r\n", "\n").replace('\r', "\n");
    let heads = replace_spans(&lines, |s| {
        let head = |s: &str, mark: &str| {
            starts(s, mark)
                && s.as_bytes().get(mark.len()).is_some_and(|b| (b'1'..=b'6').contains(b))
                && s.as_bytes().get(mark.len() + 1) == Some(&b']')
        };
        if !head(s, "[h") {
            return None;
        }
        let end = (4..s.len()).find(|&at| s.is_char_boundary(at) && head(&s[at..], "[/h"))?;
        Some((end + 5, format!("\n\u{1}{}\n", &s[4..end])))
    });
    let items = heads.replace("[*]", "\n- ");
    let blocks = replace_spans(&items, |s| {
        ["[p]", "[/p]", "[list]", "[/list]", "[olist]", "[/olist]"]
            .iter()
            .find(|tag| starts(s, tag))
            .map(|tag| (tag.len(), "\n".to_owned()))
    });
    let mut out: Vec<Block> = Vec::new();
    for line in blocks.split('\n') {
        if js::trim(line).is_empty() {
            continue;
        }
        let at = line.trim_start_matches(js::is_space);
        let ended = at.trim_end_matches(js::is_space);
        let bold = (starts(ended, "[b]") && ended.len() > 7 && ended.to_ascii_lowercase().ends_with("[/b]"))
            .then(|| &ended[3..ended.len() - 4]);
        let item = ["-", "•", "*", "[*]"].iter().find_map(|mark| at.strip_prefix(mark));
        let (kind, raw) = if let Some(head) = line.strip_prefix('\u{1}') {
            ("head", head)
        } else if let Some(bold) = bold {
            ("sub", bold)
        } else if let Some(item) = item {
            ("item", item.trim_start_matches(js::is_space))
        } else {
            ("text", line)
        };
        let mut text = clean(raw);
        if kind == "sub" && text.ends_with(':') {
            text.pop();
        }
        let rule = text.len() >= 3 && text.bytes().all(|b| b == b'-');
        if text.is_empty() || rule || out.len() >= 600 {
            continue;
        }
        if js::len(&text) > 600 {
            text = format!("{}…", js::head(&text, 599));
        }
        out.push(Block { kind: kind.to_owned(), text });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_is_read_as_plain_blocks() {
        let body = "[h2]Heroes[/h2][b]General:[/b]\n[list][*]Haze: [url=x]faster[/url] &amp; more[/list][img]a[/img]";
        let got: Vec<(String, String)> = parse_body(body).into_iter().map(|b| (b.kind, b.text)).collect();
        let want = [("head", "Heroes"), ("sub", "General"), ("item", "Haze: faster & more")];
        assert_eq!(got, want.map(|(k, t)| (k.to_owned(), t.to_owned())));
    }

    #[test]
    fn only_a_heros_own_figures_make_its_row() {
        let raw = Json::parse(br#"[{"hero_id":1,"matches":24,"wins":12,"total_kills":48},{"hero_id":0}]"#).unwrap();
        let (heroes, matches) = hero_rows(&raw);
        assert_eq!((heroes.len(), matches, heroes[0].win_rate, heroes[0].kills), (1, 2.0, 0.5, 2.0));
    }
}
