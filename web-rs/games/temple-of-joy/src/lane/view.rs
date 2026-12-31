//! The overlay's markup: `BowlOverlay.tsx`, with its classes, so the temple's sheet serves it.

use kit::js::round;
use kit::{Html, act, html, use_t};
use serde::Serialize;

use super::alley::{Lane, Msg, Phase};
use super::geometry::PINS;

/// `bowlMultiplier` as `toFixed(2)` writes it: ×1 to ×4 in tenths of the rack.
fn multiplier(down: u32) -> String {
    let hundredths = 100 + 30 * down.min(10);
    let cents = (100 + hundredths % 100).to_string();
    [(hundredths / 100).to_string().as_str(), ".", &cents[1..]].concat()
}

/// The Twemoji picture of a glyph, as `components/ui/emoji.tsx` draws it.
fn glyph(code: &str, emoji: &str) -> Html {
    let src = ["https://cdn.jsdelivr.net/gh/jdecked/twemoji@16.0.1/assets/svg/", code, ".svg"].concat();
    html! {
        img src=(src) alt=(emoji) aria-hidden="true" draggable="false" loading="lazy" decoding="async"
            style="display:inline-block;width:1em;height:1em;vertical-align:-0.125em";
    }
}

impl Lane {
    /// The whole dialog. `wrap` makes the game's message of the lane's; `hour` is `formatDuration(3600)` and `minutes`
    /// the boost's length.
    pub fn overlay<M: Serialize>(&self, wrap: impl Fn(Msg) -> M, hour: &str, minutes: i64) -> Html {
        let t = use_t("c-temple-of-joy");
        let press = |msg: Msg| act(&wrap(msg));
        let rolling = self.phase == Phase::Rolling;
        let down = self.down();
        let standing = PINS as u32 - down;
        let times = multiplier(down);
        let sub = t
            .count(
                "bowl-sub",
                "One frame a day. Every pin is worth more rate for {{minutes}} minute — and your hands are still until it ends.",
                "One frame a day. Every pin is worth more rate for {{minutes}} minutes — and your hands are still until it ends.",
                minutes,
            )
            .replace("{{minutes}}", &minutes.to_string());
        let status = match self.phase {
            Phase::Rolling => t.s("bowl-status-rolling", "Rolling…").into(),
            Phase::Between => t.with(
                "bowl-status-between",
                "Ball one: {{down}} down, {{standing}} standing. One ball left.",
                &[("down", &self.first_ball), ("standing", &standing)],
            ),
            Phase::Done if down >= PINS as u32 => {
                t.with("bowl-status-clean", "All ten. Joy ×{{multiplier}} for the hour.", &[("multiplier", &times)])
            }
            Phase::Done if down > 0 => t.with(
                "bowl-status-count",
                "{{down}} down. Joy ×{{multiplier}} for the hour.",
                &[("down", &down), ("multiplier", &times)],
            ),
            Phase::Done => t.s("bowl-status-gutter", "Nothing down. No boost — but your hands stay free.").into(),
            Phase::Aim if self.swing_armed => t.with(
                "bowl-status-swing",
                "Ball {{ball}} of {{balls}}. Wind back and swing the phone.",
                &[("ball", &self.ball), ("balls", &2)],
            ),
            Phase::Aim => t.with(
                "bowl-status-aim",
                "Ball {{ball}} of {{balls}}. Set your line and roll.",
                &[("ball", &self.ball), ("balls", &2)],
            ),
        };
        let phase = match self.phase {
            Phase::Aim => "aim",
            Phase::Rolling => "rolling",
            Phase::Between => "between",
            Phase::Done => "done",
        };
        let hint = match self.phase {
            Phase::Aim | Phase::Between if self.swing_armed => t.s("bowl-hint-swing", "Swing the phone to roll"),
            Phase::Aim | Phase::Between => t.s("bowl-hint", "Swipe up the lane to roll"),
            _ => "",
        };
        let percent = |v: f64| round(v.abs() * 100.0);
        let aim = if self.aim.abs() < 0.06 {
            t.s("bowl-aim-centre", "Down the middle").into()
        } else if self.aim < 0.0 {
            t.with("bowl-aim-left", "{{percent}}% left", &[("percent", &percent(self.aim))])
        } else {
            t.with("bowl-aim-right", "{{percent}}% right", &[("percent", &percent(self.aim))])
        };
        let power = [round(self.power * 100.0).to_string().as_str(), "%"].concat();
        let spin = if self.spin.abs() < 0.06 {
            t.s("bowl-spin-none", "Straight").into()
        } else if self.spin < 0.0 {
            t.with("bowl-spin-left", "Curving left, {{percent}}%", &[("percent", &percent(self.spin))])
        } else {
            t.with("bowl-spin-right", "Curving right, {{percent}}%", &[("percent", &percent(self.spin))])
        };
        let dial = |label: &str, value: f64, min: &str, readout: &str, input: String| {
            html! {
                label class="toj-bowl-dial" {
                    span class="toj-bowl-dial-label" { (label) }
                    input type="range" class="toj-slider" min=(min) max="1" step="0.02" value=(kit::js::short(value))
                        aria-valuetext=(readout) data-input=(input) data-change=(press(Msg::Tick));
                    span class="toj-bowl-dial-value" { (readout) }
                }
            }
        };
        let value = || "$value".to_owned();
        let rack: [&[usize]; 4] = [&[6, 7, 8, 9], &[3, 4, 5], &[1, 2], &[0]];
        html! {
            div class="glass-scrim fixed inset-0 z-50 toj-bowl-scrim" data-slot="dialog-overlay" {}
            div class="surface-overlay fixed left-1/2 top-1/2 z-50 max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-[46rem] -translate-x-1/2 -translate-y-1/2 flex flex-col gap-0 overflow-visible rounded-none border-0 bg-transparent p-0 text-site-text shadow-none sm:w-full sm:gap-6 sm:p-6"
                data-slot="dialog-content" data-liquid-material="off" data-dialog-shell="bare" data-key="toj-bowl"
                role="dialog" aria-modal="true" aria-labelledby="toj-bowl-title" aria-describedby="toj-bowl-status" {
                div class="toj-bowl-card" {
                    header class="toj-bowl-head" {
                        div {
                            h2 class="toj-bowl-title" id="toj-bowl-title" { (t.s("bowl-title", "The Lane")) }
                            p class="toj-bowl-sub" { (sub) }
                        }
                        // First in the dialog, so the keyboard lands on it and not on a slider.
                        button type="button" data-variant="quiet" data-size="sm" class="toj-btn" disabled[rolling]
                            data-do=(press(Msg::Leave)) { (t.s("bowl-leave", "Leave the lane")) }
                    }
                    div class="toj-bowl-view" data-phase=(phase) data-down=(press(Msg::Down)) style="touch-action:none" {
                        canvas data-canvas="lane" data-key="toj-lane" aria-hidden="true" {}
                        span class="toj-bowl-aim" style=(["--toj-aim:", &kit::js::short(self.aim)].concat())
                            aria-hidden="true" {}
                        span class="toj-bowl-power" aria-hidden="true" {
                            span class="toj-bowl-power-fill"
                                style=(["--toj-power:", &kit::js::short(self.power)].concat()) {}
                        }
                        p class="toj-bowl-hint" aria-hidden="true" { (hint) }
                    }
                    div class="toj-bowl-rack" role="img"
                        aria-label=(t.with("bowl-rack", "{{standing}} pins standing", &[("standing", &standing)])) {
                        @for row in rack {
                            span class="toj-bowl-row" {
                                @for &pin in row {
                                    span class="toj-bowl-pin" data-down=[(!self.standing[pin]).then_some("true")] {}
                                }
                            }
                        }
                    }
                    p class="toj-bowl-status" id="toj-bowl-status" role="status" aria-live="polite" { (status) }
                    @if self.phase == Phase::Done {
                        div class="toj-bowl-actions toj-bowl-foot" {
                            button type="button" data-variant="gold" data-size="md" data-ready="true" class="toj-btn"
                                data-do=(press(Msg::Bank)) {
                                (glyph("1f3b3", "🎳"))
                                @if down > 0 {
                                    (t.with("bowl-take", "Take the hour at ×{{multiplier}}", &[("multiplier", &times)]))
                                } @else {
                                    (t.s("bowl-take-none", "Rack them up and go home"))
                                }
                            }
                            p class="toj-bowl-note" {
                                @if down > 0 {
                                    (t.with(
                                        "bowl-take-note",
                                        "For the next {{time}} the globes stay here. No offerings by hand — the rate does the work.",
                                        &[("time", &hour)],
                                    ))
                                } @else {
                                    (t.s("bowl-none-note", "The lane shuts for a day either way. Better luck tomorrow."))
                                }
                            }
                        }
                    } @else {
                        fieldset class="toj-bowl-controls" disabled[rolling] {
                            legend class="toj-sr" { (t.s("bowl-controls", "Set the roll")) }
                            (dial(t.s("bowl-aim", "Line"), self.aim, "-1", &aim, press(Msg::Aim(value()))))
                            (dial(t.s("bowl-power", "Power"), self.power, "0", &power, press(Msg::Power(value()))))
                            (dial(t.s("bowl-spin", "Hook"), self.spin, "-1", &spin, press(Msg::Spin(value()))))
                        }
                        div class="toj-bowl-throw toj-bowl-foot" {
                            button type="button" data-variant="gold" data-size="md" data-ready=[(!rolling).then_some("true")]
                                class="toj-btn" disabled[rolling] data-do=(press(Msg::Roll)) {
                                @if self.phase == Phase::Between {
                                    (t.s("bowl-roll-again", "Roll the second ball"))
                                } @else {
                                    (t.s("bowl-roll", "Roll"))
                                }
                            }
                            @if self.swingable {
                                button type="button" data-variant=(if self.swing_armed { "gold" } else { "plain" })
                                    data-size="md" class="toj-btn" aria-pressed=(if self.swing_armed { "true" } else { "false" })
                                    disabled[rolling] data-do=(press(Msg::Arm)) {
                                    (glyph("1f93e", "🤾"))
                                    @if self.swing_armed {
                                        (t.s("bowl-swing-armed", "Swing now"))
                                    } @else {
                                        (t.s("bowl-swing", "Swing to bowl"))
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
