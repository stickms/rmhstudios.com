//! What the tracker's pages read (`read.server.ts`). A stack member's figures come from the stored lines; any other
//! account is read live from the community API, kept ten minutes and never stored.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::assets::proxied;
use super::stats::{self, Days, SECONDS_A_DAY, Window, Windows};
use super::store::{self, Line};
use super::{Client, Mate, SteamProfile, briefing, is_missing, not_found_upstream, rows};
use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::steam::{self, Parsed};

pub const TAG: &str = "deadlock";

fn seconds_now() -> f64 {
    At::now().0.div_euclid(1000) as f64
}

/// A field that is there and null, told apart from one that is not there.
fn said<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(from).map(Some)
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Identity {
    account_id: f64,
    name: String,
    persona_name: Option<String>,
    avatar: Option<String>,
    profile_url: Option<String>,
    country_code: Option<String>,
    rank_badge: f64,
    is_stack: bool,
    last_synced_at: Option<f64>,
    last_sync_error: Option<String>,
    #[serde(default, deserialize_with = "said", skip_serializing_if = "Option::is_none")]
    display_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "said", skip_serializing_if = "Option::is_none")]
    nickname: Option<Option<String>>,
    #[serde(default, deserialize_with = "said", skip_serializing_if = "Option::is_none")]
    bio: Option<Option<String>>,
}

// ── The stack ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Top {
    hero_id: f64,
    matches: f64,
    win_rate: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    identity: Identity,
    windows: Windows<stats::Summary>,
    form: Vec<bool>,
    top_heroes: Vec<Top>,
    last_match_at: Option<f64>,
    rank_week_ago: Option<f64>,
    impact: Windows<stats::ModeInputs>,
    sort_order: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    members: Vec<Card>,
    totals: Windows<stats::Summary>,
    feed: Vec<stats::FeedMatch>,
    duos: Vec<stats::Duo>,
    party_matches: u32,
    party_wins: u32,
    briefing: Option<Json>,
    briefings: Vec<Json>,
    time_zone: String,
    generated_at: f64,
    impact_weights: stats::Weights,
}

fn windows(lines: &[&Line], days: &Days) -> Windows<stats::Summary> {
    let matchmade: Vec<&Line> = lines.iter().copied().filter(|l| stats::is_matchmade(l)).collect();
    Windows::make(|w| stats::summarize(&stats::in_window(&matchmade, w, days)))
}

async fn member_rows(app: &App) -> Result<Vec<(Identity, i32)>, Fail> {
    let sql = r#"select m."accountId"::int8, m."displayName", m.nickname, m.bio, m."sortOrder", p."personaName",
            p."avatarUrl", p."profileUrl", p."countryCode", p."rankBadge", p."lastSyncedAt", p."lastSyncError"
        from deadlock_stack_member m join deadlock_player p on p."accountId" = m."accountId"
        order by m."sortOrder", m."createdAt""#;
    let rows = app.db.all("deadlockStackMember.cards", sql, &[]).await?;
    rows.iter()
        .map(|r| {
            let account: i64 = r.try_get(0)?;
            let display: Option<String> = r.try_get(1)?;
            let persona: Option<String> = r.try_get(5)?;
            let avatar: Option<String> = r.try_get(6)?;
            let synced: Option<At> = r.try_get(10)?;
            let identity = Identity {
                account_id: account as f64,
                name: display.clone().or_else(|| persona.clone()).unwrap_or_else(|| format!("Player {account}")),
                persona_name: persona,
                avatar: proxied(avatar.as_deref()),
                profile_url: r.try_get(7)?,
                country_code: r.try_get(8)?,
                rank_badge: f64::from(r.try_get::<_, i32>(9)?),
                is_stack: true,
                last_synced_at: synced.map(|at| at.0.div_euclid(1000) as f64),
                last_sync_error: r.try_get(11)?,
                display_name: Some(display),
                nickname: Some(r.try_get(2)?),
                bio: Some(r.try_get(3)?),
            };
            Ok((identity, r.try_get(4)?))
        })
        .collect()
}

