//! One party: the summary table, the table's roll log, the turn order, and the controls of the game master and of a
//! player. What a viewer may see is decided by the server; this draws what it is sent.

use kit::{Cx, act, use_t};
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use super::dialog::Dialog;
use super::widgets::{self, S, V};
use super::{App, Msg as Top, Route, icons, refusal, sheet5e, sheetpf};
use crate::engine::dice::parse_dice;
use crate::engine::dnd5e::{DND5E_SKILLS, signed};
use crate::engine::party::{
    PARTIES_PATH, PARTY_EXTRA_NAME_MAX, PARTY_MAX_EXTRAS, PARTY_MAX_ORDER, PARTY_ORDER_VALUE_MAX, PARTY_REFETCH_MS,
    PARTY_ROLL_POLL_MS, PartyAnswer, PartyDetail, PartyMemberView, PartyRoll, PartyRollList, RenamePartyBody, RollBody,
    SharingBody, SheetAnswer, SheetRequest, SwapCharacterBody, TurnEntry, TurnLine, WriteOrderBody, parse_label,
};
use crate::engine::rolls::{self, D20Options, Degree, RollMode};
use crate::engine::summary::system_label;
use crate::engine::types::*;

/// A shared sheet: on its way, refused, or here.
type Sheet = Option<Result<Box<Character>, ()>>;

#[derive(Default)]
pub struct Party {
    /// `location.origin`, for the invite link.
    pub origin: String,
    id: String,
    /// Which polling is current: an older loop ends.
    turn_of: u32,
    data: Option<PartyDetail>,
    failed: bool,
    // The turn order as the game master edits it, against the version it was read at.
    order: Vec<TurnLine>,
    current: i32,
    version: i32,
    busy: bool,
    pick: String,
    /// The shared sheet that is open: whose, and what came.
    sheet: Option<(String, Sheet)>,
    // The table's rolls.
    rolls: Option<Result<PartyRollList, ()>>,
    older: Vec<PartyRoll>,
    older_next: Option<Option<String>>,
    loading_older: bool,
    earlier_failed: bool,
    said: String,
    seen: Option<String>,
    // The game master's roller.
    secret: bool,
    problem: bool,
    result: String,
    rolling: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Origin(String),
    #[serde(skip)]
    Loaded(String, u16, String),
    #[serde(skip)]
    Rolled(String, u16, String),
    Tick(u32),
    RollsTick(u32),
    Retry,
    RetryRolls,
    Earlier,
    #[serde(skip)]
    Older(String, u16, String),
    OpenSheet(String),
    #[serde(skip)]
    Sheet(String, u16, String),
    CloseSheet,
    AskRemove(String),
    AskRotate,
    AskDelete,
    AskLeave,
    AskRename,
    /// A write was answered: refused ones say why, and either way the party is read again.
    #[serde(skip)]
    Wrote(After, u16, String),
    Sharing(bool),
    Pick(String),
    Swap,
    Value(String, String),
    Current(i32),
    RollLine(String),
    RemoveLine(String),
    AddParty,
    AddExtra,
    Sort,
    SaveOrder,
    Next,
    Visibility(String),
    GmRoll,
    #[serde(skip)]
    GmRolled(u16, String),
}

/// What follows a write that went through.
#[derive(Clone)]
pub enum After {
    Nothing,
    /// The party is gone for this viewer.
    Leave,
    Removed(String),
    Swapped,
}

impl Party {
    pub fn leave(&mut self) {
        *self = Party { origin: std::mem::take(&mut self.origin), turn_of: self.turn_of + 1, ..Party::default() };
    }

    pub fn open(&mut self, id: &str, cx: &mut Cx<Top>) {
        self.id = id.into();
        self.read(cx);
        self.read_rolls(cx);
        cx.later(PARTY_REFETCH_MS, Top::Party(Msg::Tick(self.turn_of)));
        cx.later(PARTY_ROLL_POLL_MS, Top::Party(Msg::RollsTick(self.turn_of)));
    }

    fn read(&self, cx: &mut Cx<Top>) {
        let id = self.id.clone();
        cx.get(&format!("{PARTIES_PATH}/{id}"), move |a| Top::Party(Msg::Loaded(id, a.status, a.text)));
    }

    fn read_rolls(&self, cx: &mut Cx<Top>) {
        let id = self.id.clone();
        cx.get(&format!("{PARTIES_PATH}/{id}/rolls"), move |a| Top::Party(Msg::Rolled(id, a.status, a.text)));
    }

    /// The window has the reader again.
    pub fn refocus(&mut self, cx: &mut Cx<Top>) {
        if !self.id.is_empty() {
            self.read(cx);
            self.read_rolls(cx);
        }
    }

    fn dirty(&self) -> bool {
        self.data.as_ref().is_some_and(|p| self.order != p.order || self.current != p.turn_index)
    }
}

fn write(method: &'static str, path: String, body: Option<&impl Serialize>, after: After, cx: &mut Cx<Top>) {
    cx.send(method, &path, body, move |a| Top::Party(Msg::Wrote(after, a.status, a.text)));
}

fn path(app: &App, tail: &str) -> String {
    format!("{PARTIES_PATH}/{}{tail}", app.party.id)
}

pub fn rename(app: &mut App, name: String, cx: &mut Cx<Top>) {
    write("PATCH", path(app, ""), Some(&RenamePartyBody { name }), After::Nothing, cx);
}

pub fn remove(app: &mut App, user: String, cx: &mut Cx<Top>) {
    let to = path(app, &format!("/members/{user}"));
    write("DELETE", to, None::<&()>, After::Removed(user), cx);
}

pub fn rotate(app: &mut App, cx: &mut Cx<Top>) {
    write("POST", path(app, "/code"), None::<&()>, After::Nothing, cx);
}

