//! The dialogs and the toasts (`TempleDialogs.tsx`, `VigilLedger.tsx`).

use kit::js::short;
use kit::{Html, T, act, html, use_t};

use super::Msg;
use super::panels::glyph;
use super::parts::Button;
use super::room::manna_left;
use crate::engine::data::{SOURCES, manna_kind};
use crate::engine::minigames::level_cost;
use crate::engine::numbers::{fmt, fmt_count, format_duration};
use crate::engine::{Action, State};

/// The scrim and the card. A press outside closes it, as `close` says.
fn scrim(key: &str, close: Msg, body: Html) -> Html {
    html! {
        div class="toj-scrim" data-key=(key) data-do=(act(&close)) {
            div class="toj-dialog" role="dialog" aria-modal="true" aria-labelledby="toj-dialog-title"
                data-do=(act(&Msg::Nothing)) {
                (body)
            }
        }
    }
}

fn title(words: &str) -> Html {
    html! { h2 class="toj-dialog-title" id="toj-dialog-title" { (words) } }
}

fn entry(name: &str, value: &str) -> Html {
    html! { li { span { (name) } strong { (value) } } }
}

fn doing(action: Action) -> String {
    act(&Msg::Do(action))
}

/// Which dialog is open, as what it closes by.
pub fn open(state: &State) -> Option<Action> {
    if state.show_vigil_dialog {
        Some(Action::ShowVigilDialog(false))
    } else if state.show_ascend_dialog {
        Some(Action::ShowAscendDialog(false))
    } else if state.show_manna_dialog {
        Some(Action::ShowMannaDialog(false))
    } else if state.show_reset_dialog {
        Some(Action::ShowResetDialog(false))
    } else {
        None
    }
}

pub fn view(state: &State, t: &T) -> Html {
    html! {
        @if state.show_vigil_dialog { (vigil(state, t)) }
        @if state.show_ascend_dialog { (ascend(state, t)) }
        @if state.show_manna_dialog { (manna(state, t)) }
        @if state.show_reset_dialog { (reset(t)) }
        (toasts(state))
    }
}

fn vigil(state: &State, t: &T) -> Html {
    let format = &state.number_format;
    let vigil = &state.vigil;
    let sinners = state.sinners.len();
    let ripe = state.garden.plots.iter().filter(|p| p.seed.is_some() && p.growth >= 100.0).count();
    let close = Msg::Close;
    scrim(
        "vigil",
        close,
        html! {
            div class="toj-dialog-body" {
                (title(t.s("vigil-title", "The night office")))
                p class="toj-dialog-text" {
                    (t.with("vigil-away", "The temple kept going for {{time}}.", &[("time", &format_duration(vigil.seconds))]))
                }
                p class="toj-dialog-figure" { "+" (fmt(vigil.joy, format)) }
                ul class="toj-dialog-list" {
                    @if sinners > 0 {
                        (entry(
                            &t.count("vigil-sinners", "{{count}} Sinner, holding", "{{count}} Sinners, holding", sinners as i64),
                            &fmt(vigil.sinner_joy, format),
                        ))
                    }
                    @if vigil.manna > 0.0 { (entry(t.s("vigil-manna", "Manna ripened"), &short(vigil.manna))) }
                    @if ripe > 0 { (entry(t.s("vigil-garden", "Plants ready to harvest"), &ripe.to_string())) }
                }
                (ledger(state))
                @if sinners > 0 {
                    p class="toj-dialog-text" style="margin-top:var(--toj-flow)" {
                        (t.s("vigil-sinner-note", "Everything the Sinners are holding comes back, multiplied, the moment you strike them."))
                    }
                }
            }
            div class="toj-dialog-actions" {
                (Button::new("gold", doing(Action::ShowVigilDialog(false))).draw(html! { (t.s("vigil-return", "Come back in")) }))
            }
        },
    )
}

/// `VigilLedger`: how the absence was counted.
fn ledger(state: &State) -> Html {
    let t = use_t("f-worlds");
    let vigil = &state.vigil;
    let (seconds, counted) = (vigil.seconds, vigil.counted.unwrap_or(0.0));
    if seconds <= 0.0 || counted <= 0.0 {
        return html! {};
    }
    let per_hour = fmt(vigil.joy / seconds * 3600.0, &state.number_format);
    let kept = [kit::js::round(vigil.efficiency.unwrap_or(0.0) * 100.0).to_string().as_str(), "%"].concat();
    html! {
        ul class="toj-dialog-list" {
            (entry(t.s("ledger-counted", "Time that earned income"), &format_duration(counted)))
            (entry(t.s("ledger-kept", "Share of your rate kept"), &kept))
            (entry(t.s("ledger-per-hour", "Gladness per hour away"), &per_hour))
            @if counted < seconds - 1.0 {
                (entry(t.s("ledger-capped", "Beyond the window, only the slow layers ran"), &format_duration(seconds - counted)))
            }
        }
    }
}

