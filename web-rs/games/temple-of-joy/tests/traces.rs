//! The engine is the TypeScript one: `pnpm games:traces temple-of-joy 4000` plays that many games in both.
//!
//! The lines are `kit::trace`'s, but are read here: an idle game's numbers run past what `serde_json` reads to the bit
//! and writes as script does, so they are read by the kit's own JSON and written as `JSON.stringify` would.

use std::fmt::Write;
use std::io::{BufRead, BufReader};
use std::path::Path;

use kit::json::{Raw, read};
use serde::{Deserialize, Serialize};
use temple_of_joy::engine::data::{LEGACY, SOURCES, WORLD};
use temple_of_joy::engine::minigames as games;
use temple_of_joy::engine::numbers as n;
use temple_of_joy::engine::save::{choose, parse_save, summarize};
use temple_of_joy::engine::val::{Val, parse};
use temple_of_joy::engine::{Action, State, rules};

#[derive(Deserialize)]
struct Played {
    seed: i64,
    start: Start,
    acts: Vec<(Step, u32)>,
    end: Raw,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    now: f64,
    rng: i32,
    next_id: f64,
}

#[derive(Deserialize)]
struct Step {
    dt: f64,
    act: Raw,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Traced {
    game: State,
    now: f64,
    rng: i32,
    next_id: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<Val>,
}

fn val(value: &impl Serialize) -> Val {
    parse(&kit::json::write(value).expect("no JSON")).expect("no JSON")
}

impl Traced {
    /// The state after the step, or None when it is refused.
    fn after(&self, step: &Step) -> Option<Self> {
        let mut next = self.clone();
        next.now += step.dt;
        next.said = None;
        next.game.next_id = next.next_id;
        let asked = parse(&step.act.0).expect("an act");
        if let Some(earlier) = asked.get("look") {
            next.said = Some(look(&next.game, next.now, earlier.string()));
        } else {
            let act: Action = read(&step.act.0).unwrap_or_else(|| panic!("no act: {}", step.act.0));
            let mut rng = next.rng;
            let mut dice = || kit::js::mulberry32(&mut rng);
            if !next.game.apply(&act, next.now, &mut dice) {
                return None;
            }
            next.rng = rng;
        }
        next.game.next_id();
        next.next_id = next.game.next_id;
        Some(next)
    }
}

fn list<T: Serialize>(all: impl IntoIterator<Item = T>) -> Val {
    Val::Arr(all.into_iter().map(|one| val(&one)).collect())
}

/// What `look` of `trace.ts` gives.
fn look(s: &State, now: f64, earlier: Option<&str>) -> Val {
    let format = s.number_format.as_str();
    let gross = s.gross_jps();
    let rate = s.jps();
    let m = s.multipliers();
    let r = s.rates();
    let vigil = s.vigil_terms();
    let (joy, acolytes) = s.starting_gift();
    let save = parse(&s.save_text(now)).expect("a save");
    let old = earlier.and_then(|text| parse_save(text, now));
    let current = parse_save(&s.save_text(now), now);
    let summary = summarize(&save);
    let joy_line = format!("{} joy, all time", summary.joy);
    let choice = match choose(old.as_ref(), current.as_ref(), 0.0) {
        temple_of_joy::engine::save::Choice::None => "none",
        temple_of_joy::engine::save::Choice::Local => "local",
        temple_of_joy::engine::save::Choice::Cloud => "cloud",
        temple_of_joy::engine::save::Choice::Conflict => "conflict",
    };
    let best = s.best_purchase().map(|p| {
        Val::Obj(vec![
            ("kind".into(), Val::Str(if p.blessing { "blessing" } else { "source" }.into())),
            ("id".into(), Val::Str(p.id.into())),
            ("cost".into(), Val::Num(p.cost)),
        ])
    });
    let plots = s
        .garden
        .plots
        .iter()
        .filter(|p| p.seed.is_some())
        .map(|p| [games::freshness(p, &s.garden.soil), games::harvest_value(p, gross, &s.garden.soil)]);
    let mut market = vec![val(&games::desk_value(&s.exchange, gross))];
    for good in &WORLD.goods {
        let line = s.exchange.goods.get(&good.id).expect("a line");
        market.push(val(&[games::trend_of(line), games::price_band(&good.id, 3.0).1]));
    }
    let all: Vec<(&str, Val)> = vec![
        ("jps", val(&rate)),
        ("gross", val(&gross)),
        ("touch", val(&s.touch_value())),
        (
            "multipliers",
            list([m.blessings, m.devotion, m.grace, m.legacy, m.garden, m.choir, m.buffs, m.globes, m.bowl, m.total]),
        ),
        (
            "rates",
            list([
                r.halo_frequency,
                r.halo_potency,
                r.halo_patience,
                r.manna_speed,
                r.sinner_yield,
                r.garden_speed,
                r.grace_gain,
            ]),
        ),
        ("vigil", list([vigil.efficiency, vigil.hours])),
        ("devotion", val(&s.devotion())),
        ("drain", val(&s.sinner_drain())),
        ("ascension", list([val(&s.ascension_grace()), val(&s.can_ascend())])),
        ("keeps", list([val(&s.keepsake_slots()), val(&s.kept_globes()), val(&s.keeps_minigames())])),
        ("gift", list([joy, acolytes])),
        ("globe", list([val(&s.globe_cost()), val(&s.globe_affordable()), val(&s.globe_visible())])),
        ("bowl", list([val(&s.bowl_ready()), val(&s.bowl_active()), val(&s.bowl_boost())])),
        (
            "sources",
            list(SOURCES.iter().map(|def| {
                let id = def.id.0;
                let have = s.sources.of(id);
                Val::Arr(vec![
                    val(&s.source_visible(id)),
                    val(&rules::source_cost(id, have)),
                    val(&rules::source_cost_n(id, have, 10.0)),
                    val(&rules::max_affordable(id, have, s.joy)),
                    val(&s.buy_count(id)),
                    val(&s.source_jps(id)),
                    val(&s.source_globe(id)),
                ])
            })),
        ),
        ("legacy", list(LEGACY.iter().map(|l| [s.legacy_visible(&l.id), s.legacy_affordable(&l.id)]))),
        ("available", list(s.available_blessings().iter().map(|b| b.id.0))),
        ("best", best.unwrap_or(Val::Null)),
        ("alerts", list(s.alerts())),
        ("minigames", list(["garden", "choir", "exchange", "hours"].map(|m| s.minigame_unlocked(m)))),
        ("fervent", val(&s.fervent(now))),
        ("steward", val(&s.steward_active())),
        ("plots", list(plots)),
        ("sow", list(WORLD.seeds.iter().map(|seed| games::sow_cost(&seed.id, gross)))),
        ("market", Val::Arr(market)),
        (
            "prayers",
            list(WORLD.prayers.iter().map(|p| {
                [games::prayer_cost(&p.id, s.hours.max_mana), games::backfire_chance(&p.id, s.hours.said, s.rapture)]
            })),
        ),
        ("manna", val(&games::ripen_duration(&s.manna.kind, r.manna_speed))),
        (
            "words",
            list([
                Some(n::fmt(s.joy, format)),
                Some(n::fmt(s.lifetime_joy, "named")),
                Some(n::fmt(s.lifetime_joy, "scientific")),
                Some(n::fmt_rate(rate, format)),
                Some(n::fmt_count(s.total_sources())),
                Some(n::fmt_count(s.total_touches + 0.5)),
                Some(n::format_duration(s.playtime)),
                Some(n::format_duration(s.run_playtime / 977.0)),
                Some(n::format_time_to(1e9, s.joy, rate)),
                n::share_percent(s.source_jps("acolyte"), gross),
            ]),
        ),
        ("save", save.clone()),
        (
            "summary",
            list([
                val(&summary.saved_at),
                val(&joy_line),
                val(&summary.time),
                val(&summary.sources),
                val(&summary.ascensions),
                val(&summary.trophies),
            ]),
        ),
        ("choice", val(&choice)),
    ];
    Val::Obj(all.into_iter().map(|(name, value)| (name.into(), value)).collect())
}

/// As `trace-lines.ts` writes a value: keys in order, strings and numbers as `JSON.stringify` has them.
fn canonical(value: &Val, out: &mut String) {
    match value {
        Val::Null => out.push_str("null"),
        Val::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Val::Num(x) if x.is_finite() => out.push_str(&n::js_num(*x)),
        Val::Num(_) => out.push_str("null"),
        Val::Str(text) => string(text, out),
        Val::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        Val::Obj(pairs) => {
            let mut sorted: Vec<&(String, Val)> = pairs.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (name, value)) in sorted.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(name, out);
                out.push(':');
                canonical(value, out);
            }
            out.push('}');
        }
    }
}