pub fn delete(app: &mut App, cx: &mut Cx<Top>) {
    write("DELETE", path(app, ""), None::<&()>, After::Leave, cx);
}

pub fn leave(app: &mut App, cx: &mut Cx<Top>) {
    write("POST", path(app, "/leave"), None::<&()>, After::Leave, cx);
}

fn line_name(line: &TurnLine) -> String {
    if line.hidden == Some(true) {
        use_t("character-party").s("table.hiddenPlayer", "A player").into()
    } else {
        line.name.clone()
    }
}

fn send_order(app: &mut App, advance: bool, cx: &mut Cx<Top>) {
    if app.party.busy {
        return;
    }
    app.party.busy = true;
    let p = &app.party;
    let body = if advance {
        WriteOrderBody { op: "advance".into(), version: p.version, initiative: None, turn_index: None }
    } else {
        let initiative = p
            .order
            .iter()
            .map(|l| match (&*l.kind, &l.user_id) {
                ("member", Some(user)) => TurnEntry {
                    id: l.id.clone(),
                    kind: "member".into(),
                    user_id: Some(user.clone()),
                    name: None,
                    value: l.value,
                },
                _ => TurnEntry {
                    id: l.id.clone(),
                    kind: "extra".into(),
                    user_id: None,
                    name: Some(l.name.clone()),
                    value: l.value,
                },
            })
            .collect();
        WriteOrderBody {
            op: "set".into(),
            version: p.version,
            initiative: Some(initiative),
            turn_index: Some(p.current.min((p.order.len() as i32 - 1).max(0))),
        }
    };
    let to = path(app, "/order");
    write("PUT", to, Some(&body), After::Nothing, cx);
}

fn new_line_id(cx: &mut Cx<Top>) -> String {
    (0..10).map(|_| char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(cx.random() * 36.0) as usize % 36])).collect()
}

