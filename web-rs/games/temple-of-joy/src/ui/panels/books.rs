//! The books: the overview, with its efficiency board, and the trophy case.

use kit::{Html, T, html, number, use_t};

use super::{Filter, Memory, Msg, Row, TROPHIES_PAGE, glyph, more, note, press, section, segments, setting};
use crate::engine::State;
use crate::engine::data::{BLESSINGS, SOURCES, TROPHIES, WORLD};
use crate::engine::minigames::round;
use crate::engine::numbers::{fmt, fmt_count, format_duration, js_num, share_percent, to_fixed};
use crate::engine::rules::MAX_GLOBES;

/// Multipliers get more places when they are small, where they matter most.
fn multiplier(value: f64) -> String {
    let digits = if value < 10.0 {
        to_fixed(value, 2)
    } else if value < 1_000.0 {
        to_fixed(value, 1)
    } else {
        fmt(value, "named")
    };
    ["×", &digits].concat()
}

fn line(label: &str, value: &str) -> Html {
    setting(label, None, value)
}

fn lines(rows: &[(&str, String)]) -> Html {
    html! { @for (label, value) in rows { (line(label, value)) } }
}

/// Gladness an hour of play, ranked (`EfficiencyBoard.tsx`).
fn board(memory: &Memory) -> Html {
    let t = use_t("f-worlds");
    let board = &memory.board;
    // The board keeps a hundred times the figure's power of ten.
    let exponent = |score: f64| to_fixed(score / 100.0, 2);
    html! {
        (section(t.s("eff-title", "Efficiency board")))
        (note(t.s("eff-note", "Gladness per real hour in the temple, from your saved game (an hour of play to qualify). Idling well beats idling long.")))
        @if let Some(mine) = board.mine {
            (note(&t.with("eff-mine", "You are making about 10^{{exp}} gladness an hour.", &[("exp", &exponent(mine))])))
            button type="button" class="toj-btn" data-variant="plain" data-size="md" data-do=(press(Msg::Rank)) {
                (t.s("eff-submit", "Rank my efficiency"))
            }
        }
        @if let Some(ok) = board.ranked {
            (note(if ok { t.s("eff-ranked", "Ranked.") } else { t.s("eff-failed", "Could not rank this yet.") }))
        }
        @for row in &board.rows {
            p class="toj-panel-note" { (js_num(row.rank)) ". " (row.username) " - 10^" (exponent(row.score)) "/h" }
        }
    }
}

/// Everything owned, and what each makes.
fn holdings(state: &State, t: &T) -> Html {
    let rows: Vec<_> = SOURCES
        .iter()
        .filter_map(|source| {
            let owned = state.sources.of(&source.id);
            (owned > 0.0).then(|| (source, owned, state.source_levels.of(&source.id), state.source_jps(&source.id)))
        })
        .collect();
    if rows.is_empty() {
        return html! {};
    }
    let total = rows.iter().fold(0.0, |sum, row| sum + row.3);
    html! {
        (section(t.s("section-holdings", "What you own")))
        (note(t.s("holdings-note", "Every source you hold, what it makes, and its share of your rate. The share is the one to read: it is where your next purchase is worth the most.")))
        @for (source, owned, level, jps) in rows {
            @let owned = fmt_count(owned);
            // The bar behind the row is the share, drawn as well as written.
            div class="toj-holding" data-key=(source.id.0)
                style=[(total > 0.0).then(|| ["--toj-holding-share:", &js_num((jps / total) * 100.0), "%"].concat())] {
                span class="toj-holding-icon" aria-hidden="true" { (glyph(&source.icon)) }
                span class="toj-holding-name" {
                    b { (source.name.0) }
                    small {
                        @if level > 0.0 {
                            (t.with("holding-owned-level", "{{owned}} owned · level {{level}}", &[("owned", &owned), ("level", &js_num(level))]))
                        } @else {
                            (t.with("holding-owned", "{{owned}} owned", &[("owned", &owned)]))
                        }
                    }
                }
                span class="toj-holding-figures" {
                    b { (fmt(jps, &state.number_format)) }
                    small {
                        @if let Some(percent) = share_percent(jps, total) {
                            (t.with("holding-share", "{{percent}}% of rate", &[("percent", &percent)]))
                        } @else {
                            (t.s("holding-idle", "idle"))
                        }
                    }
                }
            }
        }
    }
}

