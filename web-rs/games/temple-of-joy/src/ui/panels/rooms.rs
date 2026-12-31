//! The rooms off the nave: the garden, the choir, the exchange and the book of hours.

use kit::{Html, T, html};

use super::{Memory, Msg, Row, doing, glyph, note, press, section, setting};
use crate::engine::data::{WORLD, good, seed, soil};
use crate::engine::minigames::{
    GARDEN_SIZE, backfire_chance, freshness, garden_effects, prayer_cost, refill_seconds, round, sow_cost, trend_of,
    unit_value, unlocked_plots,
};
use crate::engine::numbers::{fmt, format_duration, js_num, to_fixed};
use crate::engine::{Action, State};

/// `TempleButton`.
fn button(variant: &str, words: &str, press: String, disabled: bool) -> Html {
    html! {
        button type="button" class="toj-btn" data-variant=(variant) data-size="sm" data-do=(press) disabled[disabled] { (words) }
    }
}

/// A line of the garden's effects. A row reading "×1.00" says nothing, so it is not there.
fn effect(label: &str, value: f64) -> Html {
    if (value - 1.0).abs() < 0.0005 {
        return html! {};
    }
    setting(label, None, &["×", &to_fixed(value, 2)].concat())
}

pub fn garden(state: &State, t: &T) -> Html {
    let garden = &state.garden;
    let format = state.number_format.as_str();
    let jps = state.gross_jps();
    let grove = state.source_levels.of("grove");
    let open = unlocked_plots(grove);
    let effects = garden_effects(garden);
    let ripe = garden.plots.iter().filter(|p| p.seed.is_some() && p.growth >= 100.0).count();
    let selected = garden.selected.as_deref().and_then(seed);
    let cooling = garden.soil_cooldown > 0.0;
    let known = || WORLD.seeds.iter().filter(|s| garden.known.iter().any(|k| k == s.id.0));
    html! {
        (note(t.s("garden-note", "Plants grow in real time, whether or not this page is open. Mature plants standing next to each other sometimes make something new.")))
        div class="toj-beds" role="grid" aria-label=(t.s("garden-bed", "Garden bed")) {
            @for i in 0..GARDEN_SIZE {
                @let plot = garden.plots.get(i);
                @let is_open = open.contains(&i);
                @let sown = plot.and_then(|p| p.seed.as_deref()).and_then(seed);
                @let growth = plot.map_or(0.0, |p| round(p.growth));
                @let fresh = plot.map_or(100.0, |p| round(freshness(p, &garden.soil) * 100.0));
                @let ripe = growth >= 100.0;
                @let label = if !is_open {
                    t.s("plot-locked", "Locked — raise the Olive Grove with Manna").to_owned()
                } else if let Some(sown) = sown {
                    let name = sown.name.0;
                    if ripe && fresh < 100.0 {
                        t.with("plot-harvest-stale", "Harvest {{name}} — standing a while, worth {{percent}}%", &[("name", &name), ("percent", &js_num(fresh))]).into_owned()
                    } else if ripe {
                        t.with("plot-harvest", "Harvest {{name}}", &[("name", &name)]).into_owned()
                    } else {
                        t.with("plot-growing", "{{name}}, {{percent}}% grown — harvest early for less", &[("name", &name), ("percent", &js_num(growth.floor()))]).into_owned()
                    }
                } else if let Some(chosen) = selected {
                    t.with("plot-sow", "Sow {{name}}", &[("name", &chosen.name.0)]).into_owned()
                } else {
                    t.s("plot-empty", "Empty bed — choose a seed first").to_owned()
                };
                button type="button" class="toj-plot" role="gridcell" data-key=(i) disabled[!is_open]
                    data-ripe=[ripe.then_some("true")] data-stale=[(ripe && fresh < 100.0).then_some("true")]
                    data-bane=[(sown.and_then(|s| s.bane) == Some(true)).then_some("true")]
                    aria-label=(label) title=(label)
                    data-do=(doing(if sown.is_some() { Action::Harvest(i) } else { Action::Sow(i) })) {
                    @if let Some(sown) = sown {
                        span class="toj-plot-growth" style=(["height:", &js_num(growth.min(100.0)), "%"].concat()) aria-hidden="true" {}
                        // Seedlings are small and grow into their bed.
                        span class="toj-plot-seed" style=(["transform:scale(", &js_num(0.5 + (growth / 100.0).min(1.0) * 0.5), ")"].concat()) {
                            (glyph(&sown.icon))
                        }
                    }
                }
            }
        }
        div class="toj-toolbar" {
            span class="toj-panel-sub" { (t.count("garden-ripe", "{{count}} ripe", "{{count}} ripe", ripe as i64)) }
            (button(if ripe > 0 { "gold" } else { "plain" }, t.s("harvest-all", "Harvest all"), doing(Action::HarvestAll), ripe == 0))
        }
        (section(t.s("garden-seeds", "Seeds")))
        div class="toj-seedbar" {
            @for s in known() {
                @let cost = fmt(sow_cost(&s.id, jps), format);
                button type="button" class="toj-seed" data-key=(s.id.0)
                    aria-pressed=(if garden.selected.as_deref() == Some(s.id.0) { "true" } else { "false" })
                    title=([s.description.0, " — ", &cost].concat())
                    data-do=(doing(Action::SelectSeed(Some(s.id.0.to_owned())))) {
                    (glyph(&s.icon))
                    (s.name.0)
                    span class="toj-row-count" { (cost) }
                }
            }
        }
        (note(
            &t.count("garden-known", "{{known}} of {{total}} seed discovered.", "{{known}} of {{total}} seeds discovered.", WORLD.seeds.len() as i64)
                .replace("{{known}}", &garden.known.len().to_string())
                .replace("{{total}}", &WORLD.seeds.len().to_string()),
        ))
        (section(t.s("garden-soil", "Soil")))
        (note(&if cooling {
            t.with("soil-cooldown", "The ground can be turned again in {{time}}.", &[("time", &format_duration(garden.soil_cooldown / 1000.0))])
        } else {
            soil(&garden.soil).description.0.into()
        }))
        div class="toj-seedbar" {
            @for option in WORLD.soils.iter() {
                @let locked = grove < option.requires_level;
                @let title = if locked {
                    t.with("soil-locked", "Needs Grove level {{level}}", &[("level", &js_num(option.requires_level))])
                } else {
                    option.description.0.into()
                };
                button type="button" class="toj-seed" data-key=(option.id.0)
                    aria-pressed=(if garden.soil == option.id.0 { "true" } else { "false" })
                    disabled[locked || cooling] title=(title) data-do=(doing(Action::Till(option.id.0.to_owned()))) {
                    (glyph(&option.icon))
                    (option.name.0)
                }
            }
        }
        (section(t.s("garden-standing", "What is standing")))
        (effect(t.s("mult-jps", "Joy per second"), effects.jps_multiplier))
        (effect(t.s("mult-touch", "Per offering"), effects.touch_multiplier))
        (effect(t.s("mult-halos", "Halo frequency"), effects.halo_frequency))
        (effect(t.s("mult-manna", "Manna speed"), effects.manna_speed))
    }
}

