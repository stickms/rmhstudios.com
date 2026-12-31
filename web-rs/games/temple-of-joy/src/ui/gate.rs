//! Before the temple opens (`TempleOfJoyGate.tsx` over `hooks/useCloudSave.tsx` and `lib/game-saves`): reading both
//! copies, and the question between two that have both been played (`SaveConflictDialog.tsx`).
//!
//! `failed` has no screen here: React's is for a `resolve()` that throws, and nothing here can.

use kit::{Html, T, act, html, use_t};

use super::{Msg, Side, web};
use crate::engine::numbers::js_num;
use crate::engine::save::{self, LOCAL_KEY, META_KEY};
use crate::engine::val::{Val, parse};

/// How long the account's copy is waited for.
pub const CLOUD_DEADLINE_MS: f64 = 8_000.0;

/// This device's copy if it is `identity`'s to read, and when its note says it was written.
pub fn local(start: &kit::Start, identity: Option<&str>, now: f64) -> (Option<Val>, f64) {
    let meta = start.read(META_KEY).and_then(|text| parse(&text));
    let owner = meta.as_ref().and_then(|meta| meta.get("owner")).and_then(Val::string);
    let at = Val::num(meta.as_ref().and_then(|meta| meta.get("at")));
    if !save::local_is_mine(owner, identity) {
        return (None, at);
    }
    (start.read(LOCAL_KEY).and_then(|text| save::parse_save(&text, now)), at)
}

/// The account's copy out of what `GET` answered: `{ "saveData": … }`.
pub fn cloud(answer: kit::Answer, now: f64) -> Option<Val> {
    if !answer.ok() {
        return None;
    }
    let body = parse(&answer.text)?;
    let data = body.get("saveData").filter(|data| **data != Val::Null)?;
    save::parse_save(&kit::json::write(data)?, now)
}

/// The temple's own loading screen. Also the cover, without the line under the name.
pub fn loading(note: Option<&str>) -> Html {
    html! {
        div class="toj" data-theme="dawn" data-key="loading" {
            div class="toj-loading" role="status" {
                h1 class="toj-loading-title" { "Temple of Joy" }
                @if let Some(note) = note { p class="toj-loading-note" { (note) } }
            }
        }
    }
}

