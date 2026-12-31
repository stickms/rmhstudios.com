//! `/deadlock/match/:matchId` (`features/deadlock/ui/MatchPage.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Kit, asking, headed, kit, mode_name, with_when};
use crate::address::Address;
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    match_id: u64,
    started_at: f64,
    duration_s: f64,
    match_mode: i64,
    winning_team: u8,
    team_badges: [Option<i64>; 2],
    players: Vec<Player>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    account_id: u32,
    name: Option<String>,
    is_stack: bool,
    team: u8,
    hero_id: u32,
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
    items: Vec<u64>,
    abandoned: bool,
}

fn id(address: &Address) -> &str {
    let id = address.param("matchId");
    if (1..=12).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()) { id } else { "0" }
}

pub fn asks(address: &Address) -> Vec<String> {
    asking([format!("/api/deadlock/matches/{}", id(address))])
}

/// A match the game does not have, or a read that failed, is React's to say.
pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let board: Board = answers.found(1)?;
    let t = use_t("deadlock");
    let stack: Vec<u8> = board.players.iter().filter(|p| p.is_stack).map(|p| p.team).collect();
    let won = !stack.is_empty() && stack.iter().all(|team| *team == board.winning_team);
    let lost = !stack.is_empty() && stack.iter().all(|team| *team != board.winning_team);
    let lede = t.with(
        "match-lede",
        "{{mode}}, {{length}} long, played {{when}}.",
        &[("mode", &mode_name(t, board.match_mode)), ("length", &kit.f.clock(board.duration_s)), ("when", &"{{when}}")],
    );
    let title = t.with("match-title", "Match {{id}}", &[("id", &board.match_id)]).into_owned();
    let body = view! {
        <section class="dl-hero dl-rise" aria-labelledby="dl-match-title">
            <h1 class="dl-title" id="dl-match-title">{title}</h1>
            <p class="dl-lede">
                {with_when(&lede, board.started_at, "time")}
                " "
                {won.then(|| view! { <span class="dl-win">{t.s("match-stack-won", "The stack took this one.")}</span> })}
                {lost.then(|| view! { <span class="dl-loss">{t.s("match-stack-lost", "The stack fell in this one.")}</span> })}
            </p>
        </section>
        <div class="dl-section" style="display:grid;gap:18px">
            {team(&kit, &board, 0)}
            {team(&kit, &board, 1)}
        </div>
        <p class="dl-muted" style="font-size:13px;margin-top:14px">
            {t.s("match-items-note", "Items are the final build, without anything sold along the way.")}
        </p>
    };
    headed(
        &kit,
        address,
        body,
        "Match scoreboard | RMH Deadlock".to_owned(),
        "A Deadlock match scoreboard: both teams, every player’s line and final build.".to_owned(),
        Some((
            "deadlock-match",
            id(address),
            "A Deadlock match card: both teams with their kills, deaths, assists and souls.",
        )),
    )
}