pub fn choir(state: &State, memory: &Memory, t: &T) -> Html {
    let labels = [t.s("stall-0", "Nave"), t.s("stall-1", "Transept"), t.s("stall-2", "Apse")];
    let cooldown = state.choir.cooldown.ceil();
    let locked = cooldown > 0.0;
    let stalls: [Option<&str>; 3] =
        std::array::from_fn(|i| state.choir.stalls.get(i).and_then(Option::as_deref).filter(|s| !s.is_empty()));
    let saint = |id: &str| WORLD.saints.iter().find(|s| s.id.0 == id);
    html! {
        (note(&if locked {
            t.with("choir-cooldown", "The choir is mid-office. It can be re-seated in {{time}}.", &[("time", &format_duration(cooldown))])
        } else {
            t.s("choir-note", "The nave grants a saint their full strength, the transept half, the apse a quarter — penalties soften the same way. Re-seating costs a silence that grows each time.").into()
        }))
        div class="toj-stalls" {
            @for (index, label) in labels.iter().enumerate() {
                @let seated = stalls[index].and_then(saint);
                @let share = WORLD.stall_share.get(index).copied().unwrap_or_default();
                @let chosen = memory.choosing == Some(index);
                div class="toj-stall" data-filled=[seated.is_some().then_some("true")] {
                    span class="toj-stall-icon" { (glyph(seated.map_or("➕", |s| s.icon.0))) }
                    span class="toj-stall-body" {
                        span class="toj-stall-role" { (label) " · " (js_num(round(share * 100.0))) "%" }
                        span class="toj-stall-name" {
                            @if let Some(seated) = seated { (seated.name.0) } @else { (t.s("stall-empty", "Empty")) }
                        }
                        span class="toj-stall-effect" {
                            @if let Some(effect) = seated.and_then(|s| s.effects.get(index)) { (effect.description.0) }
                            @else { (t.s("stall-choose", "Nobody is singing here.")) }
                        }
                    }
                    (button(
                        if seated.is_some() { "quiet" } else { "plain" },
                        if chosen {
                            t.s("cancel", "Not yet")
                        } else if seated.is_some() {
                            t.s("replace", "Replace")
                        } else {
                            t.s("seat", "Seat")
                        },
                        press(Msg::Choose((!chosen).then_some(index))),
                        locked,
                    ))
                }
            }
        }
        @if let Some(stall) = memory.choosing {
            (section(&t.with("choir-pick", "Who sings in the {{stall}}?", &[("stall", &labels[stall.min(2)])])))
            @if stalls[stall.min(2)].is_some() {
                (Row {
                    key: "clear",
                    icon: Some(glyph("🚪")),
                    name: t.s("stall-clear", "Leave it empty"),
                    note: Some(html! { (t.s("stall-clear-note", "Costs the same silence as any other change.")) }),
                    press: Some(doing(Action::SeatSaint(stall, None))),
                    ..Row::default()
                }.draw())
            }
            @for s in WORLD.saints.iter() {
                @let seated = stalls.contains(&Some(s.id.0));
                (Row {
                    key: &s.id,
                    icon: Some(glyph(&s.icon)),
                    name: &format!("{} {}", s.name.0, s.epithet.0),
                    note: s.effects.get(stall).map(|e| html! { (e.description.0) }),
                    meta: seated.then(|| t.s("already-seated", "will move here").to_owned()),
                    press: Some(doing(Action::SeatSaint(stall, Some(s.id.0.to_owned())))),
                    ..Row::default()
                }.draw())
            }
        }
    }
}

