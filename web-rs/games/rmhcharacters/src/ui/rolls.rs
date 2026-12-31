//! The sheet's dice: the mode, the last result, this device's log, "Roll for the table" when the sheet was opened from
//! a party, and the short rest's Hit Dice. A table roll is only asked for: the server reads the character and rolls.

use kit::{Cx, act, use_t};
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use super::widgets::{self, S, V};
use super::{App, Msg as Top, Route, icons, party, refusal};
use crate::engine::dice::parse_dice;
use crate::engine::dnd5e::signed;
use crate::engine::party::{PARTIES_PATH, PartyRoll, RollBody, SheetRequest, parse_label};
use crate::engine::rest;
use crate::engine::roll_log::{self, RollLogEntry};
use crate::engine::rolls::{self, D20Options, Degree, RollMode, RollOutcome};
use crate::engine::types::*;

/// One roll button of a sheet line: what it names and what it would roll here.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Spec {
    kind: String,
    name: String,
    bonus: i32,
    damage: String,
    step: usize,
    /// The skill's id, or the ability (or save) key.
    key: String,
    /// The attack's or Strike's place in the sheet's list.
    index: Option<usize>,
}

impl Spec {
    fn new(kind: &str, name: &str, bonus: i32) -> Self {
        Self { kind: kind.into(), name: name.into(), bonus, step: 1, ..Self::default() }
    }
    pub fn check(a: Ability, bonus: i32) -> Self {
        Self { key: a.word().into(), ..Self::new("check", a.name(), bonus) }
    }
    pub fn save(name: &str, key: &str, bonus: i32) -> Self {
        Self { key: key.into(), ..Self::new("save", name, bonus) }
    }
    pub fn skill(name: &str, id: &str, bonus: i32) -> Self {
        Self { key: id.into(), ..Self::new("skill", name, bonus) }
    }
    pub fn initiative(bonus: i32) -> Self {
        Self::new("initiative", "", bonus)
    }
    pub fn perception(bonus: i32) -> Self {
        Self::new("perception", "", bonus)
    }
    pub fn attack(name: &str, bonus: i32, damage: &str, index: usize) -> Self {
        Self { damage: damage.into(), index: Some(index), ..Self::new("attack", name, bonus) }
    }
    pub fn strike(name: &str, bonus: i32, damage: &str, step: usize, index: usize) -> Self {
        Self { damage: damage.into(), step, index: Some(index), ..Self::new("strike", name, bonus) }
    }
    pub fn damage(name: &str, damage: &str, index: usize) -> Self {
        Self { damage: damage.into(), index: Some(index), ..Self::new("damage", name, 0) }
    }

    fn what(&self) -> String {
        let t = use_t("character-rolls");
        let name: &str = &self.name;
        match self.kind.as_str() {
            "check" => t.with("what.check", "{{name}} check", &[("name", &name)]).into_owned(),
            "save" => t.with("what.save", "{{name}} save", &[("name", &name)]).into_owned(),
            "initiative" => t.s("what.initiative", "Initiative").into(),
            "perception" => t.s("what.perception", "Perception").into(),
            "attack" => t.with("what.attack", "{{name}} to hit", &[("name", &name)]).into_owned(),
            "strike" => {
                t.with("what.strike", "{{name}}, attack {{n}}", &[("name", &name), ("n", &self.step)]).into_owned()
            }
            "damage" => t.with("what.damage", "{{name}} damage", &[("name", &name)]).into_owned(),
            _ => self.name.clone(),
        }
    }

