//! The landing's panels from the web server: upcoming parties, hosts followed, the member's own watching, and the
//! dialog that schedules a party.

use kit::words::language;
use kit::{Html, T, act, html, number, use_t};

use super::api::{Party, Person, Watching};
use super::dates::{day, parse, party_time, relative, relative_start};
use super::icons::icon;
use super::parts::{button_class, dialog, skeleton};
use super::{Field, Loaded, Msg, Schedule, Stage};

const PANEL_BUTTON: &str = "inline-flex min-h-9 items-center justify-center rounded-app-sm border border-app-border px-4 text-sm font-medium text-app-text transition-colors hover:bg-app-surface-hover disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:min-h-11";

pub(super) fn subscribe(app: &Stage, host: &Person) -> Html {
    let t = use_t("tube-subscriptions");
    // React shows the button once the list has answered, whatever it answered.
    let hosts = match &app.hosts {
        Loaded::Waiting => return html! {},
        Loaded::Failed => &[][..],
        Loaded::Ready(hosts) => hosts,
    };
    let subscribed = hosts.iter().any(|h| h.id == host.id);
    html! {
        button type="button" data-slot="button" class=(button_class(if subscribed { "default" } else { "ghost" }, "xs"))
            aria-pressed=(subscribed.to_string()) disabled[app.busy.as_deref() == Some(&host.id)]
            data-do=(act(&Msg::Subscribe(host.id.clone(), !subscribed))) {
            (icon(if subscribed { "bell-ring" } else { "bell" }, ""))
            (if subscribed { t.s("subscribed", "Subscribed") } else { t.s("subscribe", "Subscribe") })
            @if let Some(name) = &host.name {
                span class="sr-only" { " " bdi { (name) } }
            }
        }
    }
}

fn row(app: &Stage, party: &Party) -> Html {
    let t = use_t("watch-parties");
    let start = parse(&party.scheduled_for);
    let (value, unit) = relative_start(start, app.clock);
    html! {
        li data-key=(party.room_id) class="border-b border-app-border last:border-b-0" {
            a href={ "/rmhtube/party/" (party.room_id) } class="flex items-center justify-between gap-3 py-3 hover:bg-app-surface-hover" {
                div class="min-w-0" {
                    p class="truncate text-sm font-semibold text-app-text" { (party.name) }
                    p class="flex items-center gap-1 text-xs text-app-text-muted" {
                        (icon("calendar-clock", "h-3 w-3 shrink-0"))
                        time datetime=(party.scheduled_for) { (party_time(&party.scheduled_for, language())) }
                        span aria-hidden="true" { "·" }
                        span { (relative(value, unit, language())) }
                    }
                }
                div class="flex shrink-0 items-center gap-3 text-xs text-app-text-muted" {
                    @if party.viewer_is_host || party.viewer_going {
                        span { (if party.viewer_is_host { t.s("badge-hosting", "Hosting") } else { t.s("badge-going", "Going") }) }
                    }
                    span class="flex items-center gap-1" { (icon("users", "h-3 w-3")) (number(party.going_count)) }
                }
            }
            p class="flex items-center gap-2 pb-3 text-xs text-app-text-muted" {
                span { (t.with("hosted-by", "Hosted by {{name}}", &[("name", &party.host.name.as_deref().unwrap_or(""))])) }
                @if !party.viewer_is_host { (subscribe(app, &party.host)) }
            }
        }
    }
}

fn retry(t: T, error_key: &str, english: &'static str, retry_key: &str, msg: &Msg) -> Html {
    html! {
        p class="py-4 text-sm text-app-text-muted" role="alert" {
            (t.s(error_key, english)) " "
            button type="button" class="underline" data-do=(act(msg)) { (t.s(retry_key, "Try again")) }
        }
    }
}

pub fn upcoming(app: &Stage) -> Html {
    let t = use_t("watch-parties");
    html! {
        div class="rounded-app app-glass p-6" {
            h2 class="mb-2 text-xl font-semibold" { (t.s("upcoming-title", "Upcoming parties")) }
            @match &app.parties {
                Loaded::Waiting => div aria-busy="true" {
                    p class="sr-only" role="status" { (t.s("loading", "Loading parties")) }
                    ul aria-hidden="true" {
                        @for i in 0..3 {
                            li class="border-b border-app-border last:border-b-0" {
                                div class="py-3" {
                                    div class="flex h-5 items-center" { (skeleton(if i % 2 == 1 { "h-3.5 w-32" } else { "h-3.5 w-44" })) }
                                    div class="flex h-4 items-center" { (skeleton("h-3 w-40")) }
                                }
                                div class="flex h-4 items-center pb-3 box-content" { (skeleton("h-3 w-28")) }
                            }
                        }
                    }
                },
                Loaded::Failed => (retry(t, "upcoming-error", "Could not load upcoming parties.", "retry", &Msg::LoadParties)),
                Loaded::Ready(parties) => {
                    @if parties.is_empty() {
                        p class="py-4 text-sm text-app-text-muted" { (t.s("upcoming-empty", "No parties are scheduled. Schedule one.")) }
                    } @else {
                        ul class="arrive" { @for party in parties { (row(app, party)) } }
                    }
                }
            }
        }
    }
}

