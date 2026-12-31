//! `/deadlock/stack` for everyone but an admin, who edits there and is React's (`features/deadlock/ui/StackRoster.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Kit, asking, avatar, is_admin, kit, page};
use crate::address::Address;
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    members: Vec<Member>,
    impact_weights: Weights,
}

#[derive(Deserialize)]
struct Weights {
    ranked: f64,
    unranked: f64,
    brawl: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    identity: Identity,
    windows: Windows,
    top_heroes: Vec<Top>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    account_id: u32,
    name: String,
    persona_name: Option<String>,
    avatar: Option<String>,
    rank_badge: Option<i64>,
    nickname: Option<String>,
    bio: Option<String>,
}

#[derive(Deserialize)]
struct Windows {
    all: Record,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    matches: u64,
    wins: u64,
    losses: u64,
    win_rate: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Top {
    hero_id: u32,
}

pub fn asks(_: &Address) -> Vec<String> {
    asking(["/api/deadlock/stack".to_owned()])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    if is_admin() {
        return None;
    }
    let kit = kit(answers, 2)?;
    let overview: Overview = answers.found(1)?;
    let (t, f) = (use_t("deadlock"), &kit.f);
    let w = overview.impact_weights;
    let note = t.with(
        "impact-weights-note",
        "Impact weighs {{ranked}} games ×{{rw}}, {{unranked}} ×{{uw}} and {{brawl}} ×{{bw}}, each compared only with games of its kind.",
        &[
            ("ranked", &t.s("kind-ranked", "ranked")),
            ("unranked", &t.s("kind-unranked", "unranked")),
            ("brawl", &t.s("kind-brawl", "Street Brawl")),
            ("rw", &f.dec(w.ranked, 2)),
            ("uw", &f.dec(w.unranked, 2)),
            ("bw", &f.dec(w.brawl, 2)),
        ],
    );
    let count = t.with("members-count", "{{n}} on the stack", &[("n", &overview.members.len())]);
    let members = if overview.members.is_empty() {
        view! { <p class="dl-muted">{t.s("members-empty", "An admin adds the stack’s Steam accounts here.")}</p> }
            .into_any()
    } else {
        let cards = overview.members.into_iter().map(|member| card(&kit, member)).collect_view();
        view! { <ol class="dl-members">{cards}</ol> }.into_any()
    };
    let body = view! {
        <h1 class="dl-title dl-roster-page__title">{t.s("members-title", "The stack’s warriors")}</h1>
        <p class="dl-lede">
            <a href="/deadlock">{t.s("members-back", "Back to the stats")}</a>
        </p>
        <p class="dl-muted dl-impact-note">{note.into_owned()}</p>
        <section class="dl-section" aria-labelledby="dl-members">
            <h2 class="dl-h2" id="dl-members">
                {t.s("members-list", "Members")}
                <small>{count.into_owned()}</small>
            </h2>
            {members}
        </section>
    };
    page(&kit, address, body)
}

fn card(kit: &Kit, member: Member) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    let id = member.identity;
    let all = member.windows.all;
    let top = member.top_heroes.first().map(|top| top.hero_id);
    let art = top.and_then(|top| kit.assets.heroes.get(&top)?.card.clone());
    let portrait = match art {
        Some(art) => view! { <img src=art alt="" width="72" height="98" loading="lazy" decoding="async" /> }.into_any(),
        None => avatar(id.avatar.as_deref(), &id.name, "lg").into_any(),
    };
    let steam = id.persona_name.filter(|persona| !persona.is_empty() && *persona != id.name).map(|persona| {
        view! { <span>{t.with("player-steam-name", "Steam name {{name}}", &[("name", &persona)]).into_owned()}</span> }
    });
    let main = top.filter(|top| *top > 0).map(|top| {
        view! { <span>{t.with("roster-main", "Mostly {{hero}}", &[("hero", &kit.hero_name(top))]).into_owned()}</span> }
    });
    let record = if all.matches > 0 {
        t.with(
            "members-record",
            "{{w}}-{{l}} all time, {{pct}}",
            &[("w", &f.int(all.wins as f64)), ("l", &f.int(all.losses as f64)), ("pct", &f.pct(all.win_rate, 0))],
        )
        .into_owned()
    } else {
        t.s("card-never", "No games stored yet").to_owned()
    };
    view! {
        <li class="dl-member" id=format!("member-{}", id.account_id)>
            <div class="dl-member__head">
                <span class="dl-portrait dl-member__art" aria-hidden="true">{portrait}</span>
                <div class="dl-member__who">
                    <a class="dl-roster__name" href=format!("/deadlock/player/{}", id.account_id)>
                        {avatar(id.avatar.as_deref(), &id.name, "sm")}
                        {id.name.clone()}
                    </a>
                    {id.nickname.filter(|n| !n.is_empty()).map(|n| view! { <p class="dl-roster__callsign">{n}</p> })}
                    <div class="dl-roster__meta">
                        {kit.rank_badge(id.rank_badge)}
                        {steam}
                        {main}
                        <span>{record}</span>
                    </div>
                    {id.bio.filter(|b| !b.is_empty()).map(|b| view! { <p class="dl-profile__bio">{b}</p> })}
                </div>
            </div>
        </li>
    }
}
