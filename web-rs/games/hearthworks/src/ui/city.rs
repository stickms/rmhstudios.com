//! The town panel and the line over the city tools (`CityPanel.tsx`). The tax slider is the browser's own range.

use kit::{Html, act, html};

use super::art::icon;
use super::words::{event_text, milestone_text, signed, t, tax_effect, unlock_name};
use super::{Msg, Town};
use crate::engine::city::{milestone_progress, next_step};
use crate::engine::city_commands::{MAX_TAX_RATE, MIN_TAX_RATE};
use crate::engine::data::{MILESTONES, Milestone};
use crate::engine::math::round;

fn step_text(step: &str) -> &'static str {
    let t = t();
    match step {
        "road" => t.s("step-road", "Drag a road out from the town green in the middle of the map."),
        "zone-homes" => t.s("step-zone-homes", "Paint a homes zone beside your road."),
        "power" => t.s("step-power", "Put a windmill beside a road for power."),
        "water" => t.s("step-water", "Put a well beside a road for water."),
        "zone-market" => {
            t.s("step-zone-market", "Paint a shops zone: work for your residents, and somewhere to spend.")
        }
        "milestone" => t.s("step-milestone", "Keep growing toward the next milestone."),
        _ => t.s("step-grow", "Your town is thriving. Keep building."),
    }
}

/// A bar's width in per cent.
pub fn filled(value: i64, max: i64) -> String {
    let share = (value as f64 / max as f64 * 100.0).clamp(0.0, 100.0);
    ["width:", &kit::js::short(share), "%"].concat()
}

fn meter(label: &str, value: i64, max: i64, text: Option<String>) -> Html {
    html! {
        div class="hw-meter hw-meter--wide" {
            span.hw-meter__label { (label) }
            div.hw-meter__track role="meter" aria-label=(label) aria-valuemin="0" aria-valuemax=(max)
                aria-valuenow=(value) {
                div.hw-meter__fill style=(filled(value, max)) {}
            }
            span.hw-meter__value { (text.unwrap_or_else(|| value.to_string())) }
        }
    }
}

pub fn readout(town: &Town) -> Html {
    let t = t();
    let city = &town.store.world.city;
    let stats = &city.stats;
    let low = |low: bool| low.then_some("true");
    html! {
        p.hw-city-readout {
            span title=(t.s("readout-people", "Residents")) { (icon("UsersRound", 16)) " " (city.population) }
            span title=(t.s("readout-power", "Homes and shops with power")) data-low=[low(stats.power_cover < 70)] {
                (icon("Zap", 16)) " " (stats.power_cover) "%"
            }
            span title=(t.s("readout-water", "Homes and shops with water")) data-low=[low(stats.water_cover < 70)] {
                (icon("Droplets", 16)) " " (stats.water_cover) "%"
            }
            span title=(t.s("readout-net", "Town budget per day")) data-low=[low(stats.net < 0)] {
                (icon("Coins", 16)) " " (signed(stats.net))
            }
        }
    }
}

fn milestone(town: &Town, def: &Milestone) -> Html {
    let t = t();
    let world = &town.store.world;
    let (name, goal) = milestone_text(def.id.0);
    let reached = world.city.reached.iter().any(|id| id == def.id.0);
    let claimed = world.city.claimed.iter().any(|id| id == def.id.0);
    let progress = round(milestone_progress(world, def) * 100.0) as i64;
    let state = if claimed {
        "claimed"
    } else if reached {
        "reached"
    } else {
        "open"
    };
    html! {
        li.hw-milestone data-state=(state) data-key=(def.id) {
            div.hw-row {
                b { (name) }
                @if reached && !claimed {
                    button.hw-small type="button" data-do=(act(&Msg::Claim(def.id.0.into()))) {
                        (t.with("milestone-claim", "Claim +{{reward}}", &[("reward", &def.reward)]))
                    }
                } @else if claimed {
                    span.hw-muted { (t.s("milestone-claimed", "Claimed")) }
                } @else {
                    span.hw-muted { (progress) "%" }
                }
            }
            p.hw-muted { (goal) }
            @if !reached { (meter(name, progress, 100, None)) }
            @if !def.unlocks.is_empty() {
                @let what = def.unlocks.iter().map(|u| unlock_name(u.0)).collect::<Vec<_>>().join(", ");
                p.hw-muted { (t.with("milestone-opens", "Opens: {{what}}", &[("what", &what)])) }
            }
        }
    }
}