async fn build_overview(app: &App) -> Result<Json, Fail> {
    let at = seconds_now();
    let (members, briefings, weights) =
        tokio::try_join!(member_rows(app), briefing::recent(app, 14), store::impact_weights(app))?;
    let ids: Vec<i64> = members.iter().map(|m| m.0.account_id as i64).collect();
    let lines = store::load_lines(app, &ids, None).await?;
    let days = Days::of(app, at, lines.iter().map(|l| l.started_at)).await?;
    let all: Vec<&Line> = lines.iter().collect();
    let cards = members
        .into_iter()
        .map(|(identity, sort_order)| {
            let mine: Vec<&Line> = all.iter().copied().filter(|l| l.account_id == Some(identity.account_id)).collect();
            let matchmade: Vec<&Line> = mine.iter().copied().filter(|l| stats::is_matchmade(l)).collect();
            let month = stats::in_window(&matchmade, Window::Month, &days);
            let top_heroes = stats::hero_table(&month, &[])
                .iter()
                .take(3)
                .map(|h| {
                    let (hero_id, matches, win_rate) = h.top();
                    Top { hero_id, matches, win_rate }
                })
                .collect();
            Card {
                windows: windows(&mine, &days),
                form: stats::form(&matchmade, 10),
                top_heroes,
                last_match_at: mine.first().map(|l| l.started_at),
                rank_week_ago: stats::badge_at(&mine, at - 7.0 * SECONDS_A_DAY),
                impact: stats::mode_windows(&mine, &days),
                sort_order,
                identity,
            }
        })
        .collect();
    let matchmade: Vec<&Line> = all.iter().copied().filter(|l| stats::is_matchmade(l)).collect();
    let month = stats::in_window(&matchmade, Window::Month, &days);
    let (party_matches, party_wins) = stats::party_record(&month);
    let mut duos = stats::duos(&month);
    duos.truncate(12);
    let overview = Overview {
        members: cards,
        totals: windows(&all, &days),
        feed: stats::feed(&all, 30),
        duos,
        party_matches,
        party_wins,
        briefing: briefings.first().cloned(),
        briefings,
        time_zone: days.zone.clone(),
        generated_at: at,
        impact_weights: weights,
    };
    Json::parse(&js::stringify(&overview)?).ok_or_else(|| Fail::broke("the overview"))
}

pub async fn stack_overview(app: &App) -> Result<std::sync::Arc<Json>, Fail> {
    app.cache.get("deadlock:stack:v2", Keep::ms(60_000).tagged(&[TAG]), async || build_overview(app).await).await
}

// ── One player ──

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Source {
    identity: Identity,
    lines: Vec<Line>,
    hero_aggregates: Vec<Json>,
    mates: Vec<Mate>,
    live: bool,
}

async fn stored_source(app: &App, account: i64) -> Result<Option<Source>, Fail> {
    let sql = r#"select m."displayName", m.nickname, m.bio, p."personaName", p."avatarUrl", p."profileUrl",
            p."countryCode", p."rankBadge", p."lastSyncedAt", p."lastSyncError", p."heroStats", p."mateStats"
        from deadlock_player p join deadlock_stack_member m on m."accountId" = p."accountId"
        where p."accountId" = $1"#;
    let Some(r) = app.db.one("deadlockPlayer.stored", sql, &[&account]).await? else { return Ok(None) };
    let lines = store::load_lines(app, &[account], None).await?;
    let display: Option<String> = r.try_get(0)?;
    let persona: Option<String> = r.try_get(3)?;
    let avatar: Option<String> = r.try_get(4)?;
    let synced: Option<At> = r.try_get(8)?;
    let heroes: Option<Json> = r.try_get(10)?;
    let mates: Option<Json> = r.try_get(11)?;
    let mates = mates.filter(|m| m.get("at").and_then(Json::as_f64).is_some());
    let identity = Identity {
        account_id: account as f64,
        name: display.or_else(|| persona.clone()).unwrap_or_else(|| format!("Player {account}")),
        persona_name: persona,
        avatar: proxied(avatar.as_deref()),
        profile_url: r.try_get(5)?,
        country_code: r.try_get(6)?,
        rank_badge: f64::from(r.try_get::<_, i32>(7)?),
        is_stack: true,
        last_synced_at: synced.map(|at| at.0.div_euclid(1000) as f64),
        last_sync_error: r.try_get(9)?,
        display_name: None,
        nickname: Some(r.try_get(1)?),
        bio: Some(r.try_get(2)?),
    };
    let mates = mates.as_ref().and_then(|m| m.get("rows"));
    Ok(Some(Source {
        identity,
        lines,
        hero_aggregates: rows(heroes.as_ref()).cloned().collect(),
        mates: rows(mates)
            .map(|m| Mate {
                mate_id: super::num(m, "mateId"),
                matches: super::num(m, "matches"),
                wins: super::num(m, "wins"),
            })
            .collect(),
        live: false,
    }))
}

