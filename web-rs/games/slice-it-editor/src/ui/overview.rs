//! Under the timeline: the song at a glance (`DensityMinimap.tsx`), drawn as a picture of paths, and the row of where
//! players miss (`HeatRow.tsx`).

use std::fmt::Write;

use kit::{Html, act, html, use_t};

use super::Msg;
use super::timeline::PLAYHEAD_FRACTION;
use crate::editor::api_schemas::ChartMissesDto;
use crate::editor::chart_lint::nps_ceiling;
use crate::editor::overview::{clock_text, densest_stretches, density_bins, error_times};
use crate::editor::store::{BASE_PIXELS_PER_SECOND, EditorState};

/// A bar reaches the top at this many times the tier's ceiling.
const BAR_SCALE: f64 = 1.5;
/// Runs sampled before a rate is shown (`MIN_SAMPLED_RUNS`).
pub const MIN_SAMPLED_RUNS: f64 = 5.0;

pub fn minimap(state: &EditorState, view_height: f64) -> Html {
    let t = use_t("chart-overview");
    let Some(duration) = state.song.as_ref().map(|song| song.duration).filter(|d| *d > 0.0) else { return html! {} };
    let ceiling = nps_ceiling(state.active);
    let bins = density_bins(state.charts[state.active].notes.iter().map(|n| n.time), duration, ceiling);
    let (mut under, mut over, mut ticks) = (String::new(), String::new(), String::new());
    for (i, bin) in bins.iter().enumerate().filter(|(_, bin)| bin.count > 0) {
        let h = ((bin.count as f64 / (ceiling * BAR_SCALE)).min(1.0) * 36.0).max(2.0);
        let path = if bin.over { &mut over } else { &mut under };
        let _ = write!(path, "M{i} 40h.95v-{h:.1}h-.95z");
    }
    for time in error_times(&state.lint.findings, state.active) {
        let width = duration * 0.002;
        let x = (time - width / 2.0).clamp(0.0, (duration - width).max(0.0));
        let _ = write!(ticks, "M{x:.3} 0h{width:.3}v6h-{width:.3}z");
    }
    let percent = |time: f64| format!("{:.2}", (time / duration).clamp(0.0, 1.0) * 100.0);
    let pps = BASE_PIXELS_PER_SECOND * state.zoom;
    let window = (view_height > 0.0).then(|| {
        let from = (state.playhead - view_height * (1.0 - PLAYHEAD_FRACTION) / pps).max(0.0);
        let to = (state.playhead + view_height * PLAYHEAD_FRACTION / pps).min(duration);
        [percent(from), percent((to - from).max(0.0))]
    });
    let second = state.playhead.floor();
    let nps = bins.get((second.max(0.0) as usize).min(bins.len().saturating_sub(1))).map_or(0, |bin| bin.count);
    let value = t.with(
        "minimap-value",
        "{{time}} of {{total}}, {{nps}} notes per second",
        &[("time", &clock_text(second)), ("total", &clock_text(duration)), ("nps", &nps)],
    );
    let stretches = densest_stretches(&bins, 3, 5);
    html! {
        div data-key="minimap" role="slider" tabindex="0" aria-label=(t.s("minimap-label", "Song overview"))
            aria-valuemin="0" aria-valuemax=(duration.round()) aria-valuenow=(second) aria-valuetext=(value)
            data-pointer="minimap" data-keys="minimap" dir="ltr"
            class="relative hidden h-10 w-full shrink-0 cursor-pointer touch-none overflow-hidden rounded-site border border-[var(--slice-border)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--slice-text)] lg:block" {
            svg class="block h-full w-full bg-[var(--slice-shadow-dark)]" viewBox=(format!("0 0 {duration} 40"))
                preserveAspectRatio="none" aria-hidden="true" {
                path fill="var(--slice-primary)" d=(under) {}
                path fill="var(--slice-danger)" d=(over) {}
                path fill="var(--slice-danger)" d=(ticks) {}
            }
            @if let Some([left, width]) = window {
                div aria-hidden="true" class="pointer-events-none absolute top-0 h-full border border-[var(--slice-text)]"
                    style=(format!("left:{left}%;width:{width}%")) {}
            }
            div aria-hidden="true" class="pointer-events-none absolute top-0 h-full w-0.5 bg-[var(--slice-text)]"
                style=(format!("left:min({}%, 100% - 2px)", percent(state.playhead))) {}
        }
        div class="sr-only" {
            h2 { (t.s("minimap-summary-title", "Densest stretches")) }
            @if stretches.is_empty() {
                p { (t.s("minimap-summary-empty", "This difficulty has no notes yet.")) }
            } @else {
                ul {
                    @for stretch in &stretches {
                        li {
                            (t.with("minimap-summary-item", "{{from}} to {{to}}, {{notes}} notes", &[
                                ("from", &clock_text(stretch.start as f64)), ("to", &clock_text(stretch.end as f64)),
                                ("notes", &stretch.notes),
                            ]))
                        }
                    }
                }
            }
        }
    }
}