fn ascend(state: &State, t: &T) -> Html {
    let grace = state.ascension_grace();
    let slots = state.keepsake_slots();
    let levels = SOURCES.iter().fold(0.0, |sum, source| sum + state.source_levels.of(source.id.0));
    let carried = [short((state.keepsakes.len() as f64).min(slots)), " / ".into(), short(slots)].concat();
    let games = if state.keeps_minigames() { t.s("ascend-kept", "kept") } else { t.s("ascend-reset", "reset") };
    scrim(
        "ascend",
        Msg::Close,
        html! {
            div class="toj-dialog-body" {
                (title(t.s("ascend-title", "Let it go")))
                p class="toj-dialog-text" {
                    (t.s("ascend-text", "The temple, the blessings, everything you built this run — given back. What you receive for it never leaves you again."))
                }
                p class="toj-dialog-figure" { "+" (short(grace)) " " (glyph("☁️")) }
                ul class="toj-dialog-list" {
                    (entry(t.s("ascend-kept-levels", "Manna levels kept"), &short(levels)))
                    (entry(t.s("ascend-kept-blessings", "Blessings carried"), &carried))
                    (entry(t.s("ascend-kept-minigames", "Garden, choir, market, book"), games))
                    (entry(t.s("ascend-total", "Grace after"), &short(state.grace + grace)))
                }
            }
            div class="toj-dialog-actions" {
                (Button::new("quiet", doing(Action::ShowAscendDialog(false))).draw(html! { (t.s("cancel", "Not yet")) }))
                (Button::new("gold", doing(Action::Ascend)).draw(html! { (t.s("ascend-confirm", "Let it all go")) }))
            }
        },
    )
}

/// Spending manna: a decision made once in twenty hours, so it interrupts.
fn manna(state: &State, t: &T) -> Html {
    let held = state.manna.held;
    let kind = manna_kind(&state.manna.kind);
    let next = t.with(
        "manna-next",
        "Next: {{kind}}, in {{time}}.",
        &[("kind", &kind.name.0), ("time", &format_duration(manna_left(state)))],
    );
    scrim(
        "manna",
        Msg::Close,
        html! {
            div class="toj-dialog-body" {
                (title(t.s("manna-title", "Manna")))
                p class="toj-dialog-text" {
                    (t.s("manna-text", "It ripens on its own, roughly once a day, and nothing you do with joy will hurry it. Spend it raising a source: +1% output per level, forever, through every ascension."))
                }
                p class="toj-dialog-figure" { (short(held)) " " (glyph("🍞")) }
                p class="toj-dialog-text" { (next) " " (kind.note.0) }
                ul class="toj-dialog-list" {
                    (entry(t.s("manna-gathered", "Gathered, all time"), &short(state.manna.gathered)))
                }
                div style="margin-top:var(--toj-flow)" {
                    @for source in SOURCES.iter() {
                        @let level = state.source_levels.of(source.id.0);
                        @let owned = state.sources.of(source.id.0);
                        @if owned > 0.0 || level > 0.0 {
                            @let cost = level_cost(level);
                            @let affordable = held >= cost;
                            button type="button" class="toj-row" data-key=(source.id.0)
                                data-affordable=[affordable.then_some("true")] data-do=(doing(Action::Level(source.id.0.into())))
                                disabled[!affordable] {
                                span class="toj-row-icon" {
                                    (glyph(source.icon.0))
                                    @if owned > 0.0 { span class="toj-row-owned" aria-hidden="true" { (fmt_count(owned)) } }
                                }
                                span class="toj-row-body" {
                                    span class="toj-row-name" { (source.name.0) }
                                    span class="toj-row-note" {
                                        @if source.minigame.is_some() && level == 0.0 {
                                            (t.s("raise-opens", "Raising this opens something."))
                                        } @else {
                                            (t.with("raise-level", "Level {{level}} · +{{percent}}% output",
                                                &[("level", &short(level)), ("percent", &short(level))]))
                                        }
                                    }
                                }
                                span class="toj-row-meta" {
                                    span class="toj-row-price" { (short(cost)) " " (glyph("🍞")) }
                                }
                            }
                        }
                    }
                }
            }
            div class="toj-dialog-actions" {
                (Button::new("plain", doing(Action::ShowMannaDialog(false))).draw(html! { (t.s("close", "Close")) }))
            }
        },
    )
}

/// The one action that takes something away for good.
fn reset(t: &T) -> Html {
    scrim(
        "reset",
        Msg::Close,
        html! {
            div class="toj-dialog-body" {
                (title(t.s("reset-title", "Empty the temple")))
                p class="toj-dialog-text" {
                    (t.s("reset-text-anywhere", "Every source, every blessing, every trophy, all your Grace and every ascension — deleted, on this device and on your account if you have one. There is no way back and no Grace for it. The temple opens again as if you had never been."))
                }
            }
            div class="toj-dialog-actions" {
                (Button::new("quiet", doing(Action::ShowResetDialog(false))).draw(html! { (t.s("reset-keep", "Keep playing")) }))
                (Button::new("danger", act(&Msg::Reset)).draw(html! {
                    (glyph("🗑️")) (t.s("reset-confirm", "Delete everything"))
                }))
            }
        },
    )
}

fn toasts(state: &State) -> Html {
    let shown = &state.notices[state.notices.len().saturating_sub(4)..];
    html! {
        @if !shown.is_empty() {
            div class="toj-toasts" data-key="toasts" aria-live="polite" {
                @for notice in shown {
                    button type="button" class="toj-toast" data-key=(["notice-", &short(notice.id)].concat())
                        data-kind=(notice.kind) data-do=(doing(Action::DismissNotice(notice.id))) {
                        span class="toj-toast-icon" { (glyph(if notice.icon.is_empty() { "✨" } else { &notice.icon })) }
                        span {
                            span class="toj-toast-title" { (notice.title) }
                            @if let Some(body) = notice.body.as_deref().filter(|body| !body.is_empty()) {
                                span class="toj-toast-body" { (body) }
                            }
                        }
                    }
                }
            }
        }
    }
}