async fn live_source(client: &Client, account: i64) -> Result<Source, Fail> {
    let asked = [account];
    let (lines, profiles, ranks, heroes, mates) = tokio::join!(
        client.match_history(account),
        client.steam_profiles(&asked),
        client.ranks(&asked),
        client.hero_stats(&asked),
        client.mate_stats(account),
    );
    let mut lines = lines?;
    let p = profiles.unwrap_or_default().remove(&account);
    if lines.is_empty() && p.is_none() {
        return Err(not_found_upstream());
    }
    lines.sort_by(|a, b| b.started_at.total_cmp(&a.started_at).then(b.match_id.total_cmp(&a.match_id)));
    let persona = p.as_ref().and_then(|p| p.persona_name.clone());
    Ok(Source {
        identity: Identity {
            account_id: account as f64,
            name: persona.clone().unwrap_or_else(|| format!("Player {account}")),
            persona_name: persona,
            avatar: proxied(p.as_ref().and_then(|p| p.avatar.as_deref())),
            profile_url: p.as_ref().and_then(|p| p.profile_url.clone()),
            country_code: p.as_ref().and_then(|p| p.country_code.clone()),
            rank_badge: ranks.unwrap_or_default().get(&account).copied().unwrap_or(0.0),
            is_stack: false,
            last_synced_at: Some(seconds_now()),
            last_sync_error: None,
            display_name: None,
            nickname: None,
            bio: None,
        },
        lines,
        hero_aggregates: heroes.unwrap_or_default().remove(&account).unwrap_or_default(),
        mates: mates.unwrap_or_default(),
        live: true,
    })
}

