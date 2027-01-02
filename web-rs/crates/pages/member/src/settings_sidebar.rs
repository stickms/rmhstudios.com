//! /settings/layout (`components/site/SidebarEditMode.tsx`): the desktop sidebar, arranged. The rows are the state:
//! `browser/arrange.rs` moves them and saves what they say.

use leptos::prelude::*;

use super::settings::{self, module};
use super::settings_acts::gaps;
use super::{Answers, Drawn};
use crate::address::Address;
use crate::calc::arrange::{Row, always, rows};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::nav::{Access, PLACES, Place, TOOLBOX, is_risk_surface, sidebar_segments};
use crate::viewer::{SidebarPref, use_viewer};

/// The list as `pref` arranges it.
fn list(pref: &SidebarPref) -> Vec<Row> {
    let groups: Vec<(String, Vec<&str>)> = sidebar_segments(pref)
        .into_iter()
        .map(|group| (group.name, group.places.into_iter().map(|p| p.id).collect()))
        .collect();
    let all: Vec<&str> = places().map(|p| p.id).collect();
    rows(&groups, &all)
}

/// The list nobody has arranged.
fn default_list() -> Vec<Row> {
    list(&SidebarPref::default())
}

fn places() -> impl Iterator<Item = &'static Place> {
    PLACES.iter().filter(|p| p.access != Access::Admins).chain([&TOOLBOX])
}

fn group_row(id: String, name: String) -> impl IntoView {
    let t = use_t("c-layout");
    view! {
        <li class="desk-move desk-move--group" data-row=["g:", &id].concat()>
            <button type="button" class="desk-grip" data-grip="" data-label=gaps(t.s("sidebar-grip", "Move {{name}}")) aria-describedby="desk-arrange-hint">
                {icon(Icon::GripVertical, "")}
            </button>
            <input
                class="desk-input desk-input--plain desk-move__name"
                value=name
                maxlength="32"
                data-group-name=""
                data-label=gaps(t.s("sidebar-group-name", "Name of {{group}}"))
                data-placeholder=gaps(t.s("sidebar-group-untitled", "Group {{n}}"))
                autocomplete="off"
                dir="auto"
            />
            <button
                type="button"
                class="desk-grip"
                data-ungroup=""
                data-label=gaps(t.s("sidebar-group-remove", "Remove {{group}} (its places move to the group beside it)"))
            >
                {icon(Icon::Trash2, "")}
            </button>
            <span class="desk-move__empty">{t.s("sidebar-group-empty-drag", "No places yet. Drag one here.")}</span>
        </li>
    }
}

fn place_row(place: &'static Place, risky: bool) -> impl IntoView {
    let feed = use_t("feed");
    let t = use_t("c-layout");
    let name = place.sidebar_word(feed);
    view! {
        <li class="desk-move" data-row=["p:", place.id].concat() data-name=name hidden=risky>
            <button
                type="button"
                class="desk-grip"
                data-grip=""
                aria-label=t.with("sidebar-grip", "Move {{name}}", &[("name", &name)]).into_owned()
                aria-describedby="desk-arrange-hint"
            >
                {icon(Icon::GripVertical, "")}
            </button>
            {icon(place.icon, "desk-move__icon")}
            <span class="desk-move__word">{name}</span>
            {(!always(place.id))
                .then(|| {
                    view! {
                        <button type="button" class="desk-move__pin" data-pin="" aria-label=[t.s("pin", "Pin"), " ", name].concat()>
                            {t.s("pin", "Pin")}
                        </button>
                        <button
                            type="button"
                            class="desk-move__unpin"
                            data-unpin=""
                            aria-label=t.with("unpin", "Unpin {{name}}", &[("name", &name)]).into_owned()
                        >
                            {t.s("unpin-word", "Unpin")}
                        </button>
                    }
                })}
        </li>
    }
}

fn editor() -> impl IntoView {
    let t = use_t("c-layout");
    let (pref, member, risk_hidden) = use_viewer().with_value(|v| {
        let pref = v.layout.as_ref().map(|l| l.sidebar.clone()).unwrap_or_default();
        (pref, v.user.is_some(), v.risk_hidden)
    });
    let order = serde_json::to_string(&pref.order).unwrap_or_default();
    let drawn = list(&pref)
        .into_iter()
        .map(|row| match row {
            Row::Group { id, name } => group_row(id, name).into_any(),
            Row::Off => view! {
                <li class="desk-move desk-move--off" data-row="off">
                    <h3 class="desk-sub">{t.s("sidebar-out-heading", "Not in the sidebar")}</h3>
                    <span class="desk-move__empty">
                        {t.s("sidebar-out-empty", "Everything is in the sidebar. Drag a place here to take it out.")}
                    </span>
                </li>
            }
            .into_any(),
            Row::Place(id) => match places().find(|p| p.id == id) {
                Some(place) => place_row(place, risk_hidden && is_risk_surface(place.href)).into_any(),
                None => ().into_any(),
            },
        })
        .collect_view();
    let body = view! {
        <p class="desk-note" id="desk-arrange-hint">
            {t.s(
                "sidebar-arrange-hint",
                "Drag any row to move it. A place can go into another group or below the line to leave the sidebar, and a group moves with its places. With the keyboard, focus a grip and use the up and down arrow keys.",
            )}
        </p>
        <p class="desk-note">{t.s("sidebar-wide-only", "Used on wide screens only.")}</p>
        <div
            data-arrange=""
            data-member=member.then_some("")
            data-order=order
            data-default={default_list().iter().map(Row::key).collect::<Vec<_>>().join(" ")}
            data-saved=t.s("sidebar-saved", "Saved.")
            data-kept=t.s("sidebar-kept", "Saved on this device.")
            data-failed=t.s("sidebar-save-failed", "Could not save your sidebar, so it was put back.")
            data-said-group=gaps(t.s("sidebar-said-group", "{{group}} is group {{n}}."))
            data-said-out=gaps(t.s("sidebar-said-out", "{{name}} is out of the sidebar."))
            data-said-place=gaps(t.s("sidebar-said-place", "{{name}} is in {{group}}, place {{n}}."))
        >
            <p class="desk-row__said desk-row__said--lead" role="status" data-said=""></p>
            <ul class="desk-arrange">{drawn}</ul>
            <template data-group-row="">{group_row(String::new(), String::new())}</template>
            <p class="desk-add">
                <button type="button" class=crate::ui::button::DEFAULT data-group-add="">
                    {t.s("sidebar-group-add", "Add a group")}
                </button>
                <button type="button" class=crate::ui::button::GHOST_SM data-arrange-reset="">
                    {t.s("reset", "Reset to default")}
                </button>
            </p>
        </div>
    };
    module("arrange", use_t("feed").s("settings-nav-layout", "Sidebar"), body)
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let title = use_t("feed").s("settings-nav-layout", "Sidebar");
    let body = view! {
        {settings::said()}
        {editor()}
    };
    settings::private("/settings/layout", settings::page("layout", title, body))
}