/// How often players miss, where it is known.
#[derive(Clone, Debug)]
pub enum Misses {
    Loading,
    Failed,
    Known(ChartMissesDto),
}

/// The tint of a bucket's rate (`heatStep`): 0 is nobody there.
fn heat_step(rate: Option<f64>) -> usize {
    match rate {
        None => 0,
        Some(rate) if rate < 0.1 => 1,
        Some(rate) if rate < 0.25 => 2,
        Some(rate) if rate < 0.5 => 3,
        Some(_) => 4,
    }
}

pub fn ratio_percent(rate: f64) -> f64 {
    f64::from(kit::js::round(rate.clamp(0.0, 1.0) * 100.0))
}

pub fn heat_row(misses: Option<&Misses>) -> Html {
    let t = use_t("chart-misses");
    let data = match misses {
        None => return html! {},
        Some(Misses::Loading) => return html! { span class="slice-skeleton mt-1 block h-5 w-full" {} },
        Some(Misses::Failed) => {
            return html! {
                p class="mt-1 text-[11px] text-slice-text-muted" {
                    (t.s("heat-unavailable", "Where players miss is not available right now"))
                }
            };
        }
        Some(Misses::Known(data)) => data,
    };
    if data.sampled_runs < MIN_SAMPLED_RUNS || data.buckets.is_empty() {
        return html! {};
    }
    const TINT: [&str; 5] = [
        "bg-slice-shadow-dark/20",
        "bg-slice-accent/20",
        "bg-slice-accent/40",
        "bg-slice-accent/65",
        "bg-slice-accent/90",
    ];
    let caption =
        t.with("heat-caption", "Where players miss, based on {{runs}} sampled runs", &[("runs", &data.sampled_runs)]);
    // One stop for the strip, on the first bucket anyone reached; the arrows move inside it.
    let stop = data.buckets.iter().position(|bucket| bucket.rate.is_some()).unwrap_or(0);
    html! {
        div class="shrink-0 pt-1 editor-arrive" data-key="heat" {
            div role="group" aria-label=(caption) class="relative flex h-5 gap-px" data-heat-row="" dir="ltr" {
                @for (i, bucket) in data.buckets.iter().enumerate() {
                    @let step = heat_step(bucket.rate);
                    @let (from, to) = (clock_text(bucket.from), clock_text(bucket.to));
                    @let label = match bucket.rate {
                        None => t.with("heat-bucket-empty", "{{from}} to {{to}}: no data",
                            &[("from", &from), ("to", &to)]),
                        Some(rate) => t.with("heat-bucket", "{{from}} to {{to}}: {{percent}}% missed",
                            &[("from", &from), ("to", &to), ("percent", &ratio_percent(rate))]),
                    };
                    button type="button" data-heat=(step) data-keys=(format!("heat:{i}")) aria-label=(label)
                        tabindex=(if i == stop { "0" } else { "-1" }) data-do=(act(&Msg::Seek(bucket.from)))
                        class={ "min-w-0 flex-1 rounded-sm " (TINT[step]) } {
                        span class="pointer-events-none absolute start-0 top-full z-10 whitespace-nowrap bg-slice-bg text-[11px] text-slice-text" {
                            (label)
                        }
                    }
                }
            }
            p class="mt-1 truncate text-[11px] tabular-nums text-slice-text-muted" { (caption) }
        }
    }
}
