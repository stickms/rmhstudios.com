//! "Where applying early matters" and "Essay overlap": closed disclosures under a list or the tracker, which ask only
//! when opened (`RollingSection.tsx`, `OverlapSection.tsx` and their views).

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::islands::menu::{AnchoredMenu, MenuState};

use super::rules;
use super::widgets::{Changed, Loading};
use crate::query::{Query, use_query};
use crate::ui::labels;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rolling {
    source: String,
    entries: Vec<RollingEntry>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RollingEntry {
    slug: String,
    school_name: String,
    degree: String,
    program: String,
    kind: String,
    evidence: Option<String>,
    url: Option<String>,
    checked_on: Option<String>,
    submitted: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overlap {
    groups: Vec<Group>,
    without_prompts: Vec<Named>,
    school_count: usize,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    theme: String,
    schools: usize,
    shortest_words: Option<u32>,
    entries: Vec<Prompt>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prompt {
    slug: String,
    school_name: String,
    program: String,
    text: String,
    limit: Option<Limit>,
    optional: bool,
    basis: String,
}

#[derive(Clone, Deserialize)]
struct Limit {
    kind: String,
    value: u32,
}

/// `?source=tracker`, or one list's.
fn query_of(list: Option<&str>) -> String {
    match list {
        Some(list) => format!("source=list&list={list}"),
        None => "source=tracker".to_owned(),
    }
}

/// The school's Secondaries tab for this program.
fn school_link(slug: &str, program: &str, name: String) -> impl IntoView + use<> {
    let program = if program == "PHD" { "&program=PHD" } else { "" };
    view! {
        <a href=format!("/med/{slug}?tab=secondaries{program}") class="medapp-link">
            {name}
        </a>
    }
}

/// The disclosure both are: the answer is asked for once it is open, and again after a change.
#[component]
fn Disclosure<T: Send + Sync + 'static>(
    title: &'static str,
    intro: &'static str,
    failed: &'static str,
    path: String,
    body: fn(std::sync::Arc<T>) -> AnyView,
) -> impl IntoView
where
    T: serde::de::DeserializeOwned,
{
    let open = RwSignal::new(false);
    let changed = use_context::<Changed>().map(|c| c.0);
    let wanted = RwSignal::new(false);
    Effect::new(move || {
        if open.get() {
            wanted.set(true);
        }
    });
    let query: Query<T> = use_query(move || wanted.get().then(|| path.clone()));
    // A change while it is shut is asked for when it opens.
    let seen = StoredValue::new(changed.map_or(0, |c| c.get_untracked()));
    Effect::new(move || {
        let version = changed.map_or(0, |c| c.get());
        if open.get() && seen.get_value() != version {
            seen.set_value(version);
            if query.data.with_untracked(Option::is_some) {
                query.refetch();
            }
        }
    });
    view! {
        <details
            class="medapp-disclosure"
            on:toggle=move |e| {
                let details: leptos::web_sys::Element = event_target(&e);
                open.set(details.has_attribute("open"));
            }
        >
            <summary>{title}</summary>
            <Show when=move || open.get()>
                <div class="medapp-disclosure__body">
                    <p class="medapp-meta">{intro}</p>
                    {move || {
                        if query.error.with(Option::is_some) {
                            return view! {
                                <p class="medapp-meta">
                                    {failed} " "
                                    <button
                                        type="button"
                                        class="medapp-btn medapp-btn--tertiary"
                                        on:click=move |_| query.refetch()
                                    >
                                        {use_t("medschools").s("retry", "Try again")}
                                    </button>
                                </p>
                            }
                                .into_any();
                        }
                        match query.data.get() {
                            Some(data) => view! { <div class="medapp-swap">{body(data)}</div> }.into_any(),
                            None => view! { <Loading /> }.into_any(),
                        }
                    }}
                </div>
            </Show>
        </details>
    }
}

#[component]
pub fn RollingSection(#[prop(optional, into)] list: Option<String>) -> impl IntoView {
    let t = use_t("medschools");
    let path = format!("/api/medschools/me/rolling?{}", query_of(list.as_deref()));
    view! {
        <Disclosure
            title=t.s("rolling-title", "Where applying early matters")
            intro=t.s(
                "rolling-intro",
                "What each school’s own admissions page says about rolling decisions. At a school with rolling admissions, seats can fill as the cycle goes on.",
            )
            failed=t.s("rolling-load-failed", "Could not load this.")
            path=path
            body=rolling_view
        />
    }
}

fn rolling_view(data: std::sync::Arc<Rolling>) -> AnyView {
    let t = use_t("medschools");
    if data.entries.is_empty() {
        return view! {
            <p class="medapp-meta">
                {t.s("rolling-empty", "Add schools to see what each one says about rolling decisions.")}
            </p>
        }
        .into_any();
    }
    let tracker = data.source == "tracker";
    view! {
        <ul class="medapp-list">
            {data.entries.iter().cloned().map(|e| rolling_row(e, tracker)).collect_view()}
        </ul>
    }
    .into_any()
}

fn rolling_row(e: RollingEntry, tracker: bool) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let program = labels::program(&e.program, Some(&e.degree));
    let says = match e.kind.as_str() {
        "rolling" => {
            t.s("rolling-says-rolling", "Rolling: the school says offers are made on a rolling basis.").to_owned()
        }
        "set-dates" => {
            t.s("rolling-says-set-dates", "Set dates: the school says decisions are made on set dates.").to_owned()
        }
        _ if e.program == "PHD" => t
            .with(
                "rolling-says-unknown-program",
                "The school’s {{program}} page does not say.",
                &[("program", &program)],
            )
            .into_owned(),
        _ => t.s("rolling-says-unknown", "The school’s page does not say.").to_owned(),
    };
    let source = match (&e.url, &e.checked_on) {
        (Some(url), Some(checked)) => {
            let day = rules::day_words(checked, true);
            let quote = e.evidence.clone();
            Some(view! {
                <SourceRef
                    name=t
                        .with("admissions-source-name", "{{school}} admissions page", &[("school", &e.school_name)])
                        .into_owned()
                    detail=t.with("source-checked", "Checked {{date}}", &[("date", &day)]).into_owned()
                    href=fragment_url(url, quote.as_deref())
                    quote=quote
                    attribution=t
                        .with(
                            "admissions-source",
                            "Source: {{school}} admissions page, checked {{date}}",
                            &[("school", &e.school_name), ("date", &day)],
                        )
                        .into_owned()
                />
            })
        }
        _ => None,
    };
    let quoted = e
        .evidence
        .as_ref()
        .filter(|text| !text.is_empty())
        .map(|text| t.with("admissions-quote", "“{{text}}”", &[("text", text)]).into_owned());
    view! {
        <li class="flex flex-col gap-1">
            <div class="medapp-srcrow">
                <p class="medapp-text break-words">
                    <span class="font-medium">{school_link(&e.slug, &e.program, e.school_name.clone())}</span>
                    " · "
                    {program}
                </p>
                {source}
            </div>
            <p class="medapp-text">{says}</p>
            {quoted.map(|q| view! { <p class="medapp-meta break-words">{q}</p> })}
            {(tracker && e.submitted == Some(false))
                .then(|| view! { <p class="medapp-meta">{t.s("rolling-not-started", "No step recorded here yet.")}</p> })}
        </li>
    }
}

/// One text-fragment term (`encodeFragmentTerm`).
fn term(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `url#:~:text=…` for a quote on that page (`textFragmentUrl`).
fn fragment_url(url: &str, quote: Option<&str>) -> String {
    let spaced = quote.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let text = spaced.trim_start_matches(['"', '\'', '“', '‘']).trim_end_matches(['"', '\'', '”', '’']).trim();
    if text.is_empty() {
        return url.to_owned();
    }
    let words: Vec<&str> = text.split(' ').collect();
    let directive = if words.len() <= 9 {
        term(text)
    } else {
        format!("{},{}", term(&words[..4].join(" ")), term(&words[words.len() - 4..].join(" ")))
    };
    format!("{}#:~:text={directive}", url.split('#').next().unwrap_or(url))
}

/// Where a sentence comes from (`SourceRef.tsx`): one icon; a press opens the source, with its link. The full line is
/// always in the HTML.
#[component]
fn SourceRef(name: String, detail: String, quote: Option<String>, href: String, attribution: String) -> impl IntoView {
    let t = use_t("medschools");
    let menu = MenuState::new();
    let label = t.with("source-ref-label", "Source: {{name}}", &[("name", &name)]).into_owned();
    let open_label =
        t.with("source-ref-open-label", "Source: {{name}}, opens in a new tab", &[("name", &name)]).into_owned();
    let described = StoredValue::new(format!("med-source-{}", term(&href)));
    let held = StoredValue::new((name, detail, quote, href.clone(), open_label));
    view! {
        <span class="medapp-srcref-wrap">
            <button
                type="button"
                class="medapp-srcref"
                aria-label=label.clone()
                aria-describedby=described.get_value()
                aria-haspopup="dialog"
                aria-expanded=move || menu.expanded()
                data-slot="med-source-ref"
                data-href=href
                on:click=move |e| menu.toggle(&e)
            >
                {icon(Icon::BookOpen, "size-4")}
            </button>
            <span id=described.get_value() class="sr-only">
                {attribution}
            </span>
            <AnchoredMenu state=menu label=label role="dialog" class="medapp-menu medapp-menu--pop w-72">
                {held
                    .with_value(|(name, detail, quote, href, open_label)| {
                        view! {
                            <div class="medapp-srcpop">
                                <p class="medapp-srcpop__name">{name.clone()}</p>
                                <p class="medapp-srcpop__meta">{detail.clone()}</p>
                                {quote
                                    .clone()
                                    .map(|q| view! { <blockquote class="medapp-srcpop__quote">{q}</blockquote> })}
                                <a
                                    href=href.clone()
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    class="medapp-srcpop__link"
                                    aria-label=open_label.clone()
                                >
                                    {use_t("medschools").s("source-ref-open", "Open source")}
                                    {icon(Icon::ExternalLink, "size-3.5")}
                                </a>
                            </div>
                        }
                    })}
            </AnchoredMenu>
        </span>
    }
}

#[component]
pub fn OverlapSection(#[prop(optional, into)] list: Option<String>) -> impl IntoView {
    let t = use_t("medschools");
    let path = format!("/api/medschools/me/secondaries/overlap?{}", query_of(list.as_deref()));
    view! {
        <Disclosure
            title=t.s("overlap-title", "Essay overlap")
            intro=t.s(
                "overlap-intro",
                "The secondary prompts of these schools, grouped by theme, so one essay can serve several.",
            )
            failed=t.s("overlap-load-failed", "Could not load the overlap.")
            path=path
            body=overlap_view
        />
    }
}

fn overlap_view(data: std::sync::Arc<Overlap>) -> AnyView {
    let t = use_t("medschools");
    if data.groups.is_empty() && data.without_prompts.is_empty() {
        let words = if data.school_count == 0 {
            t.s("overlap-empty", "Add schools to see their prompts grouped by theme.")
        } else {
            t.s("overlap-empty-prompts", "None of these schools has prompts on file yet.")
        };
        return view! { <p class="medapp-meta">{words}</p> }.into_any();
    }
    let (shared, single): (Vec<&Group>, Vec<&Group>) = data.groups.iter().partition(|g| g.schools >= 2);
    let names = data.without_prompts.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ");
    view! {
        <div class="flex flex-col gap-6">
            {shared.into_iter().map(|g| group_view(g.clone())).collect_view()}
            {(!single.is_empty())
                .then(|| {
                    view! {
                        <details class="medapp-disclosure">
                            <summary>{t.s("overlap-single", "Asked by one school")}</summary>
                            <div class="flex flex-col gap-6 pt-2">
                                {single.into_iter().map(|g| group_view(g.clone())).collect_view()}
                            </div>
                        </details>
                    }
                })}
            {(!names.is_empty())
                .then(|| {
                    view! {
                        <p class="medapp-meta">
                            {t
                                .with("overlap-none-found", "No prompts found yet: {{names}}", &[("names", &names)])
                                .into_owned()}
                        </p>
                    }
                })}
        </div>
    }
    .into_any()
}

fn theme(id: &str) -> &'static str {
    let t = use_t("medschools");
    match id {
        "why-school" => t.s("secondaries-theme-why-school", "Why this school"),
        "why-medicine" => t.s("secondaries-theme-why-medicine", "Why medicine"),
        "diversity" => t.s("secondaries-theme-diversity", "Diversity"),
        "adversity" => t.s("secondaries-theme-adversity", "Adversity"),
        "challenge" => t.s("secondaries-theme-challenge", "Challenge"),
        "gap-year" => t.s("secondaries-theme-gap-year", "Gap year"),
        "service" => t.s("secondaries-theme-service", "Service"),
        "research" => t.s("secondaries-theme-research", "Research"),
        "leadership" => t.s("secondaries-theme-leadership", "Leadership"),
        "growth" => t.s("secondaries-theme-growth", "Growth"),
        "additional-info" => t.s("secondaries-theme-additional-info", "Additional information"),
        "future-goals" => t.s("secondaries-theme-future-goals", "Future goals"),
        _ => t.s("secondaries-theme-other", "Other"),
    }
}

fn limit_words(kind: &str, value: u32) -> String {
    let t = use_t("medschools");
    let text = if kind == "WORDS" {
        t.count("secondaries-limit-words", "{{n}} word", "{{n}} words", value as usize)
    } else {
        t.count("secondaries-limit-chars", "{{n}} character", "{{n}} characters", value as usize)
    };
    text.replace("{{n}}", &number(value))
}

/// A whole number as the page's language writes it.
pub fn number(value: u32) -> String {
    #[cfg(feature = "hydrate")]
    return js_sys::Number::from(value).to_locale_string(site_ui::i18n::Locale::current().code).into();
    #[cfg(not(feature = "hydrate"))]
    value.to_string()
}

fn group_view(group: Group) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let count = t.count("overlap-schools", "{{count}} school", "{{count}} schools", group.schools);
    let heading = t
        .with("overlap-group", "{{theme}} · {{schools}}", &[("theme", &theme(&group.theme)), ("schools", &count)])
        .into_owned();
    let shortest = group.shortest_words.filter(|_| group.schools >= 2).map(|words| {
        t.with(
            "overlap-shortest",
            "Shortest limit: {{limit}}. Writing to that limit covers all {{n}}.",
            &[("limit", &limit_words("WORDS", words)), ("n", &group.schools)],
        )
        .into_owned()
    });
    view! {
        <section class="medapp-section">
            <h3 class="medapp-h3">{heading}</h3>
            {shortest.map(|s| view! { <p class="medapp-meta">{s}</p> })}
            <ul class="medapp-list">
                {group
                    .entries
                    .into_iter()
                    .map(|e| {
                        view! {
                            <li class="flex flex-col gap-1">
                                <p class="medapp-text font-medium">
                                    {school_link(&e.slug, &e.program, e.school_name.clone())}
                                </p>
                                <p class="medapp-text break-words">{e.text}</p>
                                <p class="medapp-meta flex flex-wrap gap-x-3">
                                    {e
                                        .limit
                                        .map(|l| view! { <span class="font-mono">{limit_words(&l.kind, l.value)}</span> })}
                                    {e
                                        .optional
                                        .then(|| view! { <span>{t.s("secondaries-optional", "Optional")}</span> })}
                                    {(e.basis == "last-cycle")
                                        .then(|| view! { <span>{t.s("overlap-last-cycle", "From last cycle")}</span> })}
                                </p>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </section>
    }
}
