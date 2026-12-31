//! What is bought: the sources, the blessings and the Ladder.

use kit::{Html, T, html};

use super::{BLESSINGS_PAGE, Memory, Row, doing, empty, glyph, more, note, section, segments, setting};
use crate::engine::data::{LEGACY, SOURCES, WORLD, globe};
use crate::engine::minigames::{level_cost, round};
use crate::engine::numbers::{fmt, fmt_count, format_time_to, js_num, share_percent, to_fixed};
use crate::engine::rules::{legacy_tiers, max_affordable, source_cost_n};
use crate::engine::state::BuyQty;
use crate::engine::{Action, State};

const QUANTITIES: [(BuyQty, &str); 4] =
    [(BuyQty::One, "×1"), (BuyQty::Ten, "×10"), (BuyQty::Hundred, "×100"), (BuyQty::Max, "Max")];

/// `in {{time}}`.
fn in_time(t: &T, wait: &str) -> String {
    t.with("in-time", "in {{time}}", &[("time", &wait)]).into_owned()
}

/// The summary of what is held, above the shop.
fn holdings(state: &State, t: &T, from_sources: f64, jps: f64) -> Html {
    let total = state.total_sources();
    if total == 0.0 {
        return html! {};
    }
    let kinds = SOURCES.iter().filter(|source| state.sources.of(&source.id) > 0.0).count();
    let levels = state.total_levels();
    // What share of the rate on the counter the sources account for; the rest is the multipliers.
    let share = if jps > 0.0 { share_percent(from_sources, jps) } else { None };
    let figure = |value: &str, label: &str| {
        html! {
            div class="toj-figure" {
                b class="toj-figure-value" { (value) }
                span class="toj-figure-label" { (label) }
            }
        }
    };
    html! {
        div class="toj-holdings-strip" {
            (figure(&fmt_count(total), &t.with("holdings-total-kinds", "owned · {{kinds}} kinds", &[("kinds", &kinds)])))
            (figure(
                &[fmt(from_sources, &state.number_format).as_str(), "/s"].concat(),
                &match &share {
                    Some(percent) => t.with("holdings-rate-of", "{{percent}}% of your rate", &[("percent", percent)]).into_owned(),
                    None => t.s("holdings-rate", "from sources").to_owned(),
                },
            ))
            @if levels > 0.0 {
                (figure(&js_num(levels), t.s("holdings-levels", "Manna levels")))
            }
        }
    }
}

/// The globe on offer, once it is near.
fn globe_row(state: &State, memory: &Memory, t: &T) -> Html {
    if !state.globe_visible() {
        return html! {};
    }
    let held = state.globe_count();
    let next = globe(held + 1.0);
    let name = next.map_or("", |g| g.name.0);
    let cost_joy = state.globe_cost();
    let cost = fmt(cost_joy, &state.number_format);
    let affordable = state.globe_affordable();
    let wait = format_time_to(cost_joy, state.joy, state.jps());
    let turning = || t.with("globes-held", "{{held}} of 8 turning", &[("held", &js_num(held))]).into_owned();
    let row = Row {
        key: "globe",
        class: "toj-row-globe",
        icon: Some(glyph("🔮")),
        name,
        note: Some(html! { (next.map_or("", |g| g.tagline.0)) }),
        price: Some(html! { (cost) }),
        meta: Some(if affordable || wait.is_empty() { turning() } else { in_time(t, &wait) }),
        affordable,
        flash: memory.lit("globe"),
        press: Some(doing(Action::BuyGlobe)),
        disabled: !affordable,
        label: Some(
            t.with(
                "globes-buy",
                "Buy {{name}} for {{cost}} joy — every globe is ×1.5 joy per second",
                &[("name", &name), ("cost", &cost)],
            )
            .into_owned(),
        ),
        ..Row::default()
    };
    html! {
        p class="toj-section" { (t.s("globes-heading", "The globes")) }
        (row.draw())
        (note(&t.with(
            "globes-note",
            "Every globe past the first is ×1.5 joy per second and ×1.25 by hand, and takes a share of your sources onto its own surface. Yours are worth ×{{current}} right now.",
            &[("current", &to_fixed(state.globe_multiplier(), 2))],
        )))
    }
}