fn string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => drop(write!(out, "\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn text_of(value: &Val) -> String {
    let mut out = String::new();
    canonical(value, &mut out);
    out
}

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Where two values differ, one line each.
fn differences(at: &str, rust: &Val, script: &Val, out: &mut Vec<String>) {
    match (rust, script) {
        (Val::Obj(a), Val::Obj(b)) => {
            let names = a.iter().chain(b.iter().filter(|(name, _)| rust.get(name).is_none()));
            for (name, _) in names {
                let null = Val::Str("(nothing)".into());
                let (a, b) = (rust.get(name).unwrap_or(&null), script.get(name).unwrap_or(&null));
                differences(&format!("{at}.{name}"), a, b, out);
            }
        }
        (Val::Arr(a), Val::Arr(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{at}[{i}]"), a, b, out);
            }
        }
        _ if text_of(rust) != text_of(script) => {
            out.push(format!("  {at}: Rust {}, TypeScript {}", text_of(rust), text_of(script)));
        }
        _ => {}
    }
}

#[test]
fn every_state_is_the_typescript_engines() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| kept.display().to_string());
    let (mut games, mut acts, mut refused) = (0, 0, 0);
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let line = line.unwrap_or_else(|error| panic!("{file}: {error}"));
            let game: Played = read(&line).unwrap_or_else(|| panic!("{file}, game {games}: not a trace"));
            let mut state = Traced {
                game: State::new(game.start.now),
                now: game.start.now,
                rng: game.start.rng,
                next_id: game.start.next_id,
                said: None,
            };
            for (i, (step, expected)) in game.acts.iter().enumerate() {
                let after = state.after(step);
                let got = after.as_ref().map_or(0, |after| hash(&text_of(&val(after))));
                if got != *expected {
                    let mut out = Vec::new();
                    // Only the last state came whole. `TRACE_DUMP=<file>` writes Rust's state at the act that differs.
                    if let (Ok(to), Some(after)) = (std::env::var("TRACE_DUMP"), &after) {
                        std::fs::write(to, text_of(&val(after))).expect("written");
                    }
                    if i + 1 == game.acts.len()
                        && let Some(after) = &after
                    {
                        differences("state", &val(after), &parse(&game.end.0).expect("an end"), &mut out);
                    }
                    panic!(
                        "seed {}, act {i} of {}: {} (Rust {})\n{}",
                        game.seed,
                        game.acts.len(),
                        step.act.0.chars().take(300).collect::<String>(),
                        if after.is_some() { "takes it" } else { "refuses it" },
                        out.join("\n")
                    );
                }
                acts += 1;
                match after {
                    Some(after) => state = after,
                    None => refused += 1,
                }
            }
            games += 1;
        }
    }
    println!("{games} games, {acts} acts ({refused} refused): every state is the TypeScript engine's");
    assert!(games > 0);
}

/// The code the Rust game gives is a save it reads back whole (TypeScript's codes are in the games above).
#[test]
fn its_own_export_is_read_back() {
    let mut state = State::new(1_700_000_000_000.0);
    let mut dice = || 0.5;
    let save = r#"{"version":3,"joy":1.9e24,"sources":{"acolyte":7,"ghost":1},"sinners":[{"id":9,"swallowed":5}],"legacy":["ladder"],"manna":{"newer":"é"}}"#;
    assert!(state.apply(&Action::Open(Some(save.into())), 1_700_000_000_000.0, &mut dice));
    let at = 1_700_000_000_000.0;
    let mut again = State::new(at);
    assert!(again.import(&state.export_code(at), at));
    assert_eq!(parse(&again.save_text(at)), parse(&state.save_text(at)));
    assert_eq!(again.next_id, 10.0);
}