pub fn overview(state: &State, memory: &Memory, t: &T) -> Html {
    let format = state.number_format.as_str();
    let n = |value: f64| fmt(value, format);
    let mult = state.multipliers();
    let vigil = state.vigil_terms();
    let drain = state.sinner_drain();
    let percent = |share: f64| js_num(round(share * 100.0));

    let mut rate = vec![
        (t.s("per-offering", "Per offering"), n(state.touch_value())),
        (t.s("per-second-short", "Per second"), n(state.jps())),
    ];
    if drain > 0.0 {
        rate.push((
            t.s("held-by-sinners", "Held by Sinners"),
            format!("{}% of {}", percent(drain), n(state.gross_jps())),
        ));
    }

    // Only the layers that are doing something: hiding the rest is how the room says what unlocked what.
    let layers = [
        (t.s("mult-blessings", "Blessings"), mult.blessings),
        (t.s("mult-devotion", "Cherubim × Devotion"), mult.devotion),
        (t.s("mult-grace", "Grace"), mult.grace),
        (t.s("mult-legacy", "The Ladder"), mult.legacy),
        (t.s("mult-garden", "Garden"), mult.garden),
        (t.s("mult-choir", "Choir"), mult.choir),
        (t.s("mult-buffs", "Halo blessings"), mult.buffs),
        (t.s("mult-globes", "The globes"), mult.globes),
        (t.s("mult-bowl", "The Lane"), mult.bowl),
    ];

    let totals = [
        (t.s("lifetime-joy", "Joy, all time"), n(state.lifetime_joy)),
        (t.s("run-joy", "Joy, this run"), n(state.run_joy)),
        (t.s("peak-joy", "Most joy held at once"), n(state.peak_joy)),
        (t.s("sources-owned", "Sources owned"), n(state.total_sources())),
        (t.s("globes-turning", "Globes turning"), format!("{} / {}", js_num(state.globe_count()), js_num(MAX_GLOBES))),
        (t.s("globes-bought", "Globes bought this run"), js_num(state.globes_bought)),
        (t.s("levels-raised", "Manna levels"), js_num(state.total_levels())),
        (t.s("manna-gathered", "Gathered, all time"), js_num(state.manna.gathered)),
        (t.s("blessings-bought", "Blessings"), format!("{} / {}", state.blessings.len(), BLESSINGS.len())),
        (t.s("trophies-earned", "Trophies"), format!("{} / {}", state.trophies.len(), TROPHIES.len())),
        (t.s("devotion", "Devotion"), format!("+{}%", percent(state.devotion()))),
    ];

    // Each line comes once its room has been opened.
    let mut rooms = Vec::new();
    let seeds = state.garden.known.len();
    if seeds > 0 {
        rooms.push((t.s("seeds-known", "Seeds discovered"), format!("{seeds} / {}", WORLD.seeds.len())));
    }
    if state.choir.swaps > 0.0 {
        rooms.push((t.s("choir-swaps", "Choir re-seatings"), js_num(state.choir.swaps)));
    }
    if state.exchange.lifetime_profit > 0.0 {
        rooms.push((t.s("exchange-profit", "Taken in all time"), n(state.exchange.lifetime_profit)));
    }
    if state.hours.said > 0.0 {
        rooms.push((t.s("prayers-said", "Prayers said"), js_num(state.hours.said)));
    }
    if state.rapture > 0.0 {
        rooms.push((t.s("rapture-stage", "Rapture reached"), js_num(state.rapture)));
    }

    let mut deeds = vec![
        (t.s("offerings-made", "Offerings by hand"), number(state.total_touches)),
        (t.s("halos-caught", "Halos caught"), number(state.halos_caught)),
    ];
    if state.halo_streak > 0.0 {
        deeds.push((t.s("halo-streak", "Halos in a row"), js_num(state.halo_streak)));
    }
    deeds.push((t.s("sinners-struck", "Sinners struck"), number(state.sinners_struck)));
    if state.sinner_harvest > 0.0 {
        deeds.push((t.s("sinner-harvest", "Reclaimed from Sinners"), n(state.sinner_harvest)));
    }
    deeds.push((t.s("time-in-temple", "Time in the temple"), format_duration(state.playtime)));
    deeds.push((t.s("time-this-run", "Time this run"), format_duration(state.run_playtime)));
    deeds.push((t.s("ascensions", "Ascensions"), js_num(state.ascensions)));
    deeds.push((t.s("grace-held", "Grace held"), js_num(state.grace)));
    if state.grace_earned > 0.0 {
        deeds.push((t.s("grace-earned", "Grace earned, all time"), js_num(state.grace_earned)));
        deeds.push((t.s("grace-spent-total", "Grace spent on the Ladder"), js_num(state.grace_spent)));
    }
    if !state.keepsakes.is_empty() {
        deeds.push((t.s("keepsakes-carried", "Keepsakes carried"), state.keepsakes.len().to_string()));
    }
    let next_grace = state.ascension_grace();
    if next_grace > 0.0 {
        deeds.push((t.s("grace-waiting", "Grace waiting"), ["+", &js_num(next_grace)].concat()));
    }

    let bowl = &state.bowl;
    html! {
        (section(t.s("section-rate", "Rate")))
        (lines(&rate))
        (section(t.s("section-multiplier", "Where the multiplier comes from")))
        @for (label, value) in layers {
            @if (value - 1.0).abs() > 0.0005 { (line(label, &multiplier(value))) }
        }
        (line(t.s("mult-total", "All together"), &multiplier(mult.total)))
        (section(t.s("section-vigil", "While you are away")))
        (line(t.s("vigil-rate", "Share of rate kept"), &[percent(vigil.efficiency).as_str(), "%"].concat()))
        (line(t.s("vigil-window", "Hours that count"), &format_duration(vigil.hours * 3600.0)))
        (note(t.s("vigil-note", "The garden, the market, the manna and the Sinners are not capped — they run for the whole time you are gone. A night away is worth more than the number above suggests.")))
        (board(memory))
        (section(t.s("section-totals", "The temple")))
        (lines(&totals))
        @if !rooms.is_empty() {
            (section(t.s("section-rooms", "The rooms")))
            (lines(&rooms))
        }
        (section(t.s("section-deeds", "Deeds")))
        (lines(&deeds))
        (holdings(state, t))
        // The lane is here once it has been used.
        @if bowl.revealed {
            (section(t.s("section-bowl", "The Lane")))
            (line(t.s("bowl-frames", "Frames bowled"), &js_num(bowl.frames)))
            (line(t.s("bowl-best", "Best frame"), &t.with("bowl-pins", "{{pins}} pins", &[("pins", &js_num(bowl.best_pins))])))
            (line(t.s("bowl-strikes", "Strikes"), &js_num(bowl.strikes)))
            (line(
                if bowl.remaining > 0.0 { t.s("bowl-boost-left", "Boost ends in") } else { t.s("bowl-next", "Lane reopens in") },
                &if bowl.remaining > 0.0 {
                    format_duration(bowl.remaining)
                } else if bowl.cooldown > 0.0 {
                    format_duration(bowl.cooldown)
                } else {
                    t.s("bowl-open-now", "Now").to_owned()
                },
            ))
        }
    }
}