    /// The table request this line stands for.
    fn request(&self) -> Option<SheetRequest> {
        let ability = Ability::from_word(&self.key);
        match self.kind.as_str() {
            "initiative" => Some(SheetRequest::Initiative),
            "perception" => Some(SheetRequest::Perception),
            "skill" => (!self.key.is_empty()).then(|| SheetRequest::Skill { key: self.key.clone() }),
            "check" => ability.map(|ability| SheetRequest::Check { ability }),
            "save" => (ability.is_some() || matches!(self.key.as_str(), "fortitude" | "reflex" | "will"))
                .then(|| SheetRequest::Save { ability: self.key.clone() }),
            "attack" => self.index.map(|index| SheetRequest::Attack { index }),
            "damage" => self.index.map(|index| SheetRequest::Damage { index, critical: false }),
            "strike" => self.index.map(|index| SheetRequest::Strike { index, map: self.step.saturating_sub(1) }),
            _ => None,
        }
    }
}

/// A roll button on a sheet line's value; outside the player's own sheet, the value only.
pub fn button(spec: Spec, label: String, read_only: bool) -> Html {
    if read_only {
        return html! { span class="font-mono text-sm tabular-nums text-app-text" { (label) } };
    }
    let aria = use_t("character-rolls").with("button.roll", "Roll {{what}}", &[("what", &spec.what())]);
    html! {
        button type="button" aria-label=(aria) data-do=(act(&Top::Roll(Msg::Roll(spec))))
            class="rmhc-noprint inline-flex min-h-8 min-w-8 items-center justify-center gap-1 rounded-app-sm border border-app-border bg-app-surface px-2 font-mono text-sm tabular-nums text-app-text transition-[background-color,border-color,color] duration-100 hover:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:min-w-11" {
            (icons::dices("size-3.5"))
            (label)
        }
    }
}

struct Last {
    seq: u32,
    label: String,
    text: String,
    outcome: RollOutcome,
    /// On a 5e attack: its name and damage, so a critical can offer it.
    attack: Option<(String, String)>,
    kind: Option<String>,
}

#[derive(Default)]
pub struct Rolls {
    character: String,
    /// The party the sheet was opened from: the table switch exists only then.
    party: Option<String>,
    mode: RollMode,
    pinned: bool,
    error: Option<&'static str>,
    last: Option<Last>,
    log: Vec<RollLogEntry>,
    stored: Option<String>,
    seq: u32,
    pub(crate) table_on: bool,
    /// `table` or `gm`.
    visibility: String,
    pending: bool,
    table_last: Option<PartyRoll>,
}

impl Rolls {
    pub fn open(&mut self, character: &str, party: Option<String>) {
        *self = Rolls { character: character.into(), party, visibility: "table".into(), ..Rolls::default() };
    }

    /// Read once the sheet is open.
    pub fn read_log(&self, id: &str, cx: &mut Cx<Top>) {
        let key = roll_log::key(id);
        #[cfg(target_arch = "wasm32")]
        cx.run(move |send| send(Top::Roll(Msg::Log(super::browser::kept(&key)))));
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (key, cx);
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Log(Option<String>),
    Roll(Spec),
    Mode(RollMode),
    Pin,
    Free,
    Critical,
    Clear,
    Table(bool),
    Visibility(String),
    TableCritical(usize),
    #[serde(skip)]
    Answered(u16, String),
    RestCount(i32, i32),
    RestRun,
    #[serde(skip)]
    HitDie(u16, String),
}

fn words(cx: &mut Cx<Top>) -> impl FnMut() -> u32 + '_ {
    move || (cx.random() * 4_294_967_296.0) as u32
}

fn record(
    app: &mut App,
    label: String,
    outcome: RollOutcome,
    attack: Option<(String, String)>,
    kind: Option<String>,
    cx: &mut Cx<Top>,
) {
    let exhaustion = use_t("character-rolls").s("result.exhaustion", "exhaustion");
    let text = rolls::format_outcome(&outcome, exhaustion);
    let r = &mut app.rolls;
    let entry = RollLogEntry { at: cx.clock, label: label.clone(), text: text.clone(), total: outcome.total };
    let (log, stored) = roll_log::append(r.stored.as_deref(), entry);
    cx.store(&roll_log::key(&r.character), &stored);
    r.log = log;
    r.stored = Some(stored);
    r.seq += 1;
    r.last = Some(Last { seq: r.seq, label, text, outcome, attack, kind });
}