fn set_value(app: &mut App, id: &str, value: i32) {
    for l in app.party.order.iter_mut().filter(|l| l.id == id) {
        l.value = value.clamp(-PARTY_ORDER_VALUE_MAX, PARTY_ORDER_VALUE_MAX);
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    if let Msg::Origin(origin) = msg {
        app.party.origin = origin;
        return;
    }
    let here = matches!(&app.route, Route::Party { .. });
    if !here {
        return;
    }
    match msg {
        Msg::Origin(_) => {}
        Msg::Loaded(id, status, text) => {
            if id != app.party.id {
                return;
            }
            match kit::json::read::<PartyAnswer>(&text).filter(|_| (200..300).contains(&status)) {
                Some(answer) => {
                    let p = &mut app.party;
                    if p.data.is_none() || p.version != answer.party.order_version {
                        p.order.clone_from(&answer.party.order);
                        p.current = answer.party.turn_index;
                        p.version = answer.party.order_version;
                    }
                    p.data = Some(answer.party);
                    p.failed = false;
                }
                // A lost connection keeps what was read.
                None if app.party.data.is_none() || status == 403 || status == 404 => app.party.failed = true,
                None => {}
            }
        }
        Msg::Rolled(id, status, text) => {
            if id != app.party.id {
                return;
            }
            match kit::json::read::<PartyRollList>(&text).filter(|_| (200..300).contains(&status)) {
                Some(list) => {
                    // Each roll that arrives after the first load is read once; a roll of mine is already on screen.
                    if let Some(top) = list.rolls.first()
                        && app.party.seen.as_deref() != Some(&top.id)
                    {
                        if app.party.seen.is_some() && !top.mine {
                            app.party.said = announce(top);
                        }
                        app.party.seen = Some(top.id.clone());
                    }
                    app.party.rolls = Some(Ok(list));
                }
                None if !matches!(app.party.rolls, Some(Ok(_))) => app.party.rolls = Some(Err(())),
                None => {}
            }
        }
        Msg::Tick(turn) => {
            if turn == app.party.turn_of {
                if app.visible {
                    app.party.read(cx);
                }
                cx.later(PARTY_REFETCH_MS, Top::Party(Msg::Tick(turn)));
            }
        }
        Msg::RollsTick(turn) => {
            if turn == app.party.turn_of {
                if app.visible {
                    app.party.read_rolls(cx);
                }
                cx.later(PARTY_ROLL_POLL_MS, Top::Party(Msg::RollsTick(turn)));
            }
        }
        Msg::Retry => {
            app.party.failed = false;
            app.party.read(cx);
        }
        Msg::RetryRolls => {
            app.party.rolls = None;
            app.party.read_rolls(cx);
        }
        Msg::Earlier => {
            let next =
                app.party.older_next.clone().unwrap_or_else(|| {
                    app.party.rolls.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.next.clone())
                });
            let Some(next) = next else { return };
            app.party.loading_older = true;
            app.party.earlier_failed = false;
            let id = app.party.id.clone();
            cx.get(&path(app, &format!("/rolls?after={next}")), move |a| Top::Party(Msg::Older(id, a.status, a.text)));
        }
        Msg::Older(id, status, text) => {
            if id != app.party.id {
                return;
            }
            app.party.loading_older = false;
            match kit::json::read::<PartyRollList>(&text).filter(|_| (200..300).contains(&status)) {
                Some(page) => {
                    for r in page.rolls {
                        if !app.party.older.iter().any(|x| x.id == r.id) {
                            app.party.older.push(r);
                        }
                    }
                    app.party.older_next = Some(page.next);
                }
                None => app.party.earlier_failed = true,
            }
        }
        Msg::OpenSheet(user) => {
            let to = path(app, &format!("/sheet/{user}"));
            app.party.sheet = Some((user.clone(), None));
            cx.get(&to, move |a| Top::Party(Msg::Sheet(user, a.status, a.text)));
        }
        Msg::Sheet(user, status, text) => {
            if let Some((open, got)) = &mut app.party.sheet
                && *open == user
            {
                let sheet = kit::json::read::<SheetAnswer>(&text).filter(|_| (200..300).contains(&status));
                *got = Some(sheet.map(|s| Box::new(s.character)).ok_or(()));
            }
        }
        Msg::CloseSheet => app.party.sheet = None,
        Msg::AskRemove(user) => {
            let name = app
                .party
                .data
                .as_ref()
                .and_then(|p| p.members.iter().find(|m| m.user_id == user))
                .map(|m| m.name.clone());
            if let Some(name) = name {
                app.dialog = Some(Dialog::RemoveMember(user, name));
            }
        }
        Msg::AskRotate => app.dialog = Some(Dialog::RotateCode),
        Msg::AskDelete => app.dialog = Some(Dialog::DeleteParty),
        Msg::AskLeave => app.dialog = Some(Dialog::LeaveParty),
        Msg::AskRename => {
            if let Some(p) = &app.party.data {
                app.dialog = Some(Dialog::Rename(p.name.clone(), None));
            }
        }
        Msg::Wrote(after, status, text) => {
            app.party.busy = false;
            let ok = (200..300).contains(&status);
            if !ok {
                app.toast(true, refusal(&text), cx);
            }
            app.parties.changed(cx);
            match after {
                After::Leave if ok => return app.go(Route::Parties, cx),
                After::Removed(user) if ok => {
                    if app.party.sheet.as_ref().is_some_and(|s| s.0 == user) {
                        app.party.sheet = None;
                    }
                }
                After::Swapped if ok => app.party.pick = String::new(),
                _ => {}
            }
            app.party.read(cx);
        }
        Msg::Sharing(on) => {
            write("PUT", path(app, "/sharing"), Some(&SharingBody { sheet_shared: on }), After::Nothing, cx)
        }
        Msg::Pick(id) => app.party.pick = id,
        Msg::Swap => {
            if !app.party.pick.is_empty() {
                let body = SwapCharacterBody { character_id: app.party.pick.clone() };
                write("PUT", path(app, "/character"), Some(&body), After::Swapped, cx);
            }
        }
        // An emptied box, or a lone minus, is not a number yet.
        Msg::Value(id, v) => {
            if let Ok(n) = v.trim().parse::<f64>() {
                set_value(app, &id, kit::js::round(n) as i32);
            }
        }
        Msg::Current(i) => app.party.current = i,
        Msg::RollLine(id) => {
            let Some(line) = app.party.order.iter().find(|l| l.id == id) else { return };
            let bonus = if line.kind == "member" {
                app.party
                    .data
                    .as_ref()
                    .and_then(|p| p.members.iter().find(|m| Some(&m.user_id) == line.user_id.as_ref()))
                    .and_then(|m| m.summary.as_ref())
                    .map_or(0, |s| s.initiative)
            } else {
                0
            };
            let options = D20Options { bonus, mode: RollMode::Normal, exhaustion: 0, attack: false, dc: None };
            let out = rolls::roll_d20(options, &mut || (cx.random() * 4_294_967_296.0) as u32);
            set_value(app, &id, out.total as i32);
        }
        Msg::RemoveLine(id) => {
            if let Some(i) = app.party.order.iter().position(|l| l.id == id) {
                app.party.order.remove(i);
                if (i as i32) < app.party.current {
                    app.party.current -= 1;
                }
            }
        }
        Msg::AddParty => {
            let Some(data) = &app.party.data else { return };
            let missing: Vec<PartyMemberView> = data
                .members
                .iter()
                .filter(|m| !app.party.order.iter().any(|l| l.user_id.as_ref() == Some(&m.user_id)))
                .cloned()
                .collect();
            for m in missing {
                let name = m.summary.as_ref().map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or(m.name);
                let line = TurnLine {
                    id: new_line_id(cx),
                    kind: "member".into(),
                    user_id: Some(m.user_id),
                    name,
                    value: 0,
                    hidden: m.hidden.filter(|&h| h),
                };
                app.party.order.push(line);
            }
        }
        Msg::AddExtra => {
            let name = app.draft("extra").trim().to_owned();
            let extras = app.party.order.iter().filter(|l| l.kind == "extra").count();
            if name.is_empty() || extras >= PARTY_MAX_EXTRAS || app.party.order.len() >= PARTY_MAX_ORDER {
                return;
            }
            let id = new_line_id(cx);
            app.party.order.push(TurnLine { id, kind: "extra".into(), user_id: None, name, value: 0, hidden: None });
            app.drafts.remove("extra");
        }
        Msg::Sort => {
            let current = app.party.order.get(app.party.current.max(0) as usize).map(|l| l.id.clone());
            app.party.order.sort_by_key(|a| std::cmp::Reverse(a.value));
            app.party.current =
                app.party.order.iter().position(|l| Some(&l.id) == current.as_ref()).unwrap_or(0) as i32;
        }
        Msg::SaveOrder => {
            if app.party.dirty() {
                send_order(app, false, cx);
            }
        }
        Msg::Next => {
            if !app.party.dirty() && app.party.order.len() >= 2 {
                send_order(app, true, cx);
            }
        }
        Msg::Visibility(v) => app.party.secret = v == "secret",
        Msg::GmRoll => {
            let notation = app.draft("gm-notation").to_owned();
            let fine = parse_dice(&notation).is_ok_and(|terms| rolls::within_sheet_limits(&terms).is_ok());
            app.party.problem = !fine;
            if !fine || app.party.rolling {
                return;
            }
            app.party.rolling = true;
            let pf = app.party.data.as_ref().is_some_and(|p| p.system == GameSystem::Pf2e);
            let dc = app.draft("gm-dc").trim().parse::<f64>().ok().filter(|n| n.is_finite());
            let body = RollBody {
                roll: SheetRequest::Free { notation: notation.trim().into(), hit_die: None },
                mode: RollMode::Normal,
                visibility: if app.party.secret { "secret" } else { "table" }.into(),
                dc: dc.filter(|_| app.party.secret && pf).map(|n| (kit::js::round(n) as i32).clamp(0, 60)),
            };
            let to = path(app, "/rolls");
            cx.send("POST", &to, Some(&body), |a| Top::Party(Msg::GmRolled(a.status, a.text)));
        }
        Msg::GmRolled(status, text) => {
            app.party.rolling = false;
            match kit::json::read::<PartyRoll>(&text).filter(|_| (200..300).contains(&status)) {
                Some(roll) => {
                    app.party.result = announce(&roll);
                    app.party.read_rolls(cx);
                }
                None => app.toast(true, refusal(&text), cx),
            }
        }
    }
}