pub fn sources(state: &State, memory: &mut Memory, t: &T, now: f64) -> Html {
    let shown: Vec<_> = SOURCES.iter().filter(|source| state.source_visible(&source.id)).collect();
    if shown.is_empty() {
        return empty(t.s("sources-empty", "Tap the altar. Joy comes before comfort."));
    }
    let format = state.number_format.as_str();
    let jps = state.jps();
    let best = memory.best(state, now).filter(|best| !best.blessing).map(|best| best.id);
    // Over all the sources, not the rate: the shares have to add to a hundred.
    let outputs: Vec<(&str, f64)> = SOURCES.iter().map(|s| (s.id.0, state.source_jps(&s.id))).collect();
    let from_sources = outputs.iter().fold(0.0, |sum, (_, jps)| sum + jps);
    let raising = state.level_mode;
    html! {
        (holdings(state, t, from_sources, jps))
        div class="toj-toolbar" {
            @if raising {
                span class="toj-panel-sub" { (glyph("🍞")) " " (t.s("mode-raise", "Spending Manna")) }
            } @else {
                (segments(t.s("buy-quantity", "Buy quantity"), QUANTITIES.map(|(qty, label)| {
                    (label.to_owned(), qty == state.buy_qty, doing(Action::SetBuyQty(qty)))
                })))
            }
            button type="button" class="toj-segment" aria-pressed=(if raising { "true" } else { "false" })
                data-do=(doing(Action::SetLevelMode(!raising))) {
                (glyph("🍞")) " " (t.s("raise-mode", "Raise"))
            }
        }
        @if raising {
            (note(t.s("raise-note", "Manna raises a source permanently: +1% output per level, and it survives every ascension. Levelling the Grove, Almshouse, Sanctuary and Scriptorium opens what is behind them.")))
        } @else {
            (globe_row(state, memory, t))
        }
        @for def in shown {
            @let id = def.id.0;
            @let owned = state.sources.of(id);
            @let owned_label = fmt_count(owned);
            @if raising {
                (raise_row(state, memory, t, def, owned, &owned_label))
            } @else {
                @let count = match state.buy_qty {
                    BuyQty::Max => max_affordable(id, owned, state.joy),
                    _ => state.buy_count(id),
                };
                @let cost_joy = source_cost_n(id, owned, count.max(1.0));
                @let cost = fmt(cost_joy, format);
                @let affordable = state.joy >= cost_joy && count > 0.0;
                @let wait = format_time_to(cost_joy, state.joy, jps);
                @let output = outputs.iter().find(|(had, _)| *had == id).map_or(0.0, |(_, jps)| *jps);
                // Below a tenth of a percent the share is noise on a shop row.
                @let share = share_percent(output, from_sources).filter(|share| share != "<0.1");
                (Row {
                    key: id,
                    icon: Some(glyph(&def.icon)),
                    owned: (owned > 0.0).then_some(owned_label.as_str()),
                    name: &def.name,
                    note: Some(html! {
                        @if owned > 0.0 {
                            @let rate = fmt(output, format);
                            @if let Some(percent) = &share {
                                (t.with("source-output-share", "{{rate}}/s · {{percent}}% of your rate", &[("rate", &rate), ("percent", percent)]))
                            } @else {
                                (t.with("source-output", "making {{rate}} joy per second", &[("rate", &rate)]))
                            }
                        } @else {
                            (def.tagline.0)
                        }
                    }),
                    price: Some(html! { (cost) }),
                    meta: (!wait.is_empty()).then(|| in_time(t, &wait)),
                    affordable,
                    recommended: best == Some(id),
                    flash: memory.lit(id),
                    press: Some(doing(Action::Buy(id.to_owned()))),
                    disabled: !affordable,
                    label: Some(
                        t.count("buy-source", "Buy {{count}} {{name}} for {{cost}} joy", "Buy {{count}} {{name}} for {{cost}} joy", count.max(1.0) as i64)
                            .replace("{{name}}", &def.name)
                            .replace("{{cost}}", &cost),
                    ),
                    ..Row::default()
                }.draw())
            }
        }
    }
}