/// The DC the member typed, for Pathfinder.
fn typed_dc(app: &App) -> Option<i32> {
    let dc = app.draft("dc").trim();
    dc.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| kit::js::round(n) as i32)
}

fn ask_server(app: &mut App, body: &RollBody, then: fn(u16, String) -> Msg, cx: &mut Cx<Top>) {
    let Some(party) = &app.rolls.party else { return };
    let path = format!("{PARTIES_PATH}/{party}/rolls");
    app.rolls.pending = true;
    cx.send("POST", &path, Some(body), move |a| Top::Roll(then(a.status, a.text)));
}

/// Asks the server to roll `req` for the table.
fn for_table(app: &mut App, req: SheetRequest, cx: &mut Cx<Top>) {
    let five = app.character().is_some_and(|c| c.system() == GameSystem::Dnd5e);
    let body = RollBody {
        roll: req,
        mode: if five { app.rolls.mode } else { RollMode::Normal },
        visibility: app.rolls.visibility.clone(),
        dc: None,
    };
    ask_server(app, &body, Msg::Answered, cx);
    if five && !app.rolls.pinned {
        app.rolls.mode = RollMode::Normal;
    }
}

fn damage(app: &mut App, label: String, text: &str, critical: bool, cx: &mut Cx<Top>) {
    let pf = app.character().is_some_and(|c| c.system() == GameSystem::Pf2e);
    let out = rolls::roll_damage(text, !pf && critical, pf && critical, &mut words(cx));
    if let Some(out) = out {
        let kind = out.kind.clone();
        record(app, label, out, None, kind, cx);
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    match msg {
        Msg::Log(stored) => {
            app.rolls.log = roll_log::read(stored.as_deref());
            app.rolls.stored = stored;
        }
        Msg::Roll(spec) => {
            if app.rolls.table_on
                && app.rolls.party.is_some()
                && let Some(req) = spec.request()
            {
                return for_table(app, req, cx);
            }
            let what = spec.what();
            if spec.kind == "damage" {
                return damage(app, what, &spec.damage, false, cx);
            }
            let Some(c) = app.character() else { return };
            let five = c.system() == GameSystem::Dnd5e;
            let exhaustion = c.as_dnd5e().map_or(0, |c| c.exhaustion);
            let attack =
                matches!(spec.kind.as_str(), "attack" | "strike").then(|| (spec.name.clone(), spec.damage.clone()));
            let options = D20Options {
                bonus: spec.bonus,
                mode: if five { app.rolls.mode } else { RollMode::Normal },
                exhaustion,
                attack: five && attack.is_some(),
                dc: if five { None } else { typed_dc(app) },
            };
            let outcome = rolls::roll_d20(options, &mut words(cx));
            record(app, what, outcome, attack, None, cx);
            if five && !app.rolls.pinned {
                app.rolls.mode = RollMode::Normal;
            }
        }
        Msg::Mode(mode) => app.rolls.mode = mode,
        Msg::Pin => app.rolls.pinned = !app.rolls.pinned,
        Msg::Free => {
            let input = app.draft("free").to_owned();
            if app.rolls.table_on && app.rolls.party.is_some() {
                // The server rolls: check the notation here only to say what is wrong.
                let problem = match parse_dice(&input) {
                    Ok(terms) => rolls::within_sheet_limits(&terms).err().map(|e| e.word()),
                    Err(e) => Some(e.word()),
                };
                app.rolls.error = problem;
                if problem.is_none() {
                    for_table(app, SheetRequest::Free { notation: input.trim().into(), hit_die: None }, cx);
                }
                return;
            }
            let result = rolls::roll_free(&input, &mut words(cx));
            match result {
                Ok(outcome) => {
                    app.rolls.error = None;
                    record(app, input.trim().into(), outcome, None, None, cx);
                }
                Err(e) => app.rolls.error = Some(e.word()),
            }
        }
        Msg::Critical => {
            let Some((name, text)) = app.rolls.last.as_ref().and_then(|l| l.attack.clone()) else { return };
            let label =
                use_t("character-rolls").with("what.criticalDamage", "{{name}} critical damage", &[("name", &name)]);
            damage(app, label.into_owned(), &text, true, cx);
        }
        Msg::Clear => {
            cx.forget(&roll_log::key(&app.rolls.character));
            app.rolls.log.clear();
            app.rolls.stored = None;
        }
        Msg::Table(on) => app.rolls.table_on = on,
        Msg::Visibility(v) => app.rolls.visibility = if v == "gm" { v } else { "table".into() },
        Msg::TableCritical(index) => for_table(app, SheetRequest::Damage { index, critical: true }, cx),
        Msg::Answered(status, text) => {
            app.rolls.pending = false;
            match kit::json::read::<PartyRoll>(&text) {
                Some(roll) if (200..300).contains(&status) => app.rolls.table_last = Some(roll),
                _ => {
                    let why = refusal(&text);
                    app.toast(true, why, cx);
                }
            }
        }
        Msg::RestCount(die, n) => {
            if let Some(rest) = &mut app.editor.rest {
                rest.counts.retain(|c| c.0 != die);
                rest.counts.push((die, n));
            }
        }
        Msg::RestRun => {
            let Some(c) = app.character().and_then(Character::as_dnd5e) else { return };
            let chosen = rest::spendable(c, &app.editor.rest.as_ref().map_or(Vec::new(), |r| r.counts.clone()));
            // Largest dice first, one roll each, so every die is its own line in the log.
            let queue: Vec<i32> = rest::hit_dice_left(c)
                .iter()
                .flat_map(|p| {
                    std::iter::repeat_n(p.die, chosen.iter().find(|x| x.0 == p.die).map_or(0, |x| x.1).max(0) as usize)
                })
                .collect();
            let Some(state) = &mut app.editor.rest else { return };
            if state.busy {
                return;
            }
            state.busy = true;
            state.queue = queue;
            state.totals.clear();
            state.rolled.clear();
            roll_hit_dice(app, cx);
        }
        Msg::HitDie(status, text) => {
            app.rolls.pending = false;
            let roll = kit::json::read::<PartyRoll>(&text).filter(|_| (200..300).contains(&status));
            match roll {
                Some(roll) => {
                    hit_die(app, roll.total as i32);
                    app.rolls.table_last = Some(roll);
                    roll_hit_dice(app, cx);
                }
                None => {
                    // A die the table refused is not spent.
                    let why = refusal(&text);
                    app.toast(true, why, cx);
                    if let Some(state) = &mut app.editor.rest {
                        state.queue.clear();
                        if state.totals.is_empty() {
                            state.busy = false;
                        } else {
                            finish_rest(app, cx);
                        }
                    }
                }
            }
        }
    }
}

/// The die at the head of the queue came up `total`.
fn hit_die(app: &mut App, total: i32) {
    let Some(state) = &mut app.editor.rest else { return };
    if state.queue.is_empty() {
        return;
    }
    let die = state.queue.remove(0);
    state.totals.push(rest::hit_die_healing(total));
    match state.rolled.iter_mut().find(|r| r.0 == die) {
        Some(r) => r.1 += 1,
        None => state.rolled.push((die, 1)),
    }
}

fn roll_hit_dice(app: &mut App, cx: &mut Cx<Top>) {
    loop {
        let Some(die) = app.editor.rest.as_ref().and_then(|r| r.queue.first().copied()) else {
            return finish_rest(app, cx);
        };
        let Some(c) = app.character().and_then(Character::as_dnd5e) else { return };
        let con = crate::engine::dnd5e::ability_mod(crate::engine::dnd5e::ability_scores(c)[Ability::Con]);
        let modifier = if con == 0 { String::new() } else { signed(con) };
        let notation = format!("1d{die}{modifier}");
        if app.rolls.table_on && app.rolls.party.is_some() {
            let body = RollBody {
                roll: SheetRequest::Free { notation, hit_die: Some("hitDie".into()) },
                mode: RollMode::Normal,
                visibility: app.rolls.visibility.clone(),
                dc: None,
            };
            return ask_server(app, &body, Msg::HitDie, cx);
        }
        let result = rolls::roll_free(&notation, &mut words(cx));
        let Ok(out) = result else {
            if let Some(state) = &mut app.editor.rest {
                state.queue.clear();
                state.busy = false;
            }
            return;
        };
        let total = out.total as i32;
        let label = use_t("character-resources").s("rest.hitDie", "Hit Die");
        record(app, label.into(), out, None, None, cx);
        hit_die(app, total);
    }
}

fn finish_rest(app: &mut App, cx: &mut Cx<Top>) {
    let Some(state) = &mut app.editor.rest else { return };
    let input = rest::ShortRestInput { spent: state.rolled.clone(), healing: state.totals.iter().sum() };
    state.done = Some(state.totals.clone());
    state.busy = false;
    let Route::Character { id, .. } = &app.route else { return };
    let Some(Character::Dnd5e(c)) = app.roster.get(id) else { return };
    let next = Character::Dnd5e(rest::apply_short_rest(c, &input));
    let turn = app.roster.put(next, cx.clock);
    app.schedule(turn, cx);
}

fn error_text(error: &str) -> &'static str {
    let t = use_t("character-rolls");
    match error {
        "empty" => t.s("error.empty", "Type a roll such as 3d6+2."),
        "too-many-dice" => t.s("error.tooManyDice", "Too many dice in one term."),
        "too-many-sides" => t.s("error.tooManySides", "A die has too many faces."),
        "too-many-terms" => t.s("error.tooManyTerms", "Too many terms in one roll."),
        "bad-keep" => t.s("error.badKeep", "You cannot keep or drop that many dice."),
        "sheet-dice" => t.s("error.sheetDice", "A sheet roll can use at most 50 dice."),
        "sheet-sides" => t.s("error.sheetSides", "A sheet roll can use dice of at most 100 faces."),
        _ => t.s("error.syntax", "That is not dice notation. Use forms like d20, 3d6+2 or 4d6kh3."),
    }
}

