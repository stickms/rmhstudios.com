//! The rules are the TypeScript ones: `pnpm games:traces balatro 4000` plays that many games in both
//! (`trace.ts`). Each line is one game: what it began with, and every act with a hash of what came of it.
//!
//! Its own reader and not `kit::trace`: scores and clocks need numbers read and written exactly as script does.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::rc::Rc;

use balatro::mp::referee::manhunt::{manhunt_round, manhunt_target};
use balatro::mp::referee::pairing::{PairingInput, compute_pairing};
use balatro::mp::referee::pending::{BlindResult, blind_key_ante, blind_key_slot};
use balatro::mp::referee::places::{PlaceInfo, compute_places};
use balatro::mp::referee::royale::{Scored, rank_ascending, royale_losers, royale_targets};
use balatro::mp::referee::score::{compare_scores, format_score, max_score, parse_score, sum_scores};
use balatro::mp::referee::*;
use balatro::mp::rng::Rng;
use balatro::mp::rulesets::*;
use balatro::mp::seams::Cancel;
use balatro::mp::setup::*;
use balatro::mp::timer::*;
use balatro::mp::types::*;
use balatro::mp::value::{Record, Value, from_value, to_value};

// ── Canonical text, as scripts/web-rs/trace-lines.ts writes it ──────────────

/// `String(n)`.
fn number(n: f64, out: &mut String) {
    if !n.is_finite() {
        return out.push_str("null");
    }
    if n == 0.0 {
        return out.push('0');
    }
    let shortest = format!("{:e}", n.abs());
    // Of two shortest forms script takes the one nearer the value, the even one on a tie.
    let length = shortest.split('e').next().unwrap().chars().filter(char::is_ascii_digit).count();
    let nearest = format!("{:.*e}", length - 1, n.abs());
    let text = if nearest.parse() == Ok(n.abs()) { nearest } else { shortest };
    let (mantissa, exp) = text.split_once('e').unwrap();
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let (k, e) = (digits.len() as i32, exp.parse::<i32>().unwrap() + 1);
    if n < 0.0 {
        out.push('-');
    }
    if k <= e && e <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (e - k) as usize));
    } else if 0 < e && e <= 21 {
        out.push_str(&digits[..e as usize]);
        out.push('.');
        out.push_str(&digits[e as usize..]);
    } else if -6 < e && e <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-e) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push_str(&format!("e{}{}", if e > 0 { "+" } else { "-" }, (e - 1).abs()));
    }
}

fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Num(n) => number(*n, out),
        Value::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        Value::Obj(o) => {
            let mut entries: Vec<(&String, &Value)> = o.iter().collect();
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push('{');
            for (i, (key, value)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::Str(key.clone()).to_json());
                out.push(':');
                canonical(value, out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_json()),
    }
}

fn text(value: &Value) -> String {
    let mut out = String::new();
    canonical(value, &mut out);
    out
}

fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

// ── Reading acts ────────────────────────────────────────────────────────────

fn get<T: serde::de::DeserializeOwned>(of: &Value, key: &str) -> T {
    let value = of.get(key).cloned().unwrap_or_default();
    from_value(&value).unwrap_or_else(|| panic!("no {key} in {}", of.to_json()))
}

fn as_type<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    from_value(value).unwrap_or_else(|| panic!("not understood: {}", value.to_json()))
}

fn obj<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Obj(fields.into_iter().collect())
}

// ── The machines ────────────────────────────────────────────────────────────

struct Referee {
    started: StartedMatch,
    state: Option<RefState>,
    saved: Vec<RefCheckpoint>,
}

impl Referee {
    fn step(&mut self, input: &RefInput) -> Option<Value> {
        let r = ref_step(self.state.as_ref(), input)?;
        if let Some(cp) = &r.checkpoint {
            self.saved.push(cp.clone());
        }
        let state = obj([
            ("seed", to_value(&r.state.match_.seed)),
            ("cp", to_value(&r.state.cp)),
            ("away", to_value(&r.state.away)),
        ]);
        let out = obj([
            ("state", state),
            ("out", to_value(&r.out)),
            ("checkpoint", to_value(&r.checkpoint)),
            ("wakeAt", to_value(&r.wake_at)),
            ("over", to_value(&r.over)),
        ]);
        self.state = Some(r.state);
        Some(out)
    }