// ── Sentences ───────────────────────────────────────────────────────────────────────────────────────────────────────

fn capitalise(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The sentence's "what", from the rules key a roll is stored under.
fn what(roll: &PartyRoll) -> String {
    let t = use_t("party-rolls");
    let label: &str = &roll.label;
    let ability = || Ability::from_word(label).map_or_else(|| capitalise(label), |a| a.name().to_owned());
    let parsed = parse_label(label);
    match roll.kind.as_str() {
        "skill" if label == "lore" => t.s("what.lore", "Lore").into(),
        "skill" => DND5E_SKILLS.iter().find(|s| s.0 == label).map_or_else(|| capitalise(label), |s| s.1.to_owned()),
        "check" => t.with("what.check", "{{name}} check", &[("name", &ability())]).into_owned(),
        "save" => t.with("what.save", "{{name}} save", &[("name", &ability())]).into_owned(),
        "initiative" => t.s("what.initiative", "Initiative").into(),
        "perception" => t.s("what.perception", "Perception").into(),
        "attack" => t.s("what.attack", "Attack").into(),
        "damage" if parsed.is_some_and(|p| p.critical) => t.s("what.criticalDamage", "Critical damage").into(),
        "damage" => t.s("what.damage", "Damage").into(),
        "strike" => {
            t.with("what.strike", "Strike, attack {{n}}", &[("n", &(parsed.map_or(0, |p| p.map) + 1))]).into_owned()
        }
        _ if label == "hitDie" => {
            t.with("what.hitDie", "Hit Die, {{notation}}", &[("notation", &roll.notation)]).into_owned()
        }
        _ => roll.notation.clone(),
    }
}

/// The roller's name, and whether it is a member's own text.
fn who(roll: &PartyRoll) -> (String, bool) {
    let t = use_t("party-rolls");
    match roll.who.kind.as_str() {
        "gm" => (t.s("who.gm", "Game master").into(), false),
        "hidden" => (t.s("who.hidden", "A player").into(), false),
        "left" => (t.s("who.left", "A character who left").into(), false),
        _ => (
            roll.who
                .name
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| t.s("who.unnamed", "Unnamed character").into()),
            true,
        ),
    }
}

/// What a screen reader hears for one new roll.
pub fn announce(roll: &PartyRoll) -> String {
    use_t("party-rolls")
        .with(
            "live.rolled",
            "{{who}} rolled {{what}}: {{total}}",
            &[("who", &who(roll).0), ("what", &what(roll)), ("total", &kit::js::short(roll.total))],
        )
        .into_owned()
}

pub fn sentence(roll: &PartyRoll) -> Html {
    html! { (announce(roll)) }
}

// ── The page ────────────────────────────────────────────────────────────────────────────────────────────────────────

fn msg(m: Msg) -> Top {
    Top::Party(m)
}

