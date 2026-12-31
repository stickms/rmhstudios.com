//! RMH Study's own pages (`components/rmhstudy/`): the landing with its rooms, the focus history and the exam planner.
//! A study room (`/rmhstudy/$roomId`) stays React's. They are members' pages: a signed-out reader goes to React, which
//! sends them to sign in. `browser/study/` works them.

use std::fmt::Write as _;

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::calc::html::esc;
use crate::calc::study as calc;
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::study_icon;
use crate::viewer::use_user;

/// The shell of the full-screen apps (`AppShell`) around `inner`.
fn shell(kind: &'static str, inner: String) -> Option<Drawn> {
    drawn(view! {
        <div
            class="app-theme app-wash rmhstudy-theme app-light"
            data-app-theme="light"
            data-tier="app"
            data-fluid-press-scope=""
            data-study=kind
            inner_html=inner
        ></div>
    })
}

/// `RmhStudyHeader`.
fn header(back: &str, href: &str, history_here: bool) -> String {
    let name = if history_here { "p" } else { "h1" };
    let t = use_t("rmhstudy-focus");
    let back = esc(back);
    let current = if history_here { r#" aria-current="page""# } else { "" };
    let idle = esc(use_t("shared").s("not-connected", "Not connected"));
    [
        r#"<div data-study-banner></div><header data-liquid-surface class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3 sm:px-4 border-b border-app-border"><div class="flex min-w-0 items-center gap-2"><a href=""#,
        href,
        r#"" data-study-back class="flex items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text">"#,
        &study_icon!(Icon::ArrowLeft, "h-4 w-4 shrink-0 rtl-flip"),
        r#"<span class="hidden truncate xs:inline">"#,
        &back,
        r#"</span><span class="sr-only xs:hidden">"#,
        &back,
        r#"</span></a></div><"#,
        name,
        r#" class="hidden truncate px-2 text-lg font-bold tracking-tight sm:block" style="font-family: var(--app-font-display)">RMH Study</"#,
        name,
        r#"><div class="flex min-w-0 items-center justify-end gap-2"><a href="/rmhstudy/history" aria-label=""#,
        &esc(t.s("header-history", "Focus history")),
        r#"""#,
        current,
        r#" class="inline-flex h-9 w-9 items-center justify-center rounded-app-sm text-app-text-muted hover:text-app-text aria-[current=page]:text-app-accent">"#,
        &study_icon!(Icon::ChartColumn, "h-5 w-5"),
        r#"</a><span data-study-dot class="shrink-0 text-app-text-dim" role="img" title=""#,
        &idle,
        r#"" aria-label=""#,
        &idle,
        r#"">"#,
        &study_icon!(Icon::Circle, "h-3 w-3 fill-current"),
        "</span></div></header>",
    ]
    .concat()
}

/// A row that leads somewhere from the landing.
fn link(href: &str, icon: &str, title: &str, sub: Option<&str>) -> String {
    let sub = sub.map(|sub| format!(r#"<p class="text-sm text-app-text-muted">{}</p>"#, esc(sub))).unwrap_or_default();
    [
        r#"<a href=""#,
        href,
        r#"" class="group flex w-full items-center gap-4 rounded-app surface-card p-5 text-left transition-colors hover:border-app-accent"><div class="rounded-app-sm bg-app-bg p-3">"#,
        icon,
        r#"</div><div class="min-w-0 flex-1"><h3 class="font-semibold">"#,
        &esc(title),
        "</h3>",
        &sub,
        "</div>",
        &study_icon!(Icon::ArrowRight, "h-5 w-5 shrink-0 text-app-text-muted transition-transform group-hover:translate-x-1"),
        "</a>",
    ]
    .concat()
}

/// One of the timer's sliders: its id, label and range.
fn slider(id: &str, label: &str, [min, max, step, value]: [u32; 4]) -> String {
    format!(
        r#"<div><label for="{id}" class="block text-xs font-medium mb-1 text-app-text-muted">{}</label><input id="{id}" type="range" min="{min}" max="{max}" step="{step}" value="{value}" class="w-full accent-app-accent"></div>"#,
        esc(label)
    )
}

const ACTION: &str = "rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover";

pub fn landing(_: &Address, _: &Answers) -> Option<Drawn> {
    use_user()?;
    let t = use_t("c-rmhstudy");
    let flash = link(
        "/study",
        &study_icon!(Icon::Layers, "h-6 w-6 text-app-accent"),
        t.s("flashcards", "Flashcards"),
        Some(t.s(
            "flashcards-subtitle",
            "Drill solo with flashcard decks and an AI tutor — spaced repetition, your pace.",
        )),
    );
    let tools = use_t("f-tools");
    let planner = link(
        "/rmhstudy/planner",
        &study_icon!(Icon::CalendarCheck, "h-6 w-6 text-app-accent"),
        tools.s("plan-link-title", "Exam planner"),
        Some(tools.s(
            "plan-link-sub",
            "Turn an exam date and topics into a day-by-day plan, then start each block in a room.",
        )),
    );
    let history = link(
        "/rmhstudy/history",
        &study_icon!(Icon::ChartColumn, "h-6 w-6 text-app-accent"),
        use_t("rmhstudy-focus").s("link-title", "Focus history"),
        None,
    );
    let work = t.with("work-duration", "Work Duration: {{minutes}} min", &[("minutes", &25)]);
    let short = t.with("short-break-rmh-study-landing", "Short Break: {{minutes}} min", &[("minutes", &5)]);
    let long = t.with("long-break-rmh-study-landing", "Long Break: {{minutes}} min", &[("minutes", &15)]);
    let rounds = t.with(
        "sessions-before-long-break-rmh-study-landing",
        "Sessions before long break: {{sessions}}",
        &[("sessions", &4)],
    );
    let mut o = header(t.s("apps", "Apps"), "/apps", false);
    let _ = write!(
        o,
        r#"<div class="flex-1 p-4 md:p-8"><div class="max-w-4xl mx-auto space-y-8"><div class="text-center py-8"><div class="inline-flex items-center gap-2 mb-4">{}<h2 class="wash-ul text-3xl font-bold">RMH Study</h2></div><p class="text-app-text-muted max-w-md mx-auto">{}</p></div>{flash}{planner}{history}"#,
        study_icon!(Icon::BookOpen, "h-8 w-8 text-app-accent"),
        esc(t.s(
            "hero-subtitle",
            "Study together with synced Pomodoro timers. Create a room, invite friends, and stay focused."
        )),
    );
    let _ = write!(
        o,
        r#"<div class="grid md:grid-cols-2 gap-6"><div class="rounded-app app-glass p-6"><h2 class="text-xl font-semibold mb-4 flex items-center gap-2">{}{}</h2><div class="space-y-3 mb-4">{}<div class="grid grid-cols-2 gap-3">{}{}</div>{}</div><button type="button" data-do="create" disabled class="w-full py-3 {ACTION}">{}</button></div>"#,
        study_icon!(Icon::Clock, "h-5 w-5 text-app-accent"),
        esc(t.s("create-study-room", "Create Study Room")),
        slider("study-work-duration", &work, [5, 120, 5, 25]),
        slider("study-short-break", &short, [1, 30, 1, 5]),
        slider("study-long-break", &long, [5, 60, 5, 15]),
        slider("study-sessions", &rounds, [2, 8, 1, 4]),
        esc(t.s("create-room", "Create Room")),
    );
    let _ = write!(
        o,
        r#"<div class="rounded-app app-glass p-6"><h2 class="text-xl font-semibold mb-4 flex items-center gap-2">{}{}</h2><form data-study-join class="flex gap-2"><input aria-label="{}" type="text" maxlength="6" name="code" autocomplete="off" placeholder="ABCDEF" class="w-10 min-w-0 flex-1 px-4 py-3 rounded-app-sm font-mono text-lg uppercase tracking-widest text-center border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent"><button type="submit" disabled class="px-6 py-3 {ACTION}">{}</button></form></div></div>"#,
        study_icon!(Icon::Users, "h-5 w-5 text-app-accent"),
        esc(t.s("join-study-room", "Join Study Room")),
        esc(t.s("field-room-code", "Room code")),
        esc(t.s("join", "Join")),
    );
    let _ = write!(
        o,
        r#"<div class="rounded-app app-glass p-6"><div class="flex items-center justify-between mb-4"><h2 class="text-lg font-semibold flex items-center gap-2">{}{}</h2><button type="button" data-do="refresh" class="p-1.5 rounded-app-sm text-app-text-muted hover:text-app-text hover:bg-app-surface-hover transition-colors" title="{}" aria-label="{}">{}</button></div><div data-study-rooms><p class="text-sm text-app-text-muted text-center py-4">{}</p></div></div><div data-study-streak></div><div data-study-buddy></div></div></div>"#,
        study_icon!(Icon::Globe, "h-5 w-5 text-app-accent"),
        esc(t.s("public-study-rooms", "Public Study Rooms")),
        esc(t.s("refresh", "Refresh")),
        esc(t.s("refresh", "Refresh")),
        study_icon!(Icon::RefreshCw, "h-4 w-4"),
        esc(t.s("no-public-rooms", "No public rooms available. Create one!")),
    );
    shell("landing", [r#"<div class="app-page">"#, &o, "</div>"].concat())
}

/// A page of one member that search engines keep out.
fn private(address: &Address, title: &str, description: &str) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

/// A figure and its label, waiting.
fn figure(label: &str) -> String {
    format!(
        r#"<div><dt class="text-sm text-app-text-muted">{}</dt><dd class="m-0 text-lg font-semibold"><div data-slot="skeleton" aria-hidden="true" class="rounded-site-sm bg-site-bg-subtle inline-block h-4 w-20 align-middle"></div></dd></div>"#,
        esc(label)
    )
}

/// A still block where something is to come.
fn block(class: &str) -> String {
    format!(r#"<div data-slot="skeleton" class="bg-site-bg-subtle {class}"></div>"#)
}

pub fn history(address: &Address, _: &Answers) -> Option<Drawn> {
    use_user()?;
    let t = use_t("rmhstudy-focus");
    let s = use_t("rmhstudy-streaks");
    let line = |width: &str| {
        [r#"<div class="flex h-5 items-center">"#, &block(&["rounded-site-sm h-3 ", width].concat()), "</div>"].concat()
    };
    let h2 = |key: &str, english: &'static str| {
        format!(r#"<h2 class="text-lg font-semibold">{}</h2>"#, esc(t.s(key, english)))
    };
    let title = t.s("title", "Focus history");
    let mut o = header(t.s("back", "Study"), "/rmhstudy", true);
    let _ = write!(
        o,
        r#"<div class="flex-1 p-4 md:p-8"><div class="mx-auto max-w-3xl space-y-8" style="--chart-ink:var(--app-accent);--heat-ink:var(--app-accent);--heat-ground:var(--app-bg-subtle)"><h1 class="text-3xl font-bold" style="font-family: var(--app-font-display)">{}</h1><div data-study-figures class="space-y-8" aria-busy="true"><p role="status" class="sr-only">{}</p><dl class="grid grid-cols-1 gap-4 sm:grid-cols-3">{}{}{}{}{}{}</dl>"#,
        esc(title),
        esc(t.s("loading", "Loading your focus history…")),
        figure(t.s("this-week", "This week")),
        figure(t.s("last-week", "Last week")),
        figure(t.s("streak", "Current streak")),
        figure(s.s("longest-streak", "Longest streak")),
        figure(s.s("break-total", "Break time this week")),
        figure(s.s("break-ratio", "Break to focus")),
    );
    let _ = write!(
        o,
        r#"<section class="space-y-3">{}<div aria-hidden="true" class="space-y-2">{}{}{}</div><div aria-hidden="true" class="flex flex-wrap gap-2">{}{}</div></section>"#,
        h2("goal-heading", "Weekly goal"),
        line("w-40"),
        block("rounded-site-sm h-2 w-full"),
        line("w-32"),
        block("rounded-site-sm h-9 w-28 pointer-coarse:h-11"),
        block("rounded-site-sm h-9 w-24 pointer-coarse:h-11"),
    );
    let _ = write!(
        o,
        r#"<section class="space-y-3"><div class="flex flex-wrap items-center justify-between gap-2">{}<select aria-label="{}" class="{}"><option value="0">{}</option></select></div><div aria-hidden="true" data-slot="bar-chart-skeleton"><div class="flex h-28 items-end border-b border-site-border">{}</div><div class="mt-1 flex justify-between">{}{}</div></div></section><section class="space-y-3">{}<div data-slot="skeleton" aria-hidden="true" class="rounded-site-sm bg-site-bg-subtle w-full" style="max-width:848px;aspect-ratio:53 / 7"></div></section><section class="space-y-3">{}<dl class="grid grid-cols-2 gap-4 sm:grid-cols-4">{}{}{}{}</dl><p class="text-sm text-app-text-muted">{}</p></section></div>"#,
        h2("week-heading", "Days"),
        esc(t.s("week-select", "Week")),
        calc::FIELD,
        esc(t.s("week-option-this", "This week")),
        block("h-full w-full"),
        line("w-12"),
        line("w-12"),
        h2("year-heading", "Last year"),
        h2("records-heading", "Records"),
        figure(t.s("record-longest", "Longest run")),
        figure(t.s("record-day", "Best day")),
        figure(t.s("record-week", "Best week")),
        figure(t.s("record-sessions", "Total sessions")),
        esc(t.s("records-note", "Best day and best week cover the last 400 days.")),
    );
    let _ = write!(
        o,
        r#"<section class="space-y-3" aria-labelledby="focus-sessions"><h2 id="focus-sessions" class="text-lg font-semibold">{}</h2><div data-study-sessions role="status" aria-label="{}">{}</div></section></div></div>"#,
        esc(t.s("sessions-heading", "Sessions")),
        esc(t.s("sessions-loading", "Loading sessions")),
        line("w-40").repeat(5),
    );
    let head = private(address, "Focus History", "Your focus time, weekly goal, streaks and study sessions.");
    shell("history", [r#"<div class="app-page">"#, &o, "</div>"].concat()).map(|page| page.with_head(head))
}

pub fn planner(address: &Address, _: &Answers) -> Option<Drawn> {
    use_user()?;
    let t = use_t("f-tools");
    let mut o = header(t.s("plan-back", "Study"), "/rmhstudy", false);
    // The blank plan, as React draws it before the saved ones are in. Its day is set in the browser.
    let blank = calc::Draft::blank("first".to_owned());
    let form = calc::planner(&blank, &[], "", &|n| n.to_string());
    let _ = write!(
        o,
        r#"<div class="flex-1 p-4 md:p-8"><div class="mx-auto max-w-3xl space-y-8"><div class="inline-flex items-center gap-2">{}<h2 class="text-3xl font-bold" style="font-family: var(--app-font-display)">{}</h2></div><div data-study-planner class="space-y-8">{form}</div></div></div>"#,
        study_icon!(Icon::CalendarCheck, "h-8 w-8 text-app-accent"),
        esc(t.s("plan-heading", "Exam planner")),
    );
    let head = private(address, "Study Planner", "Turn an exam date and topics into a day-by-day study plan.");
    shell("planner", [r#"<div class="app-page">"#, &o, "</div>"].concat()).map(|page| page.with_head(head))
}