pub fn trophies(state: &State, memory: &Memory, t: &T) -> Html {
    let filter = memory.trophies;
    let mut held: Vec<&str> = state.trophies.iter().map(String::as_str).collect();
    held.sort_unstable();
    let has = |id: &str| held.binary_search(&id).is_ok();
    let rows: Vec<_> = TROPHIES
        .iter()
        .filter(|trophy| match filter {
            Filter::All => true,
            Filter::Earned => has(&trophy.id),
            Filter::Locked => !has(&trophy.id),
        })
        .collect();
    let limit = TROPHIES_PAGE * (memory.pages + 1);
    let options = [
        (Filter::All, t.s("filter-all", "All")),
        (Filter::Earned, t.s("filter-earned", "Earned")),
        (Filter::Locked, t.s("filter-locked", "Still to come")),
    ];
    html! {
        div class="toj-toolbar" {
            (segments(t.s("trophy-filter", "Trophy filter"), options.map(|(to, label)| {
                (label.to_owned(), to == filter, press(Msg::Trophies(to)))
            })))
            span class="toj-panel-sub" { (held.len()) " / " (TROPHIES.len()) }
        }
        (note(&t.with(
            "devotion-note",
            "Devotion: +{{percent}}%. Every trophy is worth 4%, and the Cherubim turn all of it into income — this list is the late game.",
            &[("percent", &js_num(round(state.devotion() * 100.0)))],
        )))
        (section(t.s("trophies", "Trophies")))
        @for def in rows.iter().take(limit) {
            @let earned = has(&def.id);
            // A secret not yet earned shows nothing of itself.
            @let hidden = def.secret == Some(true) && !earned;
            (Row {
                key: &def.id,
                icon: Some(glyph(if earned { "🏆" } else if hidden { "❔" } else { "◦" })),
                name: if hidden { t.s("trophy-secret", "Something unspoken") } else { def.name.0 },
                note: Some(html! {
                    @if hidden { (t.s("trophy-secret-note", "You will know it when you do it.")) }
                    @else if earned { (def.flavor.0) }
                    @else { (def.description.0) }
                }),
                meta: if def.shadow == Some(true) && earned {
                    Some(t.s("trophy-shadow", "no Devotion").to_owned())
                } else {
                    earned.then(|| "+4%".to_owned())
                },
                affordable: earned,
                ..Row::default()
            }.draw())
        }
        (more(limit, rows.len()))
    }
}