/// `CopyButton`: it says "Copied" for a moment.
fn copy_button(app: &App, key: &str, value: &str, label: &str) -> Html {
    let done = use_t("c-ui").s("copied", "Copied");
    let copied = app.copied.as_ref().is_some_and(|c| c.0 == key);
    html! {
        button type="button" data-slot="button" class=(widgets::btn(V::Ghost, S::Sm)) data-do=(act(&Top::Copy(key.into(), value.into()))) {
            @if copied { (icons::check("text-site-success")) } @else { (icons::copy("")) }
            span { @if copied { (done) } @else { (label) } }
            span class="sr-only" role="status" aria-live="polite" { @if copied { (done) } }
        }
    }
}

/// The dice bar above a sheet.
pub fn bar(app: &App, c: &Character) -> Html {
    let t = use_t("character-rolls");
    let r = &app.rolls;
    let five = c.system() == GameSystem::Dnd5e;
    let table = r.party.is_some();
    let free = app.draft("free");
    let modes = [
        (RollMode::Normal, t.s("mode.normal", "Normal")),
        (RollMode::Advantage, t.s("mode.advantage", "Advantage")),
        (RollMode::Disadvantage, t.s("mode.disadvantage", "Disadvantage")),
    ];
    let legend = t.s("mode.legend", "d20 rolls");
    let degree = |d: Degree| match d {
        Degree::CriticalSuccess => t.s("degree.criticalSuccess", "Critical success"),
        Degree::Success => t.s("degree.success", "Success"),
        Degree::Failure => t.s("degree.failure", "Failure"),
        Degree::CriticalFailure => t.s("degree.criticalFailure", "Critical failure"),
    };
    html! {
        section class="rmhc-noprint flex flex-col gap-3 border-b border-app-border py-4" aria-label=(t.s("bar.title", "Dice")) {
            @if table { (table_controls(app, five)) }
            div class="flex flex-wrap items-end gap-x-6 gap-y-3" {
                @if five {
                    fieldset class="flex flex-wrap items-center gap-2" {
                        legend class="mb-1 text-sm font-medium text-app-text-muted" { (legend) }
                        div role="radiogroup" aria-label=(legend) class="flex gap-2" {
                            @for (mode, label) in modes {
                                label class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text has-[:checked]:border-app-accent has-[:checked]:bg-app-surface-active has-[:checked]:font-medium pointer-coarse:min-h-11" {
                                    input type="radio" name="rmhc-roll-mode" class="sr-only" checked[r.mode == mode]
                                        data-change=(act(&Top::Roll(Msg::Mode(mode))));
                                    (label)
                                }
                            }
                        }
                        label class="inline-flex min-h-9 items-center gap-2 text-sm text-app-text-muted pointer-coarse:min-h-11" {
                            (widgets::checkbox(r.pinned, None, &Top::Roll(Msg::Pin)))
                            (t.s("mode.pin", "Keep this mode"))
                        }
                    }
                } @else if !(table && r.table_on) {
                    label class="flex flex-col gap-1 text-sm" {
                        span class="font-medium text-app-text-muted" { (t.s("dc.label", "Target DC")) }
                        input data-slot="input" type="number" inputmode="numeric" class=(widgets::cn(widgets::INPUT, "w-28")) value=(app.draft("dc"))
                            placeholder=(t.s("dc.placeholder", "Optional")) data-input=(act(&Top::Draft("dc".into(), "$value".into())));
                    }
                }
                form class="flex items-end gap-2" {
                    label class="flex flex-col gap-1 text-sm" {
                        span class="font-medium text-app-text-muted" { (t.s("free.label", "Free roll")) }
                        input data-slot="input" class=(widgets::cn(widgets::INPUT, "w-40 font-mono")) value=(free) placeholder="3d6+2"
                            autocomplete="off" spellcheck="false" aria-invalid=[r.error.map(|_| "true")]
                            aria-describedby=[r.error.map(|_| "rmhc-free-error")]
                            data-input=(act(&Top::Draft("free".into(), "$value".into())));
                    }
                    (widgets::submit(V::Default, &Top::Roll(Msg::Free), false, html! { (t.s("free.roll", "Roll")) }))
                }
            }
            @if let Some(e) = r.error { p id="rmhc-free-error" class="text-sm text-app-danger" { (error_text(e)) } }
            div role="status" aria-live="polite" class="min-h-6" {
                @if let Some(last) = &r.last {
                    div data-key=(last.seq) class="flex flex-wrap items-baseline gap-x-3 gap-y-1" {
                        span class="text-sm font-medium text-app-text" { (last.label) }
                        span class="font-mono text-sm tabular-nums text-app-text-muted" { (last.text) }
                        @if last.outcome.critical { span class="text-sm font-medium text-app-text" { (t.s("result.critical", "Natural 20: critical hit")) } }
                        @if last.outcome.fumble { span class="text-sm font-medium text-app-text" { (t.s("result.fumble", "Natural 1: miss")) } }
                        @if let Some(d) = last.outcome.degree { span class="text-sm font-medium text-app-text" { (degree(d)) } }
                        @if let Some(kind) = last.kind.as_ref().filter(|k| !k.is_empty()) { span class="text-sm text-app-text-muted" { (kind) } }
                    }
                }
            }
            @if let Some(last) = &r.last {
                div class="flex flex-wrap items-center gap-2" {
                    @if (last.outcome.critical || last.outcome.degree == Some(Degree::CriticalSuccess)) && last.attack.is_some() {
                        (widgets::button(V::Default, S::Default, &Top::Roll(Msg::Critical), html! { (t.s("result.rollCritical", "Roll critical damage")) }))
                    }
                    (copy_button(app, "roll", &format!("{}: {}", last.label, last.text), t.s("result.copy", "Copy roll")))
                }
            }
            details class="text-sm" {
                summary class="min-h-9 cursor-pointer py-1.5 font-medium text-app-text-muted pointer-coarse:min-h-11" {
                    (t.with("log.title", "Roll log ({{n}})", &[("n", &r.log.len())]))
                }
                @if r.log.is_empty() {
                    p class="py-2 text-app-text-muted" { (t.s("log.empty", "No rolls yet.")) }
                } @else {
                    p class="py-1 text-xs text-app-text-muted" { (t.s("log.private", "Kept on this device only. Nobody else sees it.")) }
                    ul {
                        @for e in &r.log {
                            li class="flex flex-wrap items-baseline gap-x-3 border-b border-app-border py-1.5" {
                                span class="font-medium text-app-text" { (e.label) }
                                span class="font-mono text-xs tabular-nums text-app-text-muted" { (e.text) }
                            }
                        }
                    }
                    div class="flex flex-wrap gap-2 pt-2" {
                        @let all = r.log.iter().map(|e| format!("{}: {}", e.label, e.text)).collect::<Vec<_>>().join("\n");
                        (copy_button(app, "log", &all, t.s("log.copy", "Copy log")))
                        (widgets::button(V::Ghost, S::Default, &Top::Roll(Msg::Clear), html! { (t.s("log.clear", "Clear log")) }))
                    }
                }
            }
        }
    }
}