fn trend(value: f64) -> Html {
    html! {
        span class="toj-trend" data-up=(if value >= 0.0 { "true" } else { "false" }) {
            (if value >= 0.0 { "▲" } else { "▼" }) " " (to_fixed(value.abs(), 1)) "%"
        }
    }
}

/// The prices as a line and a fill, scaled to their own least and most: which way it has been going.
fn sparkline(history: &[f64]) -> Html {
    let values: Vec<f64> = history.iter().copied().filter(|v| v.is_finite()).collect();
    if values.len() < 2 {
        return html! {};
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if max - min == 0.0 { 1.0 } else { max - min };
    let (width, height) = (100.0, 40.0);
    let coords: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let x = (i as f64 / (values.len() - 1) as f64) * width;
            let y = height - 4.0 - ((value - min) / span) * (height - 8.0);
            [to_fixed(x, 2), to_fixed(y, 2)].join(",")
        })
        .collect();
    let line = coords.join(" L");
    html! {
        svg viewBox="0 0 100 40" preserveAspectRatio="none" role="presentation" {
            path class="toj-chart-fill" d=(["M0,40 L", &line, " L100,40 Z"].concat()) {}
            path class="toj-chart-line" d=(["M", &line].concat()) vector-effect="non-scaling-stroke" {}
        }
    }
}

/// How many a desk button trades; 0 stands for all there is.
const DESK: [u32; 3] = [1, 10, 0];

pub fn exchange(state: &State, t: &T) -> Html {
    let format = state.number_format.as_str();
    let unit = unit_value(state.gross_jps());
    let lines: Vec<_> =
        WORLD.goods.iter().filter_map(|g| state.exchange.goods.get(&g.id).map(|line| (g.id.0, line))).collect();
    let Some(&(id, line)) = lines.iter().find(|(id, _)| *id == state.exchange.focus).or(lines.first()) else {
        return html! {};
    };
    let def = good(id);
    let capacity = state.good_capacity(id);
    let can_buy = state.joy >= line.price * unit && line.held < capacity;
    let held = js_num(line.held);
    html! {
        (note(t.s("exchange-note", "Prices move once a minute, awake or not. A unit is worth ten seconds of your rate, so the market scales with the temple rather than falling behind it.")))
        (section(&[def.map_or("", |d| d.name.0), " · ", def.map_or("", |d| d.symbol.0)].concat()))
        div class="toj-chart" { (sparkline(&line.history)) }
        div class="toj-toolbar" {
            span class="toj-panel-sub" {
                (t.with("exchange-price", "{{price}} · {{value}} joy", &[("price", &to_fixed(line.price, 2)), ("value", &fmt(line.price * unit, format))]))
                " " (trend(trend_of(line)))
            }
            span class="toj-panel-sub" {
                (t.with("exchange-held", "{{held}} / {{capacity}} held", &[("held", &held), ("capacity", &js_num(capacity))]))
            }
        }
        div class="toj-desk" {
            @for amount in DESK {
                @let word = if amount == 0 { t.s("max", "Max").to_owned() } else { amount.to_string() };
                @let units = if amount == 0 { capacity } else { f64::from(amount) };
                (button("plain", &t.with("buy-units", "Buy {{amount}}", &[("amount", &word)]), doing(Action::BuyGood(id.to_owned(), units)), !can_buy))
            }
            @for amount in DESK {
                @let word = if amount == 0 { t.s("all", "All").to_owned() } else { amount.to_string() };
                @let units = if amount == 0 { line.held } else { f64::from(amount) };
                (button(
                    if line.held > 0.0 { "gold" } else { "plain" },
                    &t.with("sell-units", "Sell {{amount}}", &[("amount", &word)]),
                    doing(Action::SellGood(id.to_owned(), units)),
                    line.held == 0.0,
                ))
            }
        }
        (section(t.s("exchange-floor", "The floor")))
        @for &(other, row) in &lines {
            @let def = good(other);
            (Row {
                key: other,
                icon: Some(html! { span class="toj-row-count" { (def.map_or("", |d| d.symbol.0)) } }),
                name: def.map_or("", |d| d.name.0),
                note: Some(trend(trend_of(row))),
                price: Some(html! { (to_fixed(row.price, 2)) }),
                meta: (row.held > 0.0).then(|| t.with("exchange-holding", "{{held}} held", &[("held", &js_num(row.held))]).into_owned()),
                affordable: other == id,
                press: Some(doing(Action::FocusGood(other.to_owned()))),
                ..Row::default()
            }.draw())
        }
        (setting(t.s("exchange-profit", "Taken in all time"), None, &fmt(state.exchange.lifetime_profit, format)))
    }
}