    fn act(&mut self, act: &Value) -> Option<Value> {
        match act.get("k").and_then(Value::as_str).unwrap() {
            "in" => {
                // A takeover's `restore` of a rebuilt checkpoint starts from an idle referee.
                let input: RefInput = get(act, "input");
                if matches!(input, RefInput::Restore { .. }) {
                    self.state = Some(ref_create(&self.started));
                }
                self.step(&input)
            }
            "restore" => {
                let index: usize = get(act, "index");
                let Value::Obj(mut raw) = to_value(&self.saved[index]) else { unreachable!() };
                for (key, value) in get::<Record<Value>>(act, "patch") {
                    raw.insert(key, value);
                }
                let checkpoint = deserialize_checkpoint(&Value::Obj(raw).to_json())?;
                if get(act, "fresh") {
                    self.state = Some(ref_create(&self.started));
                }
                self.step(&RefInput::Restore {
                    at: get(act, "at"),
                    checkpoint: Box::new(checkpoint),
                    present: get(act, "present"),
                })
            }
            "load" => {
                let index: usize = get(act, "index");
                let cp = deserialize_checkpoint(&serialize_checkpoint(&self.saved[index])).unwrap();
                let present: Vec<String> = get(act, "present");
                let state = ref_from_checkpoint(&self.started, &cp, &present);
                let out = obj([("cp", to_value(&state.cp)), ("away", to_value(&state.away))]);
                self.state = Some(state);
                Some(out)
            }
            "rebuild" => Some(to_value(&ref_rebuild(&self.started, get(act, "info")))),
            "parse" => {
                let raw: Value = get(act, "raw");
                Some(obj([("ok", to_value(&deserialize_checkpoint(&raw.to_json())))]))
            }
            other => panic!("act {other}"),
        }
    }
}

type Timers = RefCell<Vec<(u32, f64, Box<dyn FnOnce()>)>>;

#[derive(Default)]
struct Deps {
    now: Cell<f64>,
    ints: Vec<u32>,
    used: Cell<usize>,
    next: Cell<u32>,
    timers: Rc<Timers>,
    log: RefCell<Vec<Value>>,
}

impl SetupDriverDeps for Deps {
    fn now(&self) -> f64 {
        self.now.get()
    }
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel {
        let id = self.next.replace(self.next.get() + 1);
        self.timers.borrow_mut().push((id, self.now.get() + ms, f));
        let timers = self.timers.clone();
        Box::new(move || timers.borrow_mut().retain(|t| t.0 != id))
    }
    fn random_int(&self) -> u32 {
        let at = self.used.replace(self.used.get() + 1);
        self.ints[at % self.ints.len()]
    }
    fn publish(&self, view: SetupView) {
        self.log.borrow_mut().push(to_value(&view));
    }
    fn done(&self, result: SetupResult) {
        self.log.borrow_mut().push(to_value(&result));
    }
}

fn driver(start: &Value) -> (Rc<Deps>, SetupHostDriver) {
    let opts: Value = get(start, "opts");
    let optional = |key: &str| opts.get(key).map(as_type);
    let deps = Rc::new(Deps { now: Cell::new(1_761_800_000_000.0), ints: get(start, "ints"), ..Deps::default() });
    let options = SetupDriverOptions {
        kind: get(&opts, "kind"),
        queue_mode: get(&opts, "queueMode"),
        players: get(&opts, "players"),
        connected: opts.get("connected").map(as_type),
        default_ruleset: opts.get("defaultRuleset").map(as_type),
        vote_window_ms: opts.get("voteWindowMs").map(as_type),
        max_stake: optional("maxStake"),
    };
    let driver = SetupHostDriver::new(deps.clone(), options);
    (deps, driver)
}