/// The same row while Manna is being spent.
fn raise_row(
    state: &State,
    memory: &Memory,
    t: &T,
    def: &crate::engine::data::Source,
    owned: f64,
    owned_label: &str,
) -> Html {
    let id = def.id.0;
    let level = state.source_levels.of(id);
    let cost = level_cost(level);
    let can = state.manna.held >= cost;
    let level_words = js_num(level);
    let raised = ["raise-", id].concat();
    Row {
        key: id,
        icon: Some(glyph(&def.icon)),
        owned: (owned > 0.0).then_some(owned_label),
        name: &def.name,
        note: Some(html! {
            @if level > 0.0 {
                span class="toj-pips" aria-hidden="true" {
                    @for _ in 0..level.min(12.0) as usize { span class="toj-pip" {} }
                }
            }
            " "
            @if def.minigame.is_some() && level == 0.0 {
                (t.s("raise-opens", "Raising this opens something."))
            } @else {
                (t.with("raise-level", "Level {{level}} · +{{percent}}% output", &[("level", &level_words), ("percent", &level_words)]))
            }
        }),
        price: Some(html! { (js_num(cost)) " 🍞" }),
        meta: Some(t.with("owned-count", "{{owned}} owned", &[("owned", &owned_label)]).into_owned()),
        affordable: can,
        flash: memory.lit(&raised),
        press: Some(doing(Action::Level(id.to_owned()))),
        disabled: !can,
        label: Some(
            t.with("raise-source", "Raise {{name}} for {{cost}} manna", &[("name", &def.name.0), ("cost", &js_num(cost))])
                .into_owned(),
        ),
        ..Row::default()
    }
    .draw()
}

/// `blessingFilterLabels`: a kind's word on its filter.
fn filter_label<'a>(t: &T, kind: &str, english: &'a str) -> &'a str {
    match kind {
        "all" => t.of("filter-all", "All"),
        "source" => t.of("filter-source", "Sources"),
        "touch" => t.of("filter-touch", "Touch"),
        "cherub" => t.of("filter-cherub", "Cherubim"),
        "synergy" => t.of("filter-synergy", "Synergy"),
        "halo" => t.of("filter-halo", "Halos"),
        "rapture" => t.of("filter-rapture", "Rapture"),
        "rite" => t.of("filter-rite", "Rites"),
        "grace" => t.of("filter-grace", "Grace"),
        _ => english,
    }
}

pub fn blessings(state: &State, memory: &mut Memory, t: &T, now: f64) -> Html {
    let filter = state.blessing_filter.as_str();
    let jps = state.jps();
    let best = memory.best(state, now).filter(|best| best.blessing).map(|best| best.id);
    let offered = state.available_blessings();
    let rows: Vec<_> = offered.into_iter().filter(|b| filter == "all" || b.kind.0 == filter).collect();
    let limit = BLESSINGS_PAGE * (memory.pages + 1);
    html! {
        div class="toj-toolbar" {
            (segments(t.s("blessing-filter", "Blessing kind"), WORLD.blessing_kinds.iter().map(|kind| {
                (
                    filter_label(t, &kind.id, &kind.label).to_owned(),
                    kind.id.0 == filter,
                    doing(Action::SetBlessingFilter(kind.id.0.to_owned())),
                )
            })))
        }
        @if rows.is_empty() {
            (empty(t.s("blessings-empty", "Nothing on offer. Build something, and something will be.")))
        } @else {
            @for b in rows.iter().take(limit) {
                @let id = b.id.0;
                @let cost = fmt(b.cost, &state.number_format);
                @let affordable = state.joy >= b.cost;
                @let wait = format_time_to(b.cost, state.joy, jps);
                (Row {
                    key: id,
                    icon: Some(glyph(&b.icon)),
                    name: &b.name,
                    note: Some(html! { (b.flavor.0) }),
                    price: Some(html! { (cost) }),
                    // Not through `t()` in React either.
                    meta: (!affordable && !wait.is_empty()).then(|| ["in ", &wait].concat()),
                    affordable,
                    recommended: best == Some(id),
                    flash: memory.lit(id),
                    press: Some(doing(Action::BuyBlessing(id.to_owned()))),
                    disabled: !affordable,
                    label: Some(t.with("buy-blessing", "Buy {{name}} for {{cost}} joy", &[("name", &b.name.0), ("cost", &cost)]).into_owned()),
                    ..Row::default()
                }.draw())
            }
        }
        (more(limit, rows.len()))
    }
}

