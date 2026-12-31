//! /translate (`TranslatePage.tsx`): two stones side by side. The language being written is named in its own script as
//! large as the window holds; each row is the English line and, beside it, the reader's. `browser/translate.rs` sends.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::{door, signed_in};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href};
use crate::i18n::{LOCALES, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

/// Strings on a page (`PAGE` of `lib/delight/translate.server.ts`).
const STEP: usize = 30;

#[derive(Deserialize)]
struct Data {
    namespaces: Vec<Space>,
    page: Option<Strings>,
}

#[derive(Deserialize)]
struct Space {
    ns: String,
    missing: u32,
    weak: u32,
}

#[derive(Deserialize)]
struct Strings {
    total: usize,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    key: String,
    en: String,
    current: Option<String>,
    suggestions: Vec<Suggestion>,
}

#[derive(Deserialize)]
struct Suggestion {
    id: String,
    text: String,
    votes: i64,
    mine: bool,
    voted: bool,
}

struct Chosen {
    locale: &'static str,
    name: &'static str,
    ns: String,
    offset: usize,
}

fn chosen(address: &Address) -> Chosen {
    let asked = address.query("locale").unwrap_or_default();
    let (locale, name) = LOCALES.iter().skip(1).find(|(code, _)| *code == asked).copied().unwrap_or(LOCALES[1]);
    let ns: String = address.query("ns").unwrap_or_default().chars().take(64).collect();
    let offset = address.query("offset").and_then(|o| o.parse().ok()).unwrap_or(0).min(100_000);
    Chosen { locale, name, ns, offset }
}

impl Chosen {
    fn address(&self, path: &str, offset: usize) -> String {
        let offset = (offset > 0).then(|| offset.to_string());
        let ns = (!self.ns.is_empty()).then_some(self.ns.as_str());
        href(path, &[("locale", Some(self.locale)), ("ns", ns), ("offset", offset.as_deref())])
    }
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let c = chosen(address);
    vec![c.address("/api/translate", c.offset)]
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Data = answers.found(0)?;
    drawn(rows(&chosen(address), data.page))
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-delight");
    let c = chosen(address);
    let body = if !signed_in() {
        door(
            "/translate",
            t.s("tr-signed-out", "Sign in to help translate"),
            None,
            use_t("common").s("sign-in", "Sign in"),
        )
    } else if early() {
        view! { <Waiting count=4 class="tr-waiting" height="7rem"/> }.into_any()
    } else {
        let data: Data = answers.found(0)?;
        let spaces = data.namespaces;
        view! {
            <nav class="tr-tongues" aria-label=t.s("tr-locale", "Language")>
                {LOCALES
                    .iter()
                    .skip(1)
                    .map(|(code, name)| {
                        let to = href("/translate", &[("locale", Some(code))]);
                        view! {
                            <a href=localized(&to) lang=*code aria-current=(*code == c.locale).then_some("page")>
                                {*name}
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <label class="tr-pick">
                <span>{t.s("tr-ns", "Section")}</span>
                <select data-slot="select" data-section data-locale=c.locale>
                    <option value="">{t.s("tr-pick-ns", "Choose a section")}</option>
                    {spaces
                        .into_iter()
                        .map(|space| {
                            let words = t
                                .with(
                                    "tr-ns-count",
                                    "{{ns}} ({{missing}} missing, {{weak}} untranslated)",
                                    &[
                                        ("ns", &space.ns),
                                        ("missing", &space.missing.to_string()),
                                        ("weak", &space.weak.to_string()),
                                    ],
                                )
                                .into_owned();
                            let on = space.ns == c.ns;
                            view! { <option value=space.ns selected=on>{words}</option> }
                        })
                        .collect_view()}
                </select>
            </label>
            <div class="tr-list" data-list=c.address("/api/rs/translate", c.offset)>
                {rows(&c, data.page)}
            </div>
        }
        .into_any()
    };
    let head = Head {
        title: "Community translations | RMH Studios".to_owned(),
        description: "Help translate RMH Studios. Suggest wording for your language and vote on other suggestions."
            .to_owned(),
        path: "/translate".to_owned(),
        hidden: true,
        ..Head::default()
    };
    Some(drawn(view! {
        <div
            data-slot="site-main-column"
            class="tr-page w-full min-w-0 pb-dock"
            data-sent=t.s("tr-sent", "Suggestion saved")
            data-failed=t.s("tr-error", "Something went wrong")
        >
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="tr-head">
                <h1 class="tr-title">{t.s("tr-title", "Community translations")}</h1>
                <p>
                    {t.s(
                        "tr-desc",
                        "Missing or untranslated strings for your language. Suggest wording and vote; admins review accepted ones.",
                    )}
                </p>
                {signed_in()
                    .then(|| view! { <p class="tr-tongue" lang=c.locale aria-hidden="true">{c.name}</p> })}
            </header>
            {body}
        </div>
    })?
    .with_head(head))
}

fn rows(c: &Chosen, strings: Option<Strings>) -> AnyView {
    let t = use_t("f-delight");
    let Some(strings) = strings else {
        return view! { <p class="tr-none">{t.s("tr-choose", "Choose a section to start")}</p> }.into_any();
    };
    if strings.items.is_empty() {
        return view! { <p class="tr-none">{t.s("tr-done", "Nothing left here. Thank you!")}</p> }.into_any();
    }
    let total = strings.total;
    let locale = c.locale;
    let ns = c.ns.clone();
    let range = t
        .with(
            "tr-range",
            "{{from}}-{{to}} of {{total}}",
            &[
                ("from", &(c.offset + 1).to_string()),
                ("to", &(c.offset + STEP).min(total).to_string()),
                ("total", &total.to_string()),
            ],
        )
        .into_owned();
    let step = |to: Option<usize>, words: &'static str| match to {
        Some(at) => view! {
            <a
                data-slot="button"
                data-variant="ghost"
                class=Variant::Ghost.class(Size::Default)
                href=localized(&c.address("/translate", at))
            >
                {words}
            </a>
        }
        .into_any(),
        None => view! { <span class="tr-end" aria-disabled="true">{words}</span> }.into_any(),
    };
    let before = step((c.offset > 0).then(|| c.offset.saturating_sub(STEP)), t.s("tr-prev", "Previous"));
    let after = step((c.offset + STEP < total).then_some(c.offset + STEP), t.s("tr-next", "Next"));
    let input = t.s("tr-input", "Your translation");
    let items = strings
        .items
        .into_iter()
        .map(|item| {
            let mine = item.suggestions.iter().find(|s| s.mine).map(|s| s.text.clone());
            let label = match mine {
                Some(_) => t.s("tr-update", "Update"),
                None => t.s("tr-suggest", "Suggest"),
            };
            let others = item
                .suggestions
                .into_iter()
                .filter(|s| !s.mine)
                .map(|s| {
                    view! {
                        <div class="tr-other">
                            <span dir="auto" lang=locale>{s.text}</span>
                            <button
                                type="button"
                                data-slot="button"
                                class=format!("{} tr-vote", Variant::Default.class(Size::Sm))
                                aria-pressed=if s.voted { "true" } else { "false" }
                                data-vote=s.id
                            >
                                {icon(Icon::ThumbsUp, "size-4")}
                                {s.votes}
                            </button>
                        </div>
                    }
                })
                .collect_view();
            let current = item.current.map(|text| {
                view! {
                    <p class="tr-now" dir="auto">
                        {t.with("tr-current", "Currently: {{text}}", &[("text", &text)]).into_owned()}
                    </p>
                }
            });
            view! {
                <li>
                    <div class="tr-en">
                        <p class="tr-key" dir="ltr">{item.key.clone()}</p>
                        <p lang="en" dir="ltr">{item.en}</p>
                    </div>
                    <div class="tr-yours">
                        {current}
                        {others}
                        <form data-key=item.key data-ns=ns.clone() data-locale=locale data-mine=mine.clone()>
                            <input
                                data-slot="input"
                                name="text"
                                maxlength="1000"
                                dir="auto"
                                lang=locale
                                value=mine.clone().unwrap_or_default()
                                aria-label=input
                                placeholder=input
                            />
                            <button
                                type="submit"
                                data-slot="button"
                                class=Variant::Default.class(Size::Default)
                                disabled
                            >
                                {label}
                            </button>
                        </form>
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <ul>{items}</ul>
        <nav class="tr-steps">{before} <span>{range}</span> {after}</nav>
    }
    .into_any()
}