fn drive(deps: &Deps, driver: &SetupHostDriver, act: &Value) -> Value {
    match act.get("k").and_then(Value::as_str).unwrap() {
        "start" => driver.start(),
        "input" => {
            let kind = if get::<String>(act, "kind") == "draft" { SetupInputKind::Draft } else { SetupInputKind::Vote };
            driver.input(
                &get::<String>(act, "from"),
                kind,
                &get::<String>(act, "stepId"),
                &get::<String>(act, "value"),
            );
        }
        "presence" => driver.presence(&get::<Vec<String>>(act, "connected")),
        "advance" => {
            let to = deps.now.get() + get::<f64>(act, "ms");
            loop {
                let due = {
                    let mut timers = deps.timers.borrow_mut();
                    let first = timers
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.1 <= to)
                        .min_by(|a, b| a.1.1.total_cmp(&b.1.1).then(a.1.0.cmp(&b.1.0)))
                        .map(|(i, _)| i);
                    first.map(|i| timers.remove(i))
                };
                let Some((_, at, f)) = due else { break };
                deps.now.set(at);
                f();
            }
            deps.now.set(to);
        }
        "stop" => driver.stop(),
        other => panic!("act {other}"),
    }
    let due: Vec<f64> = deps.timers.borrow().iter().map(|t| t.1).collect();
    obj([
        ("log", Value::Arr(std::mem::take(&mut deps.log.borrow_mut()))),
        ("view", to_value(&driver.view())),
        ("done", Value::Bool(driver.done())),
        ("result", to_value(&driver.result())),
        ("timers", to_value(&due)),
    ])
}

struct Places {
    alive: Vec<String>,
    left: Vec<String>,
    results: Record<BlindResult>,
}

impl PlaceInfo for Places {
    fn alive_and_present(&self, id: &str) -> bool {
        self.alive.iter().any(|a| a == id)
    }
    fn left(&self, id: &str) -> bool {
        self.left.iter().any(|a| a == id)
    }
    fn result(&self, id: &str, blind_key: &str) -> Option<BlindResult> {
        self.results.get(&format!("{id}|{blind_key}")).copied()
    }
}

fn rules(act: &Value) -> Option<Value> {
    Some(match act.get("k").and_then(Value::as_str).unwrap() {
        "resolve" => {
            let input = ResolveInput { options: get(act, "options"), practice: get(act, "practice") };
            let r = resolve_ruleset(&input).ok()?;
            let rs = get_ruleset(&input.options.ruleset)?;
            let forced = apply_forced_options(&input.options, None);
            obj([
                ("resolved", to_value(&r.resolved)),
                ("options", to_value(&r.options)),
                ("locked", to_value(&r.locked)),
                ("chain", to_value(&layer_chain(rs, &input.options))),
                ("modifierLayers", to_value(&modifier_layers_of(rs, &input.options))),
                ("pooled", Value::Bool(mp_content_pooled(&r.resolved, &r.options))),
                ("forced", obj([("options", to_value(&forced.options)), ("locked", to_value(&forced.locked))])),
                ("packs", to_value(&required_packs(&input.options.ruleset))),
            ])
        }
        "sanitize" => {
            let base: LobbyOptions = get(act, "base");
            let input = act.get("input").cloned().unwrap_or_default();
            obj([
                ("out", to_value(&sanitize_options(&input, &base))),
                ("layers", to_value(&sanitize_modifier_layers(&base.modifier_layers))),
            ])
        }
        "scores" => {
            let list: Vec<String> = get(act, "list");
            let first = list.first().cloned().unwrap_or_default();
            obj([
                ("parsed", to_value(&list.iter().map(|s| parse_score(s)).collect::<Vec<_>>())),
                ("formatted", to_value(&list.iter().map(|s| format_score(parse_score(s))).collect::<Vec<_>>())),
                ("sum", Value::Str(sum_scores(&list))),
                ("cmp", to_value(&list.iter().map(|s| compare_scores(s, &first)).collect::<Vec<_>>())),
                ("max", Value::Str(list.iter().fold("0".to_owned(), |a, b| max_score(&a, b).to_owned()))),
            ])
        }
        "format" => {
            let n: f64 = get(act, "n");
            obj([
                ("s", Value::Str(format_score(n))),
                ("t", Value::Str(format_timer(n))),
                ("w", Value::Num(clamp_window(Some(n)))),
            ])
        }
        "royale" => {
            let entries: Vec<Scored> = get(act, "entries");
            let hunters = entries.get(1..).unwrap_or_default();
            let round = entries.first().map_or(Value::Null, |runner| {
                let r = manhunt_round(runner, hunters);
                obj([("hunterLosers", to_value(&r.hunter_losers)), ("runnerCaught", Value::Bool(r.runner_caught))])
            });
            obj([
                ("ranked", to_value(&rank_ascending(&entries))),
                ("losers", to_value(&royale_losers(&entries))),
                ("targets", to_value(&royale_targets(&entries))),
                ("round", round),
                ("target", Value::Str(manhunt_target(hunters))),
            ])
        }
        "pair" => {
            let alive: Vec<String> = get(act, "alive");
            let used: Vec<String> = get(act, "used");
            let last_bye: Option<String> = get(act, "lastBye");
            let mut rng = Rng::new(get(act, "rng"));
            let input =
                PairingInput { alive: &alive, used_pairs: &used, last_bye: last_bye.as_ref(), salt: get(act, "salt") };
            let result = compute_pairing(&input, &mut rng);
            obj([("result", to_value(&result)), ("rng", Value::Num(rng.state().into()))])
        }
        "places" => {
            let info = Places { alive: get(act, "alive"), left: get(act, "left"), results: get(act, "results") };
            let ids: Vec<String> = get(act, "ids");
            let pending: Vec<PendingDeath> = get(act, "pending");
            to_value(&compute_places(&ids, &pending, &info))
        }
        "shape" => {
            let mode: QueueMode = get(act, "queueMode");
            let kind: LobbyKind = get(act, "kind");
            let key: String = get(act, "key");
            obj([
                ("shape", to_value(&shape_for(mode, get(act, "practice")))),
                ("ruleset", Value::Str(default_ruleset_for(mode).into())),
                ("options", to_value(&default_options_for(mode))),
                ("max", Value::Num(max_players_for(mode, kind).into())),
                ("plan", to_value(&setup_plan(kind, mode))),
                ("decks", to_value(&draft_candidates(default_ruleset_for(mode)))),
                ("ante", Value::Num(blind_key_ante(&key))),
                ("slot", Value::Str(blind_key_slot(&key).into())),
            ])
        }
        other => panic!("act {other}"),
    })
}

