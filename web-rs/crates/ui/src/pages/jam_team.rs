//! The team on a jam entry, as the one looking is to it (`components/competitive/JamTeamPanel.tsx`), and the way into
//! the team's feedback (`JamFeedbackList.tsx`). Both change things through `browser/jams.rs`.

use leptos::prelude::*;
use serde::Deserialize;

use crate::avatar::UserAvatar;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

/// `MAX_TEAMMATES`.
const MOST: usize = 3;

#[derive(Deserialize, Clone)]
pub(super) struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    status: String,
}

fn button(variant: Variant, act: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <button type="button" data-slot="button" data-variant=variant.name() data-size=Size::Sm.name()
            class=variant.class(Size::Sm) data-act=act>
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

fn row(m: &Member, open: bool) -> impl IntoView + use<> {
    let t = use_t("jam-teams");
    let given = m.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let name = given
        .map(str::to_owned)
        .or_else(|| m.handle.as_ref().map(|h| ["@", h].concat()))
        .unwrap_or_else(|| t.s("someone", "A member").to_owned());
    let status =
        if m.status == "accepted" { t.s("status-accepted", "Teammate") } else { t.s("status-invited", "Invited") };
    let remove = t.with("remove-aria", "Remove {{name}} from the team", &[("name", &name)]).into_owned();
    view! {
        <li class="ar-row" data-member=m.id.clone() data-name=name.clone()>
            <UserAvatar src=m.image.clone() size=24 fallback_name=name.clone() initials=true />
            <span class="ar-who">
                <span dir="auto">{name.clone()}</span>
                <span class="ar-note">{status}</span>
            </span>
            {open.then(|| view! {
                <button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                    class=Variant::Ghost.class(Size::Sm) data-act="team-remove" aria-label=remove>
                    <span data-slot="button-label" class="contents">{t.s("remove", "Remove")}</span>
                </button>
            })}
        </li>
    }
}

fn owner(entry: &str, open: bool, team: Option<&[Member]>) -> impl IntoView + use<> {
    let t = use_t("jam-teams");
    let used = team.map(|m| t.with("used", "{{used}} of {{max}}", &[("used", &m.len()), ("max", &MOST)]).into_owned());
    let body = match team {
        None => {
            view! { <p class="ar-note" role="alert">{t.s("load-error", "Could not load the team.")}</p> }.into_any()
        }
        Some(members) => {
            let empty = members.is_empty().then(|| view! {
                <p class="ar-note">{t.s("empty", "No teammates yet. Teammates are credited on this entry and cannot rate it.")}</p>
            });
            let rows = members.iter().map(|m| row(m, open)).collect_view();
            let foot = if !open {
                view! { <p class="ar-note">{t.s("frozen", "Submissions are closed, so the team is fixed.")}</p> }
                    .into_any()
            } else if members.len() < MOST {
                let field = ["ar-inv-", entry].concat();
                let list = ["ar-inv-list-", entry].concat();
                view! {
                    <div class="ar-label">
                        <label for=field.clone()>{t.s("invite-label", "Add a teammate")}</label>
                        <input id=field data-slot="input" class="ar-field" name="invite" role="combobox" type="text"
                            aria-expanded="false" aria-controls=list.clone() aria-autocomplete="list" autocomplete="off"
                            placeholder=t.s("invite-placeholder", "Search by name or handle") />
                        <ul id=list class="ar-found" role="listbox" aria-label=t.s("results", "Matching members") hidden></ul>
                    </div>
                }
                .into_any()
            } else {
                let full = t
                    .with("full", "That is the most teammates a team can have ({{max}}).", &[("max", &MOST)])
                    .into_owned();
                view! { <p class="ar-note">{full}</p> }.into_any()
            };
            view! { {empty}<ul>{rows}</ul>{foot} }.into_any()
        }
    };
    view! {
        <p class="ar-bar">
            <strong class="ar-h">{t.s("heading", "Team")}</strong>
            {used.map(|u| view! { <span class="ar-note">{u}</span> })}
        </p>
        {body}
    }
}

/// `state` is what the viewer is to the entry; `open` whether submissions still are.
pub(super) fn panel(entry: &str, state: &str, open: bool, team: Option<&[Member]>) -> Option<AnyView> {
    let t = use_t("jam-teams");
    let inner = match state {
        "owner" => owner(entry, open, team).into_any(),
        "teammate" => view! {
            <p class="ar-bar">
                <span class="ar-note">{t.s("teammate-body", "You are on this team.")}</span>
                {open.then(|| button(Variant::Default, "team-leave", t.s("leave", "Leave team")))}
            </p>
        }
        .into_any(),
        "invited" if open => view! {
            <p>{t.s("invited-body", "You were added to this entry as a teammate.")}</p>
            <p class="ar-note">{t.s("accept-rating-note", "Accepting removes any rating you gave this entry, and you cannot rate it again.")}</p>
            <p class="ar-acts">
                {button(Variant::Primary, "team-accept", t.s("accept", "Accept"))}
                {button(Variant::Default, "team-decline", t.s("decline", "Decline"))}
            </p>
        }
        .into_any(),
        _ => return None,
    };
    Some(
        view! {
            <section class="ar-team" data-team=entry.to_owned() aria-label=t.s("heading", "Team")>{inner}</section>
        }
        .into_any(),
    )
}

/// "Feedback (n)", which the browser opens into the written words.
pub(super) fn feedback_button(entry: &str, count: i64) -> impl IntoView + use<> {
    let t = use_t("jam-feedback");
    let label = t
        .count("open", "Feedback ({{count}})", "Feedback ({{count}})", count.max(0) as usize)
        .replace("{{count}}", &count.to_string());
    view! {
        <p>
            <button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                class=Variant::Ghost.class(Size::Sm) data-act="feedback" data-entry=entry.to_owned()
                aria-haspopup="dialog">
                <span data-slot="button-label" class="contents">{label}</span>
            </button>
        </p>
    }
}