pub fn hours(state: &State, t: &T) -> Html {
    let hours = &state.hours;
    let level = state.source_levels.of("scriptorium");
    let mana = hours.mana.floor();
    let max_mana = hours.max_mana;
    // Seconds until full, which is what a player plans around.
    let full = ((max_mana - hours.mana) / max_mana) * refill_seconds(max_mana);
    let last = hours.last.as_ref().filter(|last| !last.outcome.is_empty());
    let filled = ((mana / max_mana) * 100.0).min(100.0);
    html! {
        div class="toj-toolbar" {
            span class="toj-panel-sub" { (glyph("🔮")) " " (js_num(mana)) " / " (js_num(max_mana)) }
            span class="toj-panel-sub" {
                @if mana >= max_mana { (t.s("mana-full", "Full — spend some")) }
                @else { (t.with("mana-full-in", "full in {{time}}", &[("time", &format_duration(full))])) }
            }
        }
        div class="toj-mana" {
            div class="toj-mana-fill" style=(["width:", &js_num(filled), "%"].concat()) {}
        }
        @if let Some(last) = last {
            p class="toj-panel-note" role="status" {
                (glyph(if last.good { "✨" } else { "🕯️" })) " " (last.outcome)
            }
        }
        (section(t.s("hours-prayers", "Prayers")))
        @for prayer in WORLD.prayers.iter() {
            @let id = prayer.id.0;
            @let cost = prayer_cost(id, max_mana);
            @let locked = level < prayer.requires_level;
            @let affordable = hours.mana >= cost;
            @let risk = backfire_chance(id, hours.said, state.rapture);
            (Row {
                key: id,
                icon: Some(glyph(&prayer.icon)),
                name: &prayer.name,
                note: Some(html! {
                    @if locked {
                        (t.with("prayer-locked", "Needs Scriptorium level {{level}}.", &[("level", &js_num(prayer.requires_level))]))
                    } @else {
                        (prayer.description.0)
                    }
                }),
                price: Some(html! { (js_num(cost)) " " (glyph("🔮")) }),
                meta: (!locked).then(|| {
                    t.with("prayer-risk", "{{percent}}% goes wrong", &[("percent", &js_num(round(risk * 100.0)))]).into_owned()
                }),
                affordable: affordable && !locked,
                press: Some(doing(Action::Pray(id.to_owned()))),
                disabled: locked || !affordable,
                label: Some(
                    t.with("say-prayer", "Say {{name}} for {{cost}} mana", &[("name", &prayer.name.0), ("cost", &js_num(cost))])
                        .into_owned(),
                ),
                ..Row::default()
            }.draw())
        }
        (section(t.s("hours-record", "The record")))
        (setting(
            t.s("prayers-said", "Prayers said"),
            Some(t.s("prayers-said-note", "Every prayer raises your mana ceiling and steadies your hand.")),
            &js_num(hours.said),
        ))
        (setting(t.s("prayers-backfired", "Answered otherwise"), None, &js_num(hours.backfired)))
    }
}