/// `ladderTierLabels`.
fn tier_label(t: &T, tier: u32) -> String {
    match tier {
        0 => t.s("ladder-tier-0", "The First Rung"),
        1 => t.s("ladder-tier-1", "Communion — turning Grace into rate"),
        2 => t.s("ladder-tier-2", "What you carry with you"),
        3 => t.s("ladder-tier-3", "What happens while you are gone"),
        4 => t.s("ladder-tier-4", "The slow bread"),
        5 => t.s("ladder-tier-5", "Providence"),
        6 => t.s("ladder-tier-6", "Plain multipliers"),
        _ => return t.with("ladder-tier-unknown", "Tier {{tier}}", &[("tier", &tier)]).into_owned(),
    }
    .to_owned()
}

pub fn ladder(state: &State, memory: &Memory, t: &T) -> Html {
    let format = state.number_format.as_str();
    let share = LEGACY
        .iter()
        .filter(|rung| state.has_legacy(&rung.id))
        .filter_map(|rung| rung.grace_share)
        .fold(0.0, |sum, share| sum + share);
    let waiting = state.ascension_grace();
    let keepsakes = state.keepsake_slots();
    html! {
        (note(&if share == 0.0 {
            t.s("ladder-warn", "Grace does nothing until a Communion rung unlocks it. Buy First Communion before anything else.").into()
        } else {
            let counted = share.min(1.0);
            t.with(
                "ladder-share",
                "{{percent}}% of your Grace counts, for +{{bonus}}% to everything, permanently.",
                &[("percent", &js_num(round(counted * 100.0))), ("bonus", &to_fixed(counted * state.grace, 0))],
            )
        }))
        (setting(
            t.s("grace-held", "Grace held"),
            Some(&t.with("grace-spent", "{{spent}} spent on the Ladder so far.", &[("spent", &js_num(state.grace_spent))])),
            &fmt(state.grace, format),
        ))
        @if waiting > 0.0 {
            (setting(
                t.s("grace-waiting", "Grace waiting"),
                Some(t.s("grace-waiting-note", "Yours the moment you ascend.")),
                &["+", &fmt(waiting, format)].concat(),
            ))
        }
        @if keepsakes > 0.0 {
            (setting(t.s("keepsake-slots", "Blessings you may carry"), None, &js_num(keepsakes)))
        }
        @for tier in legacy_tiers() {
            @let rungs: Vec<_> = LEGACY.iter().filter(|rung| rung.tier == tier && state.legacy_visible(&rung.id)).collect();
            @if !rungs.is_empty() {
                div data-key=(tier) {
                    (section(&tier_label(t, tier)))
                    @for rung in rungs {
                        @let id = rung.id.0;
                        @let owned = state.has_legacy(id);
                        @let affordable = state.legacy_affordable(id);
                        (Row {
                            key: id,
                            class: "toj-rung",
                            icon: Some(glyph(&rung.icon)),
                            name: &rung.name,
                            note: Some(html! { (rung.description.0) }),
                            price: Some(if owned {
                                html! { "✓" }
                            } else {
                                html! { (fmt(rung.cost, format)) " " (glyph("☁️")) }
                            }),
                            affordable,
                            flash: memory.lit(id),
                            press: (!owned).then(|| doing(Action::BuyLegacy(id.to_owned()))),
                            disabled: owned || !affordable,
                            ..Row::default()
                        }.draw())
                    }
                }
            }
        }
    }
}
