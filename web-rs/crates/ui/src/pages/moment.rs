//! A shared moment (`/moments/:id`, `app/routes/_site/moments.$id.tsx`): the number somebody is proud of, as large as
//! the page holds it, and the card that goes out with its link.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::ButtonLink;

#[derive(Deserialize)]
struct Said {
    moment: Moment,
}

#[derive(Deserialize)]
struct Moment {
    kind: String,
    payload: Payload,
    user: Who,
}

#[derive(Deserialize)]
struct Payload {
    value: String,
    #[serde(default)]
    subtitle: Option<String>,
}

#[derive(Deserialize)]
struct Who {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    handle: Option<String>,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/moments/", &segment(address.param("id"))].concat()]
}

/// `KIND_LABELS`: English in React too.
fn label(kind: &str) -> &'static str {
    match kind {
        "achievement" => "Achievement unlocked",
        "rank" => "Rank up",
        "streak" => "Streak milestone",
        "pass_tier" => "Battle pass",
        "arcade" => "Arcade clear",
        "wrapped_stat" => "RMH Wrapped",
        "market" => "Marketplace",
        _ => "Milestone",
    }
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let said: Said = answers.found(0)?;
    let id = segment(address.param("id"));
    let head = head(&id, &said.moment);
    drawn(view(&id, said.moment)).map(|page| page.with_head(head))
}

fn head(id: &str, m: &Moment) -> Head {
    let handle = filled(&m.user.handle).map(|h| format!("@{h}"));
    let who = filled(&m.user.name).map(str::to_owned).or(handle).unwrap_or_else(|| "Someone".to_owned());
    let label = label(&m.kind);
    let subtitle = filled(&m.payload.subtitle).map(|s| format!(" · {s}")).unwrap_or_default();
    Head {
        title: format!("{who} — {} | RMH Studios", m.payload.value),
        description: format!("{label} on RMH Studios{subtitle}"),
        path: ["/moments/", id].concat(),
        image: Some(Image {
            url: ["/api/og/moment/", id].concat(),
            size: Some((1200, 630)),
            alt: Some(format!("{label}: {}", m.payload.value)),
        }),
        ..Head::default()
    }
}

fn view(id: &str, m: Moment) -> impl IntoView + use<> {
    let t = use_t("site");
    let handle = filled(&m.user.handle).map(str::to_owned);
    let name = filled(&m.user.name).map(str::to_owned);
    let who = name
        .clone()
        .or_else(|| handle.as_ref().map(|h| format!("@{h}")))
        .unwrap_or_else(|| t.s("moment-a-member", "A member").to_owned());
    let byline = match (&handle, &name) {
        (Some(handle), Some(_)) => format!("{who} · @{handle}"),
        _ => who.clone(),
    };
    let value = m.payload.value.clone();
    // The number is as large as fits on one line, and wraps when it is a sentence.
    let style = format!("--mo-n:{}", value.chars().count().clamp(3, 16));
    let subtitle = filled(&m.payload.subtitle).map(str::to_owned);
    let profile = handle.map(|handle| {
        view! { <ButtonLink to=["/u/", &segment(&handle)].concat()>{t.s("moment-view-profile", "View profile")}</ButtonLink> }
    });
    view! {
        <div data-slot="site-main-column" class="mo-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="mo-head">
                <p class="mo-kind">{label(&m.kind)}<span class="mo-by">{byline}</span></p>
                <h1 class="mo-value" style=style><bdi>{value.clone()}</bdi></h1>
                {subtitle.map(|s| view! { <p class="mo-sub" dir="auto">{s}</p> })}
                <div class="mo-acts">
                    {profile}
                    <ButtonLink to="/">{t.s("moment-explore", "Explore RMH Studios")}</ButtonLink>
                </div>
            </header>
            <img
                class="mo-card"
                src=localized(&["/api/og/moment/", id].concat())
                alt=format!("{who}: {value}")
                width="1200"
                height="630"
            />
        </div>
    }
}