fn team(kit: &Kit, board: &Board, side: u8) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    let mut players: Vec<&Player> = board.players.iter().filter(|p| p.team == side).collect();
    players.sort_by(|a, b| b.net_worth.total_cmp(&a.net_worth));
    let won = board.winning_team == side;
    let souls: f64 = players.iter().map(|p| p.net_worth).sum();
    let kills: f64 = players.iter().map(|p| p.kills).sum();
    let name = if side == 0 { t.s("team-amber", "The Hidden King") } else { t.s("team-sapphire", "The Archmother") };
    let head = format!("dl-team-{side}");
    let totals = t.with("team-totals", "{{k}} kills, {{s}} souls", &[("k", &f.int(kills)), ("s", &f.compact(souls))]);
    let caption = t.with("team-caption", "{{team}} scoreboard, by souls.", &[("team", &name)]);
    let columns = [
        t.s("col-player", "Player"),
        t.s("col-level", "Lvl"),
        t.s("col-kda-raw", "K / D / A"),
        t.s("col-souls-total", "Souls"),
        t.s("col-lh-dn", "LH / DN"),
        t.s("col-dmg-total", "Damage"),
        t.s("col-obj", "Objectives"),
        t.s("col-heal-total", "Healing"),
        t.s("col-taken", "Taken"),
        t.s("col-acc", "Acc"),
        t.s("col-items", "Build"),
    ]
    .map(|column| view! { <th scope="col">{column}</th> })
    .into_iter()
    .collect_view();
    let rows = players
        .into_iter()
        .map(|p| {
            let label = p.name.clone().unwrap_or_else(|| {
                t.with("player-unknown", "Account {{id}}", &[("id", &p.account_id)]).into_owned()
            });
            let items = p
                .items
                .iter()
                .filter_map(|id| {
                    let item = kit.assets.items.get(id)?;
                    let src = item.image.clone()?;
                    let name = item.name.clone();
                    Some(view! {
                        <img src=src alt=name.clone() title=name width="22" height="22" loading="lazy" decoding="async" />
                    })
                })
                .collect_view();
            let tag = |class: &'static str, said: &'static str| view! { <span class=class>{said}</span> };
            view! {
                <tr class=p.is_stack.then_some("dl-row--stack")>
                    <td>
                        <a class="dl-who" href=format!("/deadlock/player/{}", p.account_id)>
                            {kit.hero_icon(p.hero_id, "sm")}
                            <span>
                                {label}
                                <span class="dl-muted" style="display:block;font-size:12px">{kit.hero_name(p.hero_id)}</span>
                            </span>
                        </a>
                        {p.is_stack.then(|| tag("dl-tag dl-tag--brass", t.s("tag-stack-short", "Stack")))}
                        {(p.mvp_rank == Some(1.0)).then(|| tag("dl-tag dl-tag--brass", t.s("tag-mvp", "MVP")))}
                        {p.abandoned.then(|| tag("dl-tag dl-tag--ember", t.s("tag-abandon", "Left")))}
                    </td>
                    <td class="dl-num">{p.level.to_string()}</td>
                    <td class="dl-num">{format!("{} / {} / {}", p.kills, p.deaths, p.assists)}</td>
                    <td class="dl-num">{f.compact(p.net_worth)}</td>
                    <td class="dl-num">{format!("{} / {}", f.int(p.last_hits), f.int(p.denies))}</td>
                    <td class="dl-num">{f.compact(p.player_damage)}</td>
                    <td class="dl-num">{f.compact(p.obj_damage)}</td>
                    <td class="dl-num">{f.compact(p.healing)}</td>
                    <td class="dl-num">{f.compact(p.damage_taken)}</td>
                    <td class="dl-num">{f.pct(p.accuracy, 0)}</td>
                    <td><span class="dl-items">{items}</span></td>
                </tr>
            }
        })
        .collect_view();
    let badge = board.team_badges.get(usize::from(side)).copied().flatten();
    view! {
        <section class={if side == 0 { "dl-panel dl-team" } else { "dl-panel dl-team dl-team--sapphire" }} aria-labelledby=format!("dl-team-{side}")>
            <div class="dl-team__head">
                <h2 class="dl-team__name" id=head style="margin:0">
                    {name}
                    " "
                    <span class={if won { "dl-result dl-result--w" } else { "dl-result dl-result--l" }}>
                        {if won { t.s("result-win", "Victory") } else { t.s("result-loss", "Defeat") }}
                    </span>
                </h2>
                <span class="dl-muted" style="display:inline-flex;gap:10px;align-items:center">
                    {badge.map(|badge| kit.rank_badge(Some(badge)))}
                    {totals.into_owned()}
                </span>
            </div>
            <div class="dl-table-wrap">
                <table class="dl-table">
                    <caption class="dl-visually-hidden">{caption.into_owned()}</caption>
                    <thead><tr>{columns}</tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </section>
    }
}