/// `save-summary-joy` and the four figures of `summarizeTempleSave`.
struct Card {
    saved_at: f64,
    headline: String,
    lines: [(&'static str, String); 4],
}

fn card(t: &T, save: &Val) -> Card {
    let summary = save::summarize(save);
    Card {
        saved_at: summary.saved_at,
        // `of` and not `with`: no catalog has this key, as React's summary is built where `i18n:extract` does not look.
        headline: t.of("save-summary-joy", "{{joy}} joy, all time").replace("{{joy}}", &summary.joy),
        lines: [
            (t.s("time-in-temple", "Time in the temple"), summary.time),
            (t.s("sources-owned", "Sources owned"), summary.sources),
            (t.s("ascensions", "Ascensions"), summary.ascensions),
            (t.s("trophies-earned", "Trophies"), summary.trophies),
        ],
    }
}

fn ago(t: &T, at: f64, now: f64) -> String {
    if at == 0.0 {
        return t.s("save-conflict-unknown", "unknown").into();
    }
    let seconds = kit::js::round((at - now) / 1000.0) as f64;
    let units =
        [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)];
    let (unit, count) = units
        .iter()
        .find(|(_, size)| seconds.abs() >= *size)
        .map_or(("second", seconds), |(unit, size)| (*unit, kit::js::round(seconds / size) as f64));
    web::relative(count, unit).unwrap_or_else(|| js_num(count))
}

/// Two saves that have both been played. It cannot be dismissed: every way out is a choice.
pub fn conflict(local: &Val, cloud: &Val, now: f64) -> Html {
    let (t, own) = (use_t("shared"), use_t("c-temple-of-joy"));
    let (cloud, local) = (card(&own, cloud), card(&own, local));
    let cloud_title = t.s("save-conflict-cloud", "On your account");
    let local_title = t.s("save-conflict-local", "On this device");
    let saved = t.s("save-conflict-saved", "Last saved");
    let button = "w-full px-3 py-2 min-h-11 text-sm font-semibold";
    let paint = "background:var(--app-accent, #6ea8d9);color:var(--app-accent-fg, #06121c);border-radius:var(--app-radius-sm, 8px)";
    let muted = "color:var(--app-text-muted, #9a9ba4)";
    let subtle = "background:var(--app-bg-subtle, #202124);border:1px solid var(--app-border, #3a3b42);border-radius:var(--app-radius, 12px)";
    let one = |side: Side, title: &str, note: &str, card: &Card| {
        html! {
            div class="flex flex-col gap-2 p-3 sm:gap-3 sm:p-4" style=(subtle) {
                div class="flex items-center gap-2" { span class="text-sm font-semibold" { (title) } }
                p class="text-xl font-semibold tabular-nums break-words sm:text-2xl" { bdi { (card.headline) } }
                dl class="flex flex-col gap-1 text-xs sm:text-sm" {
                    @for (label, value) in &card.lines {
                        div class="flex items-baseline justify-between gap-2" {
                            dt class="min-w-0" style=(muted) { (label) }
                            dd class="shrink-0 font-medium tabular-nums" { bdi { (value) } }
                        }
                    }
                    div class="flex items-baseline justify-between gap-2" {
                        dt class="min-w-0" style=(muted) { (saved) }
                        dd class="shrink-0 font-medium tabular-nums" { bdi { (ago(&t, card.saved_at, now)) } }
                    }
                }
                p class="text-xs" style=(muted) { (note) }
                button type="button" class={ "mt-auto " (button) } style=(paint) data-do=(act(&Msg::Choose(side))) {
                    (t.s("save-conflict-keep", "Keep this one"))
                }
            }
        }
    };
    let row = |label: &str, a: &str, b: &str| {
        html! {
            tr {
                th scope="row" class="py-0.5 text-start text-xs font-normal" style=(muted) { (label) }
                td class="py-0.5 text-end text-xs font-medium tabular-nums" { bdi { (a) } }
                td class="py-0.5 text-end text-xs font-medium tabular-nums" { bdi { (b) } }
            }
        }
    };
    let keep = |side: Side, title: &str| {
        let label = t.with("save-conflict-keep-named", "Keep the save {{which}}", &[("which", &title)]);
        html! {
            button type="button" class=(button) style=(paint) aria-label=(label) data-do=(act(&Msg::Choose(side))) {
                (title)
            }
        }
    };
    html! {
        div class="toj" data-theme="dawn" data-key="conflict" {
            div class="toj-loading" { h1 class="toj-loading-title" { "Temple of Joy" } }
            div class="app-overlay fixed inset-0 z-50" style="background:var(--app-scrim, rgb(0 0 0 / 0.72))" {}
            div class="app-modal fixed left-1/2 top-1/2 z-50 flex w-[calc(100dvw-1.5rem)] max-w-2xl -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden outline-none"
                role="dialog" aria-modal="true" aria-labelledby="toj-conflict-title"
                style="max-height:calc(100dvh - 1.5rem);background:var(--app-surface, #27282c);color:var(--app-text, #e8e8ec);border:1px solid var(--app-border, #3a3b42);border-radius:var(--app-radius-lg, 16px);box-shadow:var(--app-shadow, 0 24px 60px rgb(0 0 0 / 0.45))" {
                div class="shrink-0 p-4 pb-3 sm:p-6 sm:pb-4" {
                    h2 class="text-base font-semibold sm:text-xl" id="toj-conflict-title" {
                        (t.s("save-conflict-title", "You have two saves"))
                    }
                    p class="mt-2 text-xs leading-relaxed sm:text-sm" style=(muted) {
                        (t.with(
                            "save-conflict-text-named",
                            "This device and your account each hold a different {{game}} save, and neither one contains the other — you played in both places. Pick the one to keep. The other is replaced and cannot be recovered.",
                            &[("game", &"Temple of Joy")],
                        ))
                    }
                }
                div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 sm:px-6 sm:pb-6" {
                    // Cards where there is room for both, a table where comparing would mean scrolling.
                    div class="hidden grid-cols-2 gap-3 [@media(min-width:26rem)_and_(min-height:30rem)]:grid" {
                        (one(Side::Cloud, cloud_title, t.s("save-conflict-cloud-note", "Follows you to every device."), &cloud))
                        (one(Side::Local, local_title, t.s("save-conflict-local-note", "Played here, signed out or offline."), &local))
                    }
                    div class="p-3 [@media(min-width:26rem)_and_(min-height:30rem)]:hidden" style=(subtle) {
                        table class="w-full border-collapse" {
                            thead {
                                tr {
                                    td {}
                                    th scope="col" class="pb-2 text-end text-xs font-semibold align-bottom" { (cloud_title) }
                                    th scope="col" class="pb-2 text-end text-xs font-semibold align-bottom" { (local_title) }
                                }
                            }
                            tbody {
                                (row(t.s("save-conflict-progress", "Progress"), &cloud.headline, &local.headline))
                                @for (a, b) in cloud.lines.iter().zip(&local.lines) {
                                    (row(a.0, &a.1, &b.1))
                                }
                                (row(saved, &ago(&t, cloud.saved_at, now), &ago(&t, local.saved_at, now)))
                            }
                        }
                        div class="mt-2.5 grid grid-cols-2 gap-2" {
                            (keep(Side::Cloud, cloud_title))
                            (keep(Side::Local, local_title))
                        }
                    }
                }
            }
        }
    }
}