async fn source(app: &App, account: i64) -> Result<Option<std::sync::Arc<Source>>, Fail> {
    let keep = Keep::ms(60_000).tagged(&[TAG]);
    let key = format!("deadlock:player:{account}");
    let stored: std::sync::Arc<Option<Source>> =
        app.cache.get(&key, keep, async || stored_source(app, account).await).await?;
    if let Some(stored) = &*stored {
        return Ok(Some(std::sync::Arc::new(stored.clone())));
    }
    let key = format!("deadlock:live:v1:{account}");
    let load = async || live_source(&Client::from_env(), account).await;
    match app.cache.get(&key, Keep::ms(10 * 60_000), load).await {
        Ok(live) => Ok(Some(live)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MateLine {
    account_id: f64,
    name: Option<String>,
    avatar: Option<String>,
    matches: f64,
    wins: f64,
    is_stack: bool,
}

async fn mate_lines(app: &App, mates: &[Mate]) -> Result<Vec<MateLine>, Fail> {
    if mates.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = mates.iter().map(|m| m.mate_id as i64).collect();
    let joined: Vec<String> = mates.iter().map(|m| super::assets::show(m.mate_id)).collect();
    let key = format!("deadlock:profiles:{}", joined.join(","));
    let load = async || -> Result<Vec<SteamProfile>, Fail> {
        Ok(Client::from_env().steam_profiles(&ids).await.unwrap_or_default().into_values().collect())
    };
    let (stack, profiles) =
        tokio::try_join!(store::on_stack(app, &ids), app.cache.get(&key, Keep::ms(6 * 3_600_000), load))?;
    let by_id: HashMap<u64, &SteamProfile> = profiles.iter().map(|p| (p.account_id.to_bits(), p)).collect();
    Ok(mates
        .iter()
        .map(|m| {
            let profile = by_id.get(&m.mate_id.to_bits());
            MateLine {
                account_id: m.mate_id,
                name: profile.and_then(|p| p.persona_name.clone()),
                avatar: proxied(profile.and_then(|p| p.avatar.as_deref())),
                matches: m.matches,
                wins: m.wins,
                is_stack: stack.contains(&(m.mate_id as i64)),
            }
        })
        .collect())
}

pub const MATCH_PAGE: usize = 30;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    identity: Identity,
    windows: Windows<stats::Summary>,
    ranked: stats::Summary,
    heroes: Vec<stats::HeroLine>,
    activity: Vec<stats::ActivityDay>,
    hour_of_week: Vec<u32>,
    rank_history: Vec<stats::RankPoint>,
    form: Vec<bool>,
    mates: Vec<MateLine>,
    matches: Vec<Line>,
    total_matches: usize,
    live: bool,
    generated_at: f64,
}

/// The player page, or None for an account with no profile and no games.
pub async fn player_report(app: &App, account: i64) -> Result<Option<Report>, Fail> {
    let Some(src) = source(app, account).await? else { return Ok(None) };
    let at = seconds_now();
    let days = Days::of(app, at, src.lines.iter().map(|l| l.started_at)).await?;
    let all: Vec<&Line> = src.lines.iter().collect();
    let matchmade: Vec<&Line> = all.iter().copied().filter(|l| stats::is_matchmade(l)).collect();
    let ranked: Vec<&Line> = all.iter().copied().filter(|l| stats::is_ranked(l)).collect();
    Ok(Some(Report {
        identity: src.identity.clone(),
        windows: windows(&all, &days),
        ranked: stats::summarize(&ranked),
        heroes: stats::hero_table(&matchmade, &src.hero_aggregates),
        activity: stats::activity(&matchmade, &days, 182),
        hour_of_week: stats::hour_of_week(&matchmade),
        rank_history: stats::rank_history(&all),
        form: stats::form(&matchmade, 20),
        mates: mate_lines(app, &src.mates).await?,
        matches: src.lines.iter().take(MATCH_PAGE).cloned().collect(),
        total_matches: src.lines.len(),
        live: src.live,
        generated_at: at,
    }))
}

#[derive(Serialize)]
pub struct Page {
    matches: Vec<Line>,
    total: usize,
}

pub async fn player_matches(
    app: &App,
    account: i64,
    offset: usize,
    filter: &str,
    hero: Option<i64>,
) -> Result<Option<Page>, Fail> {
    let Some(src) = source(app, account).await? else { return Ok(None) };
    let lines: Vec<&Line> = src
        .lines
        .iter()
        .filter(|m| {
            hero.is_none_or(|hero| m.hero_id == hero as f64)
                && match filter {
                    "matchmade" => stats::is_matchmade(m),
                    "ranked" => stats::is_ranked(m),
                    "unranked" => stats::is_matchmade(m) && !stats::is_ranked(m),
                    "private" => stats::is_private(m),
                    _ => true,
                }
        })
        .collect();
    let matches = lines.iter().skip(offset).take(MATCH_PAGE).map(|m| (*m).clone()).collect();
    Ok(Some(Page { matches, total: lines.len() }))
}

// ── Lookup ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    account_id: f64,
    name: String,
    avatar: Option<String>,
    is_stack: bool,
    #[serde(rename = "matchesLast30d")]
    matches_last_30d: Option<f64>,
}

/// The lookup box: a Steam id or a link names one account, anything else is a name search.
pub async fn lookup(app: &App, q: &str) -> Result<Vec<Hit>, Fail> {
    let parsed = steam::parse_steam_id(q);
    if matches!(parsed, Parsed::Empty) {
        return Ok(Vec::new());
    }
    let client = Client::from_env();
    let exact = async {
        Ok::<Option<i64>, Fail>(match &parsed {
            Parsed::Name { vanity: Some(vanity), .. } => {
                let key = format!("deadlock:vanity:{}", vanity.to_lowercase());
                let load = async || Ok(client.steam.resolve_vanity_url(vanity).await);
                let found = app.cache.get::<Option<u32>, _>(&key, Keep::ms(10 * 60_000), load).await?;
                found.map(i64::from)
            }
            Parsed::Name { .. } => None,
            _ => client.steam.resolve_account(q, true).await.map(|r| i64::from(r.account_id)),
        })
    };
    let found = async {
        match &parsed {
            Parsed::Name { query, .. } => {
                let key = format!("deadlock:search:{}", query.to_lowercase());
                let load = async || Ok(client.search_steam(query).await?);
                let hits = app.cache.get::<Vec<SteamProfile>, _>(&key, Keep::ms(10 * 60_000), load).await?;
                Ok::<_, Fail>((*hits).clone())
            }
            _ => Ok(Vec::new()),
        }
    };
    let (exact, mut profiles) = tokio::try_join!(exact, found)?;
    if let Some(exact) = exact.filter(|id| *id != 0) {
        let place = profiles.iter().position(|p| p.account_id == exact as f64);
        let own = match place {
            Some(at) => profiles[at].clone(),
            None => client.steam_profiles(&[exact]).await.unwrap_or_default().remove(&exact).unwrap_or(SteamProfile {
                account_id: exact as f64,
                persona_name: None,
                avatar: None,
                profile_url: None,
                country_code: None,
                matches_last_30d: None,
            }),
        };
        profiles.retain(|p| p.account_id != exact as f64);
        profiles.insert(0, own);
    }
    let ids: Vec<i64> = profiles.iter().map(|p| p.account_id as i64).collect();
    let stack = store::on_stack(app, &ids).await?;
    Ok(profiles
        .into_iter()
        .map(|p| Hit {
            account_id: p.account_id,
            name: p.persona_name.unwrap_or_else(|| format!("Player {}", super::assets::show(p.account_id))),
            avatar: proxied(p.avatar.as_deref()),
            is_stack: stack.contains(&(p.account_id as i64)),
            matches_last_30d: p.matches_last_30d,
        })
        .collect())
}

// ── One match ──

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct BoardPlayer {
    account_id: f64,
    name: Option<String>,
    is_stack: bool,
    team: f64,
    hero_id: f64,
    level: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
    net_worth: f64,
    last_hits: f64,
    denies: f64,
    player_damage: f64,
    obj_damage: f64,
    healing: f64,
    damage_taken: f64,
    accuracy: f64,
    mvp_rank: Option<f64>,
    items: Vec<f64>,
    abandoned: bool,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    match_id: f64,
    started_at: f64,
    #[serde(rename = "durationS")]
    duration_s: f64,
    match_mode: f64,
    game_mode: f64,
    winning_team: f64,
    team_badges: [Option<f64>; 2],
    players: Vec<BoardPlayer>,
}

async fn build_board(client: &Client, match_id: i64) -> Result<Option<Board>, Fail> {
    let Some(meta) = client.match_metadata(match_id).await?.filter(|m| !m.players.is_empty()) else { return Ok(None) };
    let ids: Vec<i64> = meta.players.iter().map(|p| p.account_id as i64).filter(|id| *id > 0).collect();
    let profiles = client.steam_profiles(&ids).await.unwrap_or_default();
    let players = meta
        .players
        .iter()
        .map(|p| {
            let d = &p.details;
            let fired = d.shots_hit + d.shots_missed;
            BoardPlayer {
                account_id: p.account_id,
                name: profiles.get(&(p.account_id as i64)).and_then(|s| s.persona_name.clone()),
                is_stack: false,
                team: p.team,
                hero_id: p.hero_id,
                level: p.level,
                kills: p.kills,
                deaths: p.deaths,
                assists: p.assists,
                net_worth: p.net_worth,
                last_hits: p.last_hits,
                denies: p.denies,
                player_damage: d.player_damage,
                obj_damage: d.obj_damage,
                healing: d.healing,
                damage_taken: d.damage_taken,
                accuracy: if fired != 0.0 { d.shots_hit / fired } else { 0.0 },
                mvp_rank: d.mvp_rank,
                items: d.items.clone(),
                abandoned: p.abandoned,
            }
        })
        .collect();
    Ok(Some(Board {
        match_id: meta.match_id,
        started_at: meta.started_at,
        duration_s: meta.duration_s,
        match_mode: meta.match_mode,
        game_mode: meta.game_mode,
        winning_team: meta.winning_team,
        team_badges: meta.team_badges,
        players,
    }))
}

pub async fn match_board(app: &App, match_id: i64) -> Result<Option<Board>, Fail> {
    // A finished match never changes: kept for a day. What is not there is not kept.
    let keep = Keep::ms(24 * 3_600_000);
    let ttl = |v: &Option<Board>| if v.is_some() { keep.ttl } else { std::time::Duration::ZERO };
    let load = async || build_board(&Client::from_env(), match_id).await;
    let board = match app.cache.through(&format!("deadlock:match:v1:{match_id}"), keep, ttl, load).await {
        Ok(board) => board,
        Err(error) if is_missing(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let Some(mut board) = (*board).clone() else { return Ok(None) };
    let ids: Vec<i64> = board.players.iter().map(|p| p.account_id as i64).collect();
    let stack = store::on_stack(app, &ids).await?;
    for p in &mut board.players {
        p.is_stack = stack.contains(&(p.account_id as i64));
    }
    Ok(Some(board))
}
