//! A site admin's forms on the jam pages (`components/competitive/{JamsList,JamEditDialog,JamShortlistDialog,
//! JamThemeFormFields}.tsx`). They wait in templates, which `browser/jams.rs` opens in a dialog; the server has already
//! said what is locked and why.

use leptos::prelude::*;

use crate::calc::jam::{Rule, Rules, theme_key};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};

fn act(variant: Variant, act: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <button type="button" data-slot="button" data-variant=variant.name() data-size=Size::Sm.name()
            class=variant.class(Size::Sm) data-act=act>
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

fn footer(cancel: &'static str, save: &'static str, off: bool) -> impl IntoView {
    view! {
        <p class="ar-acts">
            {act(Variant::Default, "cancel", cancel)}
            <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                class=Variant::Primary.class(Size::Default) disabled=off>
                <span data-slot="button-label" class="contents">{save}</span>
            </button>
        </p>
    }
}

fn head(title: &'static str, text: Option<&'static str>) -> impl IntoView {
    view! {
        <div class="ar-dialog-head">
            <h2 data-dialog-title class="t-heading">{title}</h2>
            {text.map(|text| view! { <p data-dialog-description class="ar-note">{text}</p> })}
        </div>
    }
}

/// One theme of a shortlist, with its ways up, down and out.
fn theme_row(value: String, n: usize) -> impl IntoView {
    let t = use_t("jam-themes");
    let named = t.s("form-candidate", "Theme {{n}}");
    let way = |act: &'static str, glyph: Icon, label: &'static str| {
        view! {
            <button type="button" class="ar-x" data-act=act aria-label=label>{icon(glyph, "size-4")}</button>
        }
    };
    view! {
        <li class="ar-theme-row">
            <input data-slot="input" class="ar-field ar-field--grow" name="theme" dir="auto" maxlength="120" value=value
                data-label=named aria-label=named.replace("{{n}}", &n.to_string()) />
            {way("theme-up", Icon::ArrowUp, t.s("form-up", "Move up"))}
            {way("theme-down", Icon::ArrowDown, t.s("form-down", "Move down"))}
            {way("theme-drop", Icon::X, t.s("form-remove", "Remove theme"))}
        </li>
    }
}

fn themes(texts: Vec<String>) -> impl IntoView {
    let t = use_t("jam-themes");
    let rows = texts.into_iter().enumerate().map(|(i, text)| theme_row(text, i + 1)).collect_view();
    view! {
        <ul data-themes>{rows}</ul>
        <p>
            <button type="button" data-slot="button" data-variant="default" data-size="sm"
                class=Variant::Default.class(Size::Sm) data-act="theme-add">
                <span data-slot="button-label" class="contents">{icon(Icon::Plus, "size-4")}{t.s("form-add", "Add a theme")}</span>
            </button>
        </p>
    }
}

fn input(name: &'static str, label: &'static str, kind: &'static str, required: bool) -> impl IntoView {
    view! {
        <label class="ar-label">
            <span>{label}</span>
            <input data-slot="input" class="ar-field" name=name type=kind required=required dir="auto" />
        </label>
    }
}

/// "New jam", and the form it opens.
pub(super) fn create() -> impl IntoView {
    let t = use_t("f-competitive");
    let v = use_t("jam-themes");
    let hint = v
        .with("form-hint", "Offer {{min}} to {{max}} themes. The first one wins a tie.", &[("min", &3), ("max", &12)])
        .into_owned();
    view! {
        <p>{act(Variant::Default, "new-jam", t.s("jam-new", "New jam"))}</p>
        <template class="ar-tpl-jam">
            <form class="ar-dialog" data-form="new-jam">
                {head(t.s("jam-new", "New jam"), None)}
                {input("title", t.s("jam-f-title", "Title"), "text", true)}
                <div data-plain-theme>{input("theme", t.s("jam-f-theme", "Secret theme (revealed at start)"), "text", true)}</div>
                {input("description", t.s("jam-f-desc", "Description"), "text", true)}
                {input("startsAt", t.s("jam-f-start", "Starts"), "datetime-local", true)}
                {input("submitEndsAt", t.s("jam-f-submit", "Submissions close"), "datetime-local", true)}
                {input("ratingEndsAt", t.s("jam-f-rating", "Rating closes"), "datetime-local", true)}
                <label class="ar-check">
                    <input type="checkbox" role="switch" name="voting" />
                    {v.s("form-switch", "Let members vote on the theme")}
                </label>
                <div class="ar-dialog" data-voting hidden>
                    <p class="ar-note">{hint}</p>
                    {themes(vec![String::new(); 3])}
                    {input("themeOpensAt", v.s("form-opens", "Voting opens (blank is now)"), "datetime-local", false)}
                </div>
                {footer(use_t("c-ui").s("cancel", "Cancel"), t.s("jam-create", "Create jam"), false)}
            </form>
        </template>
    }
}

/// What the edit dialog is filled from. The times are ISO strings, which the browser writes into the reader's zone.
pub(super) struct Editable {
    pub title: String,
    pub description: String,
    pub theme: Option<String>,
    pub starts_at: String,
    pub submit_ends_at: String,
    pub rating_ends_at: String,
    pub voting: bool,
    pub vote_opens_at: Option<String>,
}

fn note(rule: Rule) -> Option<AnyView> {
    let t = use_t("jam-editing");
    let words = match rule {
        Rule::Free => return None,
        Rule::Later => t.s("later-only", "Can only move later"),
        Rule::Locked(why) => match why {
            "voting-theme" => t.s("lock-voting-theme", "Locked: the members choose this by vote"),
            "vote-opened" => t.s("lock-vote-opened", "Locked: voting has already opened"),
            "no-vote" => t.s("lock-no-vote", "Locked: this jam has no theme vote"),
            "ended" => t.s("lock-ended", "Locked: the jam has ended"),
            _ => t.s("lock-started", "Locked: the jam has started"),
        },
    };
    Some(view! { <span class="ar-note">{words}</span> }.into_any())
}

fn locked(rule: Rule) -> bool {
    matches!(rule, Rule::Locked(_))
}

fn date(name: &'static str, label: &'static str, iso: Option<String>, rule: Rule) -> impl IntoView {
    view! {
        <label class="ar-label">
            <span>{label}</span>
            <input data-slot="input" class="ar-field" type="datetime-local" name=name data-iso=iso disabled=locked(rule)
                data-later=(rule == Rule::Later).then_some("") />
            {note(rule)}
        </label>
    }
}

pub(super) fn edit(jam: Editable, rules: Rules) -> impl IntoView {
    let t = use_t("jam-editing");
    let lede = if rules.nothing() {
        t.s("desc-ended", "This jam has ended, so nothing can change.")
    } else {
        t.s("desc", "Before the start everything can change. After it, only the description and later deadlines.")
    };
    let theme = (!jam.voting || locked(rules.theme)).then(|| {
        let off = locked(rules.theme);
        view! {
            <label class="ar-label">
                <span>{t.s("f-theme", "Secret theme")}</span>
                <input data-slot="input" class="ar-field" name="theme" dir="auto" maxlength="120" disabled=off
                    value=off.then(|| jam.theme.clone().unwrap_or_default())
                    placeholder=(!off).then(|| t.s("f-theme-keep", "Leave blank to keep the current theme")) />
                {note(rules.theme)}
            </label>
        }
    });
    view! {
        <template class="ar-tpl-edit">
            <form class="ar-dialog" data-form="edit-jam" novalidate>
                {head(t.s("title", "Edit jam"), Some(lede))}
                <label class="ar-label">
                    <span>{t.s("f-title", "Title")}</span>
                    <input data-slot="input" class="ar-field" name="title" dir="auto" minlength="3" maxlength="100"
                        value=jam.title disabled=locked(rules.title) />
                    {note(rules.title)}
                </label>
                <label class="ar-label">
                    <span>{t.s("f-description", "Description")}</span>
                    <textarea data-slot="textarea" class="ar-field" name="description" dir="auto" maxlength="1000" rows="4"
                        disabled=locked(rules.description)>{jam.description}</textarea>
                    {note(rules.description)}
                </label>
                {theme}
                {date("startsAt", t.s("f-starts", "Starts"), Some(jam.starts_at), rules.starts_at)}
                {date("submitEndsAt", t.s("f-submit-ends", "Submissions close"), Some(jam.submit_ends_at), rules.submit_ends_at)}
                {date("ratingEndsAt", t.s("f-rating-ends", "Rating closes"), Some(jam.rating_ends_at), rules.rating_ends_at)}
                {jam.voting.then(|| date("themeVoteOpensAt", t.s("f-vote-opens", "Voting opens"), jam.vote_opens_at, rules.vote_opens_at))}
                {footer(t.s("cancel", "Cancel"), t.s("save", "Save changes"), rules.nothing())}
            </form>
        </template>
    }
}

/// One suggestion, however many members made it.
pub(super) struct Group {
    pub text: String,
    pub count: i64,
    pub who: String,
    pub listed: bool,
}

pub(super) fn shortlist(mut candidates: Vec<String>, suggested: Vec<Group>) -> impl IntoView {
    let t = use_t("jam-editing");
    let s = use_t("jam-suggestions");
    let keys: Vec<String> = candidates.iter().map(|c| theme_key(c)).collect();
    while candidates.len() < 3 {
        candidates.push(String::new());
    }
    let any = !suggested.is_empty();
    let rows = suggested
        .into_iter()
        .map(|g| {
            let listed = g.listed || keys.contains(&theme_key(&g.text));
            let count = s.count("suggestion-count", "{{count}} member", "{{count}} members", g.count.max(0) as usize);
            let line = [count.replace("{{count}}", &g.count.to_string()), ": ".to_owned()].concat();
            let label = if listed {
                s.s("on-shortlist", "On the shortlist")
            } else {
                s.s("add-to-shortlist", "Add to shortlist")
            };
            view! {
                <li class="ar-row">
                    <span class="ar-who">
                        <span dir="auto">{g.text.clone()}</span>
                        <span class="ar-note">{line}<bdi>{g.who}</bdi></span>
                    </span>
                    <button type="button" data-slot="button" data-variant="default" data-size="sm"
                        class=Variant::Default.class(Size::Sm) data-act="theme-suggested" data-text=g.text disabled=listed>
                        <span data-slot="button-label" class="contents">{label}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <template class="ar-tpl-shortlist">
            <form class="ar-dialog" data-form="shortlist" novalidate>
                {head(t.s("shortlist-title", "Edit shortlist"), Some(t.s("shortlist-desc", "The shortlist locks when the first member votes. The first theme wins a tie.")))}
                {themes(candidates)}
                <p class="ar-note" role="alert" data-problem hidden></p>
                {any.then(|| view! {
                    <h3 class="ar-h">{s.s("suggestions-title", "Member suggestions")}</h3>
                    <ul>{rows}</ul>
                })}
                {footer(t.s("cancel", "Cancel"), t.s("shortlist-save", "Save shortlist"), false)}
            </form>
        </template>
    }
}