fn row(title: &str, hint: &str, body: Html) -> Html {
    html! {
        section class="flex flex-col gap-2 border-b border-app-border pb-5" {
            h2 class="text-lg font-semibold text-app-text" { (title) }
            @if !hint.is_empty() { p class="max-w-2xl text-sm text-app-text-muted" { (hint) } }
            (body)
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("character-party");
    let back = widgets::button(
        V::Ghost,
        S::Default,
        &Top::Go(Route::Parties),
        html! { (icons::arrow_left("")) " " (t.s("view.back", "Parties")) },
    );
    let p = &app.party;
    if p.failed {
        return html! {
            div class="flex flex-col items-start gap-3" {
                (back)
                p role="alert" class="text-sm text-app-text" { (t.s("view.unavailable", "This party is not available. You may have left it, or it was deleted.")) }
                (widgets::button(V::Default, S::Default, &msg(Msg::Retry), html! { (t.s("view.retry", "Try again")) }))
            }
        };
    }
    let Some(party) = &p.data else {
        return html! {
            div class="flex flex-col gap-4" role="status" aria-label=(t.s("view.loading", "Loading the party…")) {
                div { (back) }
                (widgets::skeleton("h-8 w-64"))
                (widgets::skeleton("h-40 w-full"))
            }
        };
    };
    let gm = party.role == "gm";
    let code = party.invite_code.as_deref().filter(|c| !c.is_empty());
    let link = code
        .filter(|_| gm && !p.origin.is_empty())
        .map(|c| format!("{}/rmhcharacters?party={c}", p.origin))
        .unwrap_or_default();
    let owner = p.sheet.as_ref().and_then(|s| party.members.iter().find(|m| m.user_id == s.0));
    html! {
        div class="flex flex-col gap-6" data-key=(party.id) {
            div { (back) }
            header class="flex flex-col gap-1 border-b border-app-border pb-4" {
                h1 class="text-2xl font-semibold text-app-text" dir="auto" { (party.name) }
                p class="text-sm text-app-text-muted" { (system_label(party.system)) " · " (t.s("view.gm", "Game master")) ": " bdi { (party.gm) } }
            }
            (row(t.s("view.summary", "The party"), "", html! {
                @if party.members.is_empty() {
                    p class="text-sm text-app-text-muted" { (t.s("view.noMembers", "No one has brought a character yet. Send the invite link to your players.")) }
                } @else {
                    (table(party, gm))
                }
                @if let Some(code) = code.filter(|_| gm && !party.members.iter().any(|m| m.is_gm)) {
                    div {
                        (widgets::button(V::Default, S::Default, &Top::Go(Route::Join { code: code.into() }),
                            html! { (icons::plus("")) " " (t.s("view.bring", "Bring my own character")) }))
                    }
                }
            }))
            @if let (Some((_, got)), Some(owner)) = (&p.sheet, owner) {
                (shared_sheet(app, owner, got))
            }
            (table_rolls(app, party))
            (row(t.s("turn.title", "Turn order"),
                if gm { t.s("turn.hint", "Players read this and see changes within about twenty seconds.") } else { "" },
                if gm { order_editor(app, party) } else { order_list(party) }))
            @if gm {
                (row(t.s("invite.title", "Invite players"),
                    t.s("invite.hint", "Anyone with this link can join with a character of the same game. Change the code to stop old links working."),
                    html! {
                        div class="flex flex-wrap items-center gap-2" {
                            input data-slot="input" readonly class=(widgets::cn(widgets::INPUT, "min-w-0 flex-1")) value=(link)
                                aria-label=(t.s("invite.link", "Invite link"));
                            (widgets::button(V::Default, S::Default, &Top::Copy("invite".into(), link.clone()),
                                html! { (icons::copy("")) " " (t.s("invite.copy", "Copy link")) }))
                            (widgets::button(V::Default, S::Default, &msg(Msg::AskRotate),
                                html! { (icons::refresh_cw("")) " " (t.s("invite.rotate", "Change code")) }))
                        }
                    }))
                (row(t.s("manage.title", "Manage"), "", html! {
                    div class="flex flex-wrap gap-2" {
                        (widgets::button(V::Default, S::Default, &msg(Msg::AskRename), html! { (t.s("manage.rename", "Rename")) }))
                        (widgets::button(V::Danger, S::Default, &msg(Msg::AskDelete),
                            html! { (icons::trash2("")) " " (t.s("manage.delete", "Delete party")) }))
                    }
                }))
            } @else {
                (player_controls(app, party))
            }
        }
    }
}

fn table(party: &PartyDetail, gm: bool) -> Html {
    let t = use_t("character-party");
    let head = "px-2 py-2 text-left text-xs font-medium text-app-text-muted";
    let cell = "px-2 py-3 align-top text-sm text-app-text";
    let numeric = "px-2 py-3 align-top text-sm text-app-text font-mono tabular-nums";
    let perception = if party.system == GameSystem::Dnd5e {
        t.s("table.passive", "Passive Perception")
    } else {
        t.s("table.perception", "Perception")
    };
    let columns = [
        t.s("table.character", "Character"),
        t.s("table.ac", "AC"),
        t.s("table.hp", "HP"),
        t.s("table.conditions", "Conditions"),
        perception,
        t.s("table.speed", "Speed"),
        t.s("table.initiative", "Initiative"),
    ];
    html! {
        div class="overflow-x-auto" {
            table class="w-full min-w-[40rem] border-collapse" {
                caption class="sr-only" { (t.s("table.caption", "Characters in this party")) }
                thead {
                    tr class="border-b border-app-border" {
                        @for c in columns { th scope="col" class=(head) { (c) } }
                        @if gm { td class=(head) { span class="sr-only" { (t.s("table.actions", "Actions")) } } }
                    }
                }
                tbody {
                    @for m in &party.members {
                        @let s = m.summary.as_ref();
                        @let hidden = m.hidden == Some(true);
                        tr class="border-b border-app-border" data-key=(m.user_id) {
                            th scope="row" class="px-2 py-3 align-top text-sm text-app-text text-left font-normal" {
                                span class="block font-medium" dir="auto" {
                                    @match s.filter(|_| !hidden) {
                                        Some(s) if !s.name.is_empty() => (s.name),
                                        Some(_) => (t.s("table.unnamed", "Unnamed character")),
                                        None => "—",
                                    }
                                }
                                span class="block text-xs text-app-text-muted" {
                                    @if hidden { (t.s("table.hiddenPlayer", "A player")) } @else { bdi { (m.name) } }
                                    @if m.is_gm { " · " (t.s("table.gm", "game master")) }
                                }
                                @if !hidden {
                                    span class="block text-xs text-app-text-muted" {
                                        @if let Some(s) = s {
                                            @let line = s.ancestry.iter().filter(|a| !a.is_empty()).cloned()
                                                .chain(s.classes.iter().map(|k| format!("{} {}", k.name, k.level))).collect::<Vec<_>>().join(" · ");
                                            @if line.is_empty() { (t.with("table.level", "Level {{n}}", &[("n", &s.level)])) } @else { (line) }
                                        } @else {
                                            (t.s("table.unavailable", "This character could not be read."))
                                        }
                                    }
                                }
                            }
                            @if let Some(s) = s {
                                td class=(numeric) { (s.ac) }
                                td class=(numeric) {
                                    (kit::js::short(s.hp.current)) " / " (s.hp.max) @if s.hp.temp != 0.0 { " (+" (kit::js::short(s.hp.temp)) ")" }
                                }
                                td class=(cell) { @if s.conditions.is_empty() { "—" } @else { (s.conditions.join(", ")) } }
                                td class=(numeric) { @if party.system == GameSystem::Dnd5e { (s.perception) } @else { (signed(s.perception)) } }
                                td class=(numeric) { (s.speed) " ft" }
                                td class=(numeric) { (signed(s.initiative)) }
                            } @else {
                                td class=(numeric) { "—" }
                                td class=(numeric) { "—" }
                                td class=(cell) { "—" }
                                td class=(numeric) { "—" }
                                td class=(numeric) { "—" }
                                td class=(numeric) { "—" }
                            }
                            @if gm {
                                td class="px-2 py-3 align-top text-sm text-app-text whitespace-nowrap text-right" {
                                    @if m.sheet_shared {
                                        (widgets::button(V::Default, S::Sm, &msg(Msg::OpenSheet(m.user_id.clone())),
                                            html! { (icons::eye("")) " " (t.s("table.openSheet", "Open sheet")) }))
                                    } @else {
                                        span class="text-xs text-app-text-muted" { (t.s("table.notShared", "Sheet not shared")) }
                                    }
                                    @if !m.is_gm {
                                        @let name = if hidden { t.s("table.hiddenPlayer", "A player") } else { m.name.as_str() };
                                        button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&msg(Msg::AskRemove(m.user_id.clone()))))
                                            aria-label=(t.with("table.remove", "Remove {{name}}", &[("name", &name)])) { (icons::x("")) }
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

fn shared_sheet(app: &App, owner: &PartyMemberView, got: &Sheet) -> Html {
    let t = use_t("character-party");
    let name =
        owner.summary.as_ref().map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| owner.name.clone());
    html! {
        section aria-labelledby="party-sheet-title" class="flex flex-col gap-3 border-t border-app-border pt-4" {
            div class="flex items-center justify-between gap-3" {
                h2 id="party-sheet-title" class="text-lg font-semibold text-app-text" {
                    (t.with("sheet.title", "Sheet of {{name}} (read only)", &[("name", &name)]))
                }
                (widgets::button(V::Ghost, S::Default, &msg(Msg::CloseSheet), html! { (icons::x("")) " " (t.s("sheet.close", "Close")) }))
            }
            @match got {
                None => { p class="py-4 text-sm text-app-text-muted" { (t.s("sheet.loading", "Opening the sheet…")) } }
                Some(Err(())) => {
                    p role="alert" class="text-sm text-app-text" {
                        (t.s("sheet.unavailable", "This sheet is not available. The player may have stopped sharing it or left the party."))
                    }
                }
                Some(Ok(c)) => {
                    p class="text-xs text-app-text-muted" { (t.s("sheet.note", "Private notes and the portrait are never shared.")) }
                    @match c.as_ref() {
                        Character::Dnd5e(c) => (sheet5e::view(app, c, true)),
                        Character::Pf2e(c) => (sheetpf::view(app, c, true)),
                    }
                }
            }
        }
    }
}

fn roll_row(roll: &PartyRoll) -> Html {
    let t = use_t("party-rolls");
    let (name, member) = who(roll);
    let degree = |d: Degree| match d {
        Degree::CriticalSuccess => t.s("degree.criticalSuccess", "Critical success"),
        Degree::Success => t.s("degree.success", "Success"),
        Degree::Failure => t.s("degree.failure", "Failure"),
        Degree::CriticalFailure => t.s("degree.criticalFailure", "Critical failure"),
    };
    let dice = roll.dice.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    html! {
        li class="flex flex-col gap-1 border-b border-app-border py-2" data-key=(roll.id) {
            div class="flex flex-wrap items-baseline gap-x-3 gap-y-1" {
                span class="text-sm text-app-text" {
                    @if member { bdi class="font-medium" { (name) } } @else { span class="font-medium" { (name) } }
                    " " span class="text-app-text-muted" { (t.s("row.rolled", "rolled")) } " "
                    bdi { (what(roll)) }
                }
                span class="font-mono text-lg tabular-nums text-app-text" { (kit::js::short(roll.total)) }
                @if let Some(d) = roll.degree { span class="text-sm font-medium text-app-text" { (degree(d)) } }
                @if roll.visibility == "gm" { span class="text-xs text-app-text-muted" { (t.s("row.gmOnly", "Game master only")) } }
                @if roll.visibility == "secret" { span class="text-xs text-app-text-muted" { (t.s("row.secret", "Secret")) } }
                @if roll.mode == RollMode::Advantage { span class="text-xs text-app-text-muted" { (t.s("row.advantage", "Advantage")) } }
                @if roll.mode == RollMode::Disadvantage { span class="text-xs text-app-text-muted" { (t.s("row.disadvantage", "Disadvantage")) } }
                @if let Some(dc) = roll.dc { span class="text-xs text-app-text-muted" { (t.with("row.dc", "DC {{dc}}", &[("dc", &dc)])) } }
            }
            span class="font-mono text-xs tabular-nums text-app-text-muted" {
                (roll.notation) " (" (dice) ")" @if roll.modifier != 0.0 {
                    " " @if roll.modifier >= 0.0 { "+" } (kit::js::short(roll.modifier))
                }
            }
        }
    }
}

fn table_rolls(app: &App, party: &PartyDetail) -> Html {
    let t = use_t("party-rolls");
    let p = &app.party;
    let gm = party.role == "gm";
    let list = p.rolls.as_ref().and_then(|r| r.as_ref().ok());
    let newest: &[PartyRoll] = list.map_or(&[], |l| &l.rolls);
    let rows: Vec<&PartyRoll> =
        newest.iter().chain(p.older.iter().filter(|r| !newest.iter().any(|n| n.id == r.id))).collect();
    let next = p.older_next.clone().unwrap_or_else(|| list.and_then(|l| l.next.clone()));
    let mine = list.and_then(|l| l.mine.character_id.clone());
    html! {
        section aria-labelledby="table-rolls-title" class="flex flex-col gap-2 border-b border-app-border pb-5" {
            h2 id="table-rolls-title" class="text-lg font-semibold text-app-text" { (t.s("title", "Table rolls")) }
            p class="max-w-2xl text-sm text-app-text-muted" {
                @if gm {
                    (t.s("hint.gm", "Rolls the table makes appear here within a few seconds. Roll here for the table or in secret; players see only what is for the table."))
                } @else {
                    (t.s("hint.player", "Open your sheet from here and turn on \"Roll for the table\". The site rolls from your sheet, so the game master can trust the number."))
                }
            }
            p role="status" aria-live="polite" class="sr-only" { (p.said) }
            @if gm { (gm_roller(app, party.system)) }
            @if let Some(id) = mine.filter(|_| !gm) {
                div {
                    (widgets::button(V::Default, S::Default, &Top::Go(Route::Character { id, party: Some(party.id.clone()) }),
                        html! { (icons::dices("")) " " (t.s("open", "Open my sheet to roll")) }))
                }
            }
            @match &p.rolls {
                None => {
                    div role="status" aria-label=(t.s("loading", "Loading the rolls…")) class="flex flex-col gap-2" {
                        (widgets::skeleton("h-10 w-full"))
                        (widgets::skeleton("h-10 w-full"))
                    }
                }
                Some(Err(())) => {
                    div class="flex flex-col items-start gap-2" {
                        p role="alert" class="text-sm text-app-text" { (t.s("error", "The rolls could not be loaded.")) }
                        (widgets::button(V::Default, S::Default, &msg(Msg::RetryRolls), html! { (t.s("retry", "Try again")) }))
                    }
                }
                Some(Ok(_)) if rows.is_empty() => { p class="text-sm text-app-text-muted" { (t.s("empty", "No rolls yet.")) } }
                Some(Ok(_)) => { ul { @for r in &rows { (roll_row(r)) } } }
            }
            @if next.is_some() {
                div class="flex items-center gap-3" {
                    (widgets::button_off(V::Default, S::Default, &msg(Msg::Earlier), p.loading_older, html! { (t.s("earlier", "Show earlier")) }))
                    @if p.earlier_failed { span role="alert" class="text-sm text-app-text" { (t.s("earlierFailed", "Earlier rolls could not be loaded.")) } }
                }
            }
        }
    }
}

fn gm_roller(app: &App, system: GameSystem) -> Html {
    let t = use_t("party-rolls");
    let p = &app.party;
    let visibility = if p.secret { "secret" } else { "table" };
    html! {
        form class="flex flex-wrap items-end gap-2" {
            label class="flex flex-col gap-1 text-sm" {
                span class="font-medium text-app-text-muted" { (t.s("gm.notation", "Dice")) }
                input data-slot="input" class=(widgets::cn(widgets::INPUT, "w-40 font-mono")) value=(app.draft("gm-notation")) placeholder="1d20+5"
                    autocomplete="off" spellcheck="false" aria-invalid=[p.problem.then_some("true")]
                    aria-describedby=[p.problem.then_some("table-roll-problem")]
                    data-input=(act(&Top::Draft("gm-notation".into(), "$value".into())));
            }
            label class="flex flex-col gap-1 text-sm" {
                span class="font-medium text-app-text-muted" { (t.s("gm.visibility", "Who sees it")) }
                select class=(widgets::select_class(false)) data-value=(visibility) data-change=(act(&msg(Msg::Visibility("$value".into())))) {
                    (widgets::option("table", visibility, t.s("visibility.table", "The table")))
                    (widgets::option("secret", visibility, t.s("visibility.secret", "Only me")))
                }
            }
            @if p.secret && system == GameSystem::Pf2e {
                label class="flex flex-col gap-1 text-sm" {
                    span class="font-medium text-app-text-muted" { (t.s("gm.dc", "DC")) }
                    input data-slot="input" type="number" inputmode="numeric" class=(widgets::cn(widgets::INPUT, "w-24")) value=(app.draft("gm-dc"))
                        placeholder=(t.s("gm.dcPlaceholder", "Optional")) data-input=(act(&Top::Draft("gm-dc".into(), "$value".into())));
                }
            }
            (widgets::submit(V::Default, &msg(Msg::GmRoll), p.rolling, html! { (t.s("gm.roll", "Roll")) }))
            @if p.problem {
                p id="table-roll-problem" role="alert" class="basis-full text-sm text-app-danger" {
                    (t.s("invalid", "That is not dice notation. Use forms like d20, 3d6+2 or 4d6kh3, up to 50 dice."))
                }
            }
            p role="status" aria-live="polite" class="basis-full text-sm text-app-text-muted empty:hidden" { (p.result) }
        }
    }
}

/// What a player reads: the order, the current turn marked in words.
fn order_list(party: &PartyDetail) -> Html {
    let t = use_t("character-party");
    if party.order.is_empty() {
        return html! { p class="text-sm text-app-text-muted" { (t.s("turn.empty", "No turn order yet.")) } };
    }
    html! {
        ol class="flex flex-col" {
            @for (i, line) in party.order.iter().enumerate() {
                @let current = i as i32 == party.turn_index;
                li aria-current=[current.then_some("step")] class="flex items-center gap-3 border-b border-app-border py-2 text-sm" data-key=(line.id) {
                    span class="w-10 font-mono tabular-nums text-app-text-muted" { (line.value) }
                    span class={ "min-w-0 flex-1 truncate text-app-text" (if current { " font-semibold" } else { "" }) } dir="auto" { (line_name(line)) }
                    @if current { span class="text-xs font-medium text-app-text" { (t.s("turn.current", "Current turn")) } }
                }
            }
        }
    }
}

fn order_editor(app: &App, party: &PartyDetail) -> Html {
    let t = use_t("character-party");
    let p = &app.party;
    let dirty = p.dirty();
    let extras = p.order.iter().filter(|l| l.kind == "extra").count();
    let missing = party.members.iter().any(|m| !p.order.iter().any(|l| l.user_id.as_ref() == Some(&m.user_id)));
    let extra = app.draft("extra");
    html! {
        div class="flex flex-col gap-3" {
            @if p.order.is_empty() {
                p class="text-sm text-app-text-muted" { (t.s("turn.empty", "No turn order yet.")) }
            } @else {
                ol class="flex flex-col" {
                    @for (i, line) in p.order.iter().enumerate() {
                        @let name = line_name(line);
                        li class="flex flex-wrap items-center gap-2 border-b border-app-border py-2 text-sm" data-key=(line.id) {
                            input data-slot="input" type="number" inputmode="numeric" class=(widgets::cn(widgets::INPUT, "w-20")) value=(line.value)
                                min=(-PARTY_ORDER_VALUE_MAX) max=(PARTY_ORDER_VALUE_MAX)
                                aria-label=(t.with("turn.value", "Initiative for {{name}}", &[("name", &name)]))
                                data-change=(act(&msg(Msg::Value(line.id.clone(), "$value".into()))));
                            span class="min-w-0 flex-1 truncate text-app-text" dir="auto" { (name) }
                            @if i as i32 == p.current {
                                span class="text-xs font-medium text-app-text" { (t.s("turn.current", "Current turn")) }
                            } @else {
                                (widgets::button(V::Ghost, S::Xs, &msg(Msg::Current(i as i32)), html! { (t.s("turn.makeCurrent", "Make current")) }))
                            }
                            button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&msg(Msg::RollLine(line.id.clone()))))
                                aria-label=(t.with("turn.roll", "Roll initiative for {{name}}", &[("name", &name)])) { (icons::dices("")) }
                            button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&msg(Msg::RemoveLine(line.id.clone()))))
                                aria-label=(t.with("turn.removeLine", "Remove {{name}} from the order", &[("name", &name)])) { (icons::x("")) }
                        }
                    }
                }
            }
            div class="flex flex-wrap items-center gap-2" {
                @if missing {
                    (widgets::button(V::Default, S::Default, &msg(Msg::AddParty), html! { (icons::plus("")) " " (t.s("turn.addParty", "Add the party")) }))
                }
                form class="flex flex-wrap items-center gap-2" {
                    input data-slot="input" class=(widgets::cn(widgets::INPUT, "w-48")) value=(extra) maxlength=(PARTY_EXTRA_NAME_MAX) dir="auto"
                        aria-label=(t.s("turn.extraName", "Name of an extra, for example Goblin 1"))
                        placeholder=(t.s("turn.extraPlaceholder", "Goblin 1")) data-input=(act(&Top::Draft("extra".into(), "$value".into())));
                    (widgets::submit(V::Default, &msg(Msg::AddExtra),
                        extra.trim().is_empty() || extras >= PARTY_MAX_EXTRAS || p.order.len() >= PARTY_MAX_ORDER,
                        html! { (icons::plus("")) " " (t.s("turn.addExtra", "Add an extra")) }))
                }
            }
            div class="flex flex-wrap items-center gap-2" {
                (widgets::button_off(V::Default, S::Default, &msg(Msg::Sort), p.order.len() < 2, html! { (t.s("turn.sort", "Sort high to low")) }))
                (widgets::button_off(V::Primary, S::Default, &msg(Msg::SaveOrder), !dirty || p.busy, html! { (t.s("turn.save", "Save order")) }))
                (widgets::button_off(V::Default, S::Default, &msg(Msg::Next), dirty || p.busy || p.order.len() < 2,
                    html! { (icons::arrow_right("")) " " (t.s("turn.next", "Next turn")) }))
            }
            @if dirty { p role="status" class="text-xs text-app-text-muted" { (t.s("turn.unsaved", "Save the order before moving to the next turn.")) } }
        }
    }
}

fn player_controls(app: &App, party: &PartyDetail) -> Html {
    let t = use_t("character-party");
    let own: Vec<&Character> = app.roster.characters.iter().filter(|c| c.system() == party.system).collect();
    let pick = &app.party.pick;
    let sharing = party.members.iter().any(|m| m.sheet_shared);
    let share = t.s("player.share", "Let the game master open my full sheet");
    let swap = t.s("player.swap", "Bring a different character");
    row(
        t.s("player.title", "Your character in this party"),
        "",
        html! {
            div class="flex items-start gap-3" {
                (widgets::switch(sharing, share, Some("party-share-hint"), &msg(Msg::Sharing(!sharing))))
                div class="flex flex-col gap-1" {
                    span class="text-sm font-medium text-app-text" { (share) }
                    span id="party-share-hint" class="max-w-xl text-sm text-app-text-muted" {
                        (t.s("player.shareHint", "Off by default. Only the game master can open it, read only, and never your notes or portrait. Turn it off any time."))
                    }
                }
            }
            div class="flex flex-wrap items-end gap-2" {
                label class="flex flex-col gap-1 text-sm" {
                    span class="font-medium text-app-text-muted" { (swap) }
                    select class=(widgets::select_class(true)) aria-label=(swap) data-value=(pick) data-change=(act(&msg(Msg::Pick("$value".into())))) {
                        option value="" { (t.s("player.choose", "Choose a character")) }
                        @for c in &own {
                            option value=(c.id) selected[c.id == *pick] {
                                @if c.name.is_empty() { (t.s("player.unnamed", "Unnamed character")) } @else { (c.name) }
                            }
                        }
                    }
                }
                (widgets::button_off(V::Default, S::Default, &msg(Msg::Swap), pick.is_empty(), html! { (t.s("player.swapConfirm", "Swap")) }))
                (widgets::button(V::Danger, S::Default, &msg(Msg::AskLeave), html! { (t.s("player.leave", "Leave party")) }))
            }
        },
    )
}