fn tax(town: &Town) -> Html {
    let t = t();
    let shown = town.tax_draft.unwrap_or(town.store.world.city.tax_rate);
    html! {
        div.hw-tax {
            div.hw-row {
                span #hw-tax-label { (t.s("tax-rate", "Tax rate")) }
                b { (shown) "%" }
            }
            input.hw-range type="range" aria-labelledby="hw-tax-label" min=(MIN_TAX_RATE) max=(MAX_TAX_RATE) step="1"
                value=(shown) data-input=(act(&Msg::TaxDraft("$value".into())))
                data-change=(act(&Msg::TaxSet("$value".into())));
            p.hw-muted aria-live="polite" { (tax_effect(shown)) }
        }
    }
}

pub fn panel(town: &Town) -> Html {
    let t = t();
    let world = &town.store.world;
    let s = &world.city.stats;
    let budget = |label: &str, n: i64| html! { li.hw-row { span { (label) } b { (signed(n)) } } };
    html! {
        section class="hw-panel hw-panel--tall" aria-label=(t.s("city-title", "Town")) {
            h2.hw-panel__title { (t.s("city-title", "Town")) }
            p.hw-muted { (step_text(next_step(world))) }
            @if let Some(event) = world.city.event {
                @let (name, effect) = event_text(event.id);
                div.hw-event role="status" data-event=(event.id.word()) {
                    div.hw-row {
                        b { (name) }
                        span.hw-muted {
                            (t.with("event-days-left", "Days left: {{days}}", &[("days", &event.days_left)]))
                        }
                    }
                    p.hw-muted { (effect) }
                }
            }
            h3.hw-panel__sub { (t.s("city-people", "People")) }
            (meter(t.s("meter-people", "People"), world.city.population, s.housing.max(1),
                Some([world.city.population.to_string(), s.housing.to_string()].join("/"))))
            (meter(t.s("meter-mood", "Mood"), s.happiness, 100, None))
            (meter(t.s("meter-power", "Power"), s.power_cover, 100, Some([&s.power_cover.to_string(), "%"].concat())))
            (meter(t.s("meter-water", "Water"), s.water_cover, 100, Some([&s.water_cover.to_string(), "%"].concat())))
            p.hw-muted {
                (icon("Smile", 14)) " "
                (t.with("city-jobs", "{{jobs}} jobs for {{workers}} workers",
                    &[("jobs", &s.jobs), ("workers", &s.workforce)]))
            }
            h3.hw-panel__sub { (t.s("city-wants", "Wants to grow")) }
            (meter(t.s("meter-homes", "Homes"), s.demand_homes, 100, None))
            (meter(t.s("meter-shops", "Shops"), s.demand_market, 100, None))
            (meter(t.s("meter-work", "Work"), s.demand_workshop, 100, None))
            h3.hw-panel__sub { (t.s("city-budget", "Budget per day")) }
            ul.hw-list {
                (budget(t.s("budget-tax", "Taxes"), s.tax))
                (budget(t.s("budget-trade", "Trade"), s.trade))
                (budget(t.s("budget-upkeep", "Upkeep"), -s.upkeep))
                (budget(t.s("budget-net", "Shared between players"), s.net))
            }
            h3.hw-panel__sub { (t.s("tax-title", "Taxes")) }
            (tax(town))
            h3.hw-panel__sub { (t.s("city-milestones", "Milestones")) }
            ul.hw-list {
                @for def in MILESTONES.iter() { (milestone(town, def)) }
            }
        }
    }
}