/// "Roll for the table": the switch, who sees it, the server's result and the critical follow-up.
fn table_controls(app: &App, five: bool) -> Html {
    let t = use_t("party-rolls");
    let r = &app.rolls;
    let last = r.table_last.as_ref();
    // The kept d20 of a 5e attack the server rolled.
    let natural = last.filter(|l| l.kind == "attack" && five).map_or(0, |l| match l.mode {
        RollMode::Advantage => l.dice.iter().copied().max().unwrap_or(0),
        RollMode::Disadvantage => l.dice.iter().copied().min().unwrap_or(0),
        RollMode::Normal => l.dice.first().copied().unwrap_or(0),
    });
    let attack = last.and_then(|l| parse_label(&l.label));
    let switch = t.s("switch", "Roll for the table");
    html! {
        div class="rmhc-noprint flex flex-col gap-2" {
            div class="flex flex-wrap items-center gap-x-5 gap-y-2" {
                div class="flex items-center gap-2" {
                    (widgets::switch(r.table_on, switch, None, &Top::Roll(Msg::Table(!r.table_on))))
                    span class="text-sm font-medium text-app-text" { (switch) }
                }
                @if r.table_on {
                    label class="flex items-center gap-2 text-sm" {
                        span class="text-app-text-muted" { (t.s("sees", "Who sees it")) }
                        select class=(widgets::select_class(false)) data-value=(r.visibility) data-change=(act(&Top::Roll(Msg::Visibility("$value".into())))) {
                            (widgets::option("table", &r.visibility, t.s("visibility.table", "The table")))
                            (widgets::option("gm", &r.visibility, t.s("visibility.gm", "Me and the game master")))
                        }
                    }
                }
            }
            @if r.table_on {
                p class="max-w-2xl text-xs text-app-text-muted" {
                    (t.s("hint", "The site rolls from your sheet and shows the result to the people you chose. Your device log is unchanged."))
                }
            }
            div role="status" aria-live="polite" class="min-h-6 text-sm text-app-text" {
                @if let Some(last) = last { (party::sentence(last)) }
            }
            @if r.table_on && natural == 20 && let Some(attack) = attack {
                div {
                    (widgets::button_off(V::Default, S::Default, &Top::Roll(Msg::TableCritical(attack.index)), r.pending,
                        html! { (t.s("critical", "Roll critical damage for the table")) }))
                }
            }
        }
    }
}