/// A game, taking acts one at a time.
type Machine = Box<dyn FnMut(&Value) -> Option<Value>>;

fn machine(start: &Value) -> Machine {
    match start.get("kind").and_then(Value::as_str).unwrap() {
        "ref" => {
            let mut game = Referee { started: get(start, "match"), state: None, saved: Vec::new() };
            Box::new(move |act| game.act(act))
        }
        "timer" => {
            let resolved: ResolvedRuleset = get(start, "resolved");
            let options: LobbyOptions = get(start, "options");
            let cfg = timer_config_from(&resolved, Some(&options), get(start, "cue"));
            let now: Option<f64> = get(start, "now");
            let mut state: Option<TimerModelState> = None;
            Box::new(move |act| {
                let Some(held) = &state else {
                    let cfg = TimerConfig { speedup: get(act, "speedup"), ..cfg.clone() };
                    let first = timer_init(&cfg, now);
                    let out = to_value(&first);
                    state = Some(first);
                    return Some(out);
                };
                let step = timer_step(held, &as_type(act));
                let out = obj([
                    ("state", to_value(&step.state)),
                    ("view", to_value(&step.view)),
                    ("emits", to_value(&step.emits)),
                    ("text", Value::Str(format_timer(step.view.value))),
                ]);
                state = Some(step.state);
                Some(out)
            })
        }
        "vote" => {
            let mut state = open_vote(&get(start, "open"));
            Box::new(move |act| {
                if act.get("t").and_then(Value::as_str) == Some("frame") {
                    return Some(obj([("frame", to_value(&roll_frame(&state, get(act, "at"))))]));
                }
                let step = vote_step(&state, &as_type(act));
                let out = to_value(&step);
                state = step.state;
                Some(out)
            })
        }
        "draft" => {
            let mut state = open_draft(&get(start, "open"));
            let mut first = true;
            Box::new(move |act| {
                let step = draft_step(&state, &as_type(act));
                let out = to_value(&step);
                // The first act only looks.
                if !std::mem::take(&mut first) {
                    state = step.state;
                }
                Some(out)
            })
        }
        "driver" => {
            let (deps, it) = driver(start);
            Box::new(move |act| Some(drive(&deps, &it, act)))
        }
        "rules" => Box::new(rules),
        other => panic!("kind {other}"),
    }
}