pub fn hosts(app: &Stage) -> Html {
    let t = use_t("tube-subscriptions");
    html! {
        div class="rounded-app app-glass p-6" {
            h2 class="mb-2 text-xl font-semibold" { (t.s("hosts-title", "Hosts you follow")) }
            @match &app.hosts {
                Loaded::Waiting => div aria-busy="true" {
                    p class="sr-only" role="status" { (t.s("hosts-loading", "Loading hosts")) }
                    ul aria-hidden="true" {
                        @for i in 0..2 {
                            li class="flex items-center justify-between gap-3 border-b border-app-border py-3 last:border-b-0" {
                                div class="flex h-5 items-center" { (skeleton(if i == 1 { "h-3.5 w-24" } else { "h-3.5 w-32" })) }
                                (skeleton("h-7 w-24 pointer-coarse:h-11"))
                            }
                        }
                    }
                },
                Loaded::Failed => (retry(t, "hosts-error", "Could not load your subscriptions.", "hosts-retry", &Msg::LoadHosts)),
                Loaded::Ready(hosts) => {
                    @if hosts.is_empty() {
                        p class="py-4 text-sm text-app-text-muted" {
                            (t.s("hosts-empty", "Subscribe to a host from a party page and you will hear when they schedule the next one."))
                        }
                    } @else {
                        ul class="arrive" {
                            @for host in hosts {
                                @let name = host.name.as_deref().or(host.handle.as_deref()).unwrap_or("");
                                li data-key=(host.id) class="flex items-center justify-between gap-3 border-b border-app-border py-3 last:border-b-0" {
                                    p class="min-w-0 truncate text-sm font-semibold text-app-text" { bdi { (name) } }
                                    button type="button" data-slot="button" class=(button_class("default", "xs"))
                                        disabled[app.busy.as_deref() == Some(&host.id)]
                                        data-do=(act(&Msg::Subscribe(host.id.clone(), false))) {
                                        (t.s("unsubscribe", "Unsubscribe"))
                                        span class="sr-only" { " " bdi { (name) } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn heading() -> Html {
    let t = use_t("rmhtube-stats");
    html! {
        div {
            h2 class="text-xl font-semibold" { (t.s("title", "Your watching")) }
            p class="mt-1 text-sm text-app-text-muted" { (t.s("subtitle", "Only you can see these figures.")) }
        }
    }
}

fn labels() -> [&'static str; 6] {
    let t = use_t("rmhtube-stats");
    [
        t.s("counter-time", "Time watched"),
        t.s("counter-videos", "Videos watched"),
        t.s("counter-created", "Rooms hosted"),
        t.s("counter-joined", "Rooms joined"),
        t.s("counter-messages", "Messages sent"),
        t.s("counter-reactions", "Reactions used"),
    ]
}

/// `components/ui/bar-chart`, for figures that are never below zero.
fn chart(stats: &Watching) -> Html {
    let t = use_t("rmhtube-stats");
    let max = stats.days.iter().fold(0.0_f64, |max, d| max.max(d.minutes));
    let total: f64 = stats.days.iter().map(|d| d.minutes).sum();
    let shown = number(total);
    let summary = t.count(
        "chart-summary",
        "{{minutes}} minute watched in the last 30 days, as bars.",
        "{{minutes}} minutes watched in the last 30 days, as bars.",
        total as i64,
    );
    let summary = summary.replace("{{minutes}}", &shown);
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="flex h-28 items-end gap-0.5 border-b border-site-border" {
                @for bar in &stats.days {
                    div class="min-w-0 flex-1" style={
                        "height:" (if max > 0.0 { format!("{}%", kit::js::short(bar.minutes / max * 100.0)) } else { "0".into() })
                        ";min-height:" (if bar.minutes > 0.0 { "2px" } else { "0" })
                        ";background:var(--chart-ink, var(--site-text))"
                    } {}
                }
            }
            @if let (Some(first), Some(last)) = (stats.days.first(), stats.days.last()) {
                div aria-hidden="true" class="t-meta mt-1 flex justify-between" {
                    span { (day(&first.day, language())) }
                    span { (day(&last.day, language())) }
                }
            }
            div class="sr-only" {
                table {
                    caption { (t.s("chart-label", "Minutes watched per day")) }
                    thead { tr {
                        th scope="col" { (t.s("chart-column-day", "Day")) }
                        th scope="col" { (t.s("chart-column-minutes", "Minutes")) }
                    } }
                    tbody {
                        @for bar in &stats.days {
                            tr { th scope="row" { (day(&bar.day, language())) } td { (number(bar.minutes)) } }
                        }
                    }
                }
            }
        }
    }
}

pub fn watching(app: &Stage) -> Html {
    let t = use_t("rmhtube-stats");
    let title = t.s("title", "Your watching");
    match &app.watching {
        Loaded::Waiting => html! {
            section aria-busy="true" aria-label=(title) class="rounded-app app-glass p-6" {
                (heading())
                dl class="mt-4" {
                    @for label in labels() {
                        div class="flex items-baseline justify-between gap-4 border-b border-app-border py-2" {
                            dt class="text-sm text-app-text-muted" { (label) }
                            dd aria-hidden="true" class="flex h-5 items-center" { (skeleton("h-3.5 w-12")) }
                        }
                    }
                }
                div class="mt-4" {
                    h3 class="mb-1 text-sm font-medium text-app-text-muted" { (t.s("chart-heading", "Last 30 days")) }
                    div aria-hidden="true" {
                        div class="flex h-28 items-end border-b border-site-border" { (skeleton("h-full w-full rounded-none")) }
                        div class="mt-1 flex justify-between" { (skeleton("h-3 w-10")) (skeleton("h-3 w-10")) }
                    }
                }
                div class="mt-4 flex flex-wrap gap-2" {
                    button type="button" data-slot="button" class=(button_class("default", "sm")) disabled { (t.s("pause", "Pause recording")) }
                    button type="button" class={ (PANEL_BUTTON) " text-app-danger" } disabled { (t.s("clear", "Clear my statistics")) }
                }
            }
        },
        Loaded::Failed => html! {
            section class="rounded-app app-glass p-6" {
                (heading())
                p role="alert" class="mt-4 text-sm text-app-text-muted" { (t.s("error", "Could not load your statistics.")) }
                button type="button" class={ (PANEL_BUTTON) " mt-3" } data-do=(act(&Msg::LoadStats)) { (t.s("retry", "Try again")) }
            }
        },
        Loaded::Ready(stats) => {
            let c = &stats.counters;
            let time = t.with(
                "time-value",
                "{{hours}}h {{minutes}}m",
                &[
                    ("hours", &number((c.total_watch_time_minutes / 60.0).floor())),
                    ("minutes", &number(c.total_watch_time_minutes % 60.0)),
                ],
            );
            let values = [
                time.into_owned(),
                number(c.videos_watched),
                number(c.rooms_created),
                number(c.rooms_joined),
                number(c.messages_sent),
                number(c.reactions_used),
            ];
            html! {
                section aria-label=(title) class="rounded-app app-glass p-6 arrive" {
                    (heading())
                    @if stats.paused {
                        p class="mt-4 border-b border-app-border pb-3 text-sm text-app-text" { (t.s("paused", "Paused. Nothing new is recorded.")) }
                    }
                    @if stats.empty() {
                        p class="mt-4 text-sm text-app-text-muted" { (t.s("empty", "Nothing recorded yet")) }
                    } @else {
                        dl class="mt-4" {
                            @for (label, value) in labels().into_iter().zip(&values) {
                                div class="flex items-baseline justify-between gap-4 border-b border-app-border py-2" {
                                    dt class="text-sm text-app-text-muted" { (label) }
                                    dd class="font-mono text-sm text-app-text" { (value) }
                                }
                            }
                        }
                        div class="mt-4" style="--chart-ink:var(--app-accent)" {
                            h3 class="mb-1 text-sm font-medium text-app-text-muted" { (t.s("chart-heading", "Last 30 days")) }
                            (chart(stats))
                        }
                    }
                    div class="mt-4 flex flex-wrap gap-2" {
                        button type="button" data-slot="button" class=(button_class("default", "sm")) disabled[app.saving]
                            data-do=(act(&Msg::Pause(!stats.paused))) {
                            (if stats.paused { t.s("resume", "Resume recording") } else { t.s("pause", "Pause recording") })
                        }
                        button type="button" class={ (PANEL_BUTTON) " text-app-danger" } disabled[app.saving || stats.empty()]
                            data-do=(act(&Msg::AskClear)) {
                            (t.s("clear", "Clear my statistics"))
                        }
                    }
                }
            }
        }
    }
}

pub fn confirm_clear() -> Html {
    let t = use_t("rmhtube-stats");
    dialog(
        "max-w-sm",
        "confirm-title",
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="confirm-title" class="t-heading flex items-center gap-2" {
                    (icon("triangle-alert", "h-5 w-5 shrink-0 text-site-danger"))
                    (t.s("clear-title", "Clear your statistics?"))
                }
                p class="text-sm text-site-text-muted" {
                    (t.s("clear-description", "This sets every figure to zero and deletes the daily minutes. It cannot be undone."))
                }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                button type="button" data-slot="button" class=(button_class("default", "")) data-do=(act(&Msg::Close)) {
                    (t.s("clear-cancel", "Cancel"))
                }
                button type="button" data-slot="button" class=(button_class("danger", "")) data-do=(act(&Msg::Clear)) {
                    (t.s("clear-confirm", "Clear statistics"))
                }
            }
        },
    )
}

const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
const AREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
const LABEL: &str = "text-sm font-medium leading-snug tracking-[-0.01em] text-site-text peer-disabled:cursor-not-allowed peer-disabled:opacity-70";

fn changed(field: Field) -> String {
    act(&Msg::Field(field, "$value".into()))
}

pub fn schedule(form: &Schedule) -> Html {
    let t = use_t("watch-parties");
    let public = t.s("field-public", "List it publicly");
    let editing = form.edit.is_some();
    dialog(
        "max-w-md",
        "party-title",
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="party-title" class="t-heading" {
                    (if editing { t.s("edit-title", "Edit party") } else { t.s("schedule-title", "Schedule a party") })
                }
                p class="text-sm text-site-text-muted" { (t.s("schedule-description", "Pick a time. People who say they are going get a reminder.")) }
            }
            form class="space-y-4" data-submit=(act(&Msg::SaveParty)) {
                div class="space-y-2" {
                    label class=(LABEL) for="party-name" { (t.s("field-name", "Name")) }
                    input id="party-name" class=(INPUT) value=(form.name) maxlength="80" required data-input=(changed(Field::Name));
                }
                div class="space-y-2" {
                    label class=(LABEL) for="party-description" { (t.s("field-description", "Description")) }
                    textarea id="party-description" class=(AREA) maxlength="500" rows="3" data-input=(changed(Field::Description)) { (form.description) }
                }
                div class="space-y-2" {
                    label class=(LABEL) for="party-when" { (t.s("field-when", "Date and time")) }
                    input id="party-when" type="datetime-local" class=(INPUT) value=(form.when) required data-input=(changed(Field::When));
                    p class="text-xs text-app-text-muted" { (t.s("field-when-hint", "In your time zone, from 15 minutes to 30 days ahead.")) }
                }
                @if !editing {
                    div class="flex items-center justify-between gap-3" {
                        label class=(LABEL) for="party-public" { (public) }
                        (switch("party-public", form.public, public, &Msg::TogglePublic, ""))
                    }
                    p class="text-xs text-app-text-muted" {
                        @if form.public { (t.s("public-hint", "Shown in Upcoming parties for everyone.")) }
                        @else { (t.s("private-hint", "Only people with the link can find it.")) }
                    }
                    div class="space-y-2" {
                        label class=(LABEL) for="party-max" { (t.s("field-max", "Max members")) }
                        input id="party-max" type="number" inputmode="numeric" min="2" max="50" class=(INPUT) value=(form.max) data-input=(changed(Field::Max));
                    }
                    div class="space-y-2" {
                        label class=(LABEL) for="party-video" { (t.s("field-video", "First video (optional)")) }
                        input id="party-video" type="url" class=(INPUT) value=(form.video) placeholder="https://" data-input=(changed(Field::Video));
                    }
                }
                @if let Some(error) = &form.error {
                    p role="alert" class="text-sm text-app-danger" { (error) }
                }
                div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                    button type="button" data-slot="button" class=(button_class("default", "")) data-do=(act(&Msg::Close)) { (t.s("cancel", "Cancel")) }
                    button type="submit" data-slot="button" class=(button_class("primary", "")) disabled[!form.can_save()] {
                        (if editing { t.s("save", "Save") } else { t.s("schedule", "Schedule") })
                    }
                }
            }
        },
    )
}

/// `components/ui/switch`.
pub fn switch(id: &str, on: bool, label: &str, msg: &Msg, class: &str) -> Html {
    html! {
        span class={ "inline-flex shrink-0 " (class) } {
            button type="button" role="switch" id=(id) aria-checked=(on.to_string()) aria-label=(label) data-slot="switch" data-do=(act(msg))
                class={ "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] cursor-pointer " (if on { "bg-site-accent in-[.site-shell]:bg-site-text" } else { "bg-site-border" }) } {
                span aria-hidden="true" class={ "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none " (if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }) } {}
            }
        }
    }
}