#[test]
fn every_state_is_the_typescript_rules() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| kept.display().to_string());
    let (mut games, mut acts, mut refused) = (0, 0, 0);
    let mut wrong = Vec::new();
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let line = line.unwrap_or_else(|error| panic!("{file}: {error}"));
            let game = Value::parse(&line).unwrap_or_else(|| panic!("{file}: not JSON"));
            let start: Value = get(&game, "start");
            let seed: u64 = get(&game, "seed");
            let mut step = machine(&start);
            let all = game.get("acts").and_then(Value::as_array).unwrap();
            for (i, pair) in all.iter().enumerate() {
                let [act, expected] = pair.as_array().unwrap() else { panic!("not a pair") };
                let expected: u32 = as_type(expected);
                let got = step(act);
                let written = got.as_ref().map(text);
                if written.as_deref().map_or(0, hash) != expected {
                    let mut said = format!("seed {seed}, act {i} of {}: {}\n", all.len(), act.to_json());
                    said += written.as_deref().unwrap_or("refused");
                    if i + 1 == all.len() {
                        said += &format!("\nTypeScript: {}", text(&get::<Value>(&game, "end")));
                    }
                    wrong.push(said);
                    break;
                }
                acts += 1;
                refused += usize::from(got.is_none());
            }
            games += 1;
        }
    }
    let shown: Vec<&String> = wrong.iter().take(3).collect();
    assert!(wrong.is_empty(), "{} of {games} games differ:\n{shown:#?}", wrong.len());
    println!("{games} games, {acts} acts ({refused} refused): every state is the TypeScript rules'");
    assert!(games > 0);
}

/// The bundles the Lua specs apply are what `resolve_ruleset` gives.
#[test]
fn every_ruleset_resolves_as_the_fixture_says() {
    let file =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../features/balatro/engine/mp/__fixtures__/rulesets-resolved.json");
    let fixture = Value::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
    let advanced: Vec<String> = advanced_layers().map(str::to_owned).collect();
    let mut cases: Vec<(String, LobbyOptions, bool)> = Vec::new();
    let base = default_options_for(QueueMode::PvpNemesis);
    let of = |ruleset: &str| LobbyOptions { ruleset: ruleset.into(), ..base.clone() };
    for key in ruleset_keys() {
        cases.push((key.to_owned(), of(key), false));
    }
    let traps = LobbyOptions { trap_cards: true, modifier_layers: advanced, ..of("ruleset_mp_balanced") };
    cases.push(("balanced+traps+advanced".into(), traps, false));
    let shop = LobbyOptions { modifier_layers: vec!["bigger_shop".into()], ..of("ruleset_mp_experimental") };
    cases.push(("experimental+bigger_shop".into(), shop, false));
    let plain = LobbyOptions { multiplayer_jokers: false, ..of("ruleset_mp_sandbox") };
    cases.push(("sandbox-no-mp-jokers".into(), plain, false));
    cases.push(("practice-balanced".into(), of("ruleset_mp_balanced"), true));
    assert_eq!(cases.len(), fixture.as_object().unwrap().len());
    for (name, options, practice) in cases {
        let r = resolve_ruleset(&ResolveInput { options, practice }).unwrap();
        let ours = obj([
            ("resolved", to_value(&r.resolved)),
            ("options", to_value(&r.options)),
            ("mpContentPooled", Value::Bool(mp_content_pooled(&r.resolved, &r.options))),
        ]);
        assert_eq!(text(&ours), text(fixture.get(&name).unwrap()), "{name}");
    }
}

/// The defaults are read at run time: they must fit the type.
#[test]
fn the_default_options_are_the_tables() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/data/default-options.json");
    let table = Value::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(text(&to_value(&default_lobby_options())), text(&table));
}

/// `force` in `options.rs` knows the keys the tables force, and no other.
#[test]
fn every_forced_key_is_applied() {
    let known = ["theOrder", "timer", "previewDisabled", "timerBaseSeconds", "timerForgiveness", "startingLives"];
    let layers = RULES.layers.0.iter().flat_map(|l| l.force_options.0);
    let rulesets = RULES.rulesets.0.iter().flat_map(|r| r.force_options.0);
    for (key, _) in layers.chain(rulesets) {
        assert!(known.contains(&key.0), "{}", key.0);
    }
}
