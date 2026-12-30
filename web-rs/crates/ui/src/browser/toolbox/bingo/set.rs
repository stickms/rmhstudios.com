//! One set (`BingoSetPage`, `BingoEdit`, `BingoPaper`, `BingoPlay`): kept in step with the account or this device while
//! the page is up, its cards dealt here, and the game being played with them kept on this device.
//! Its words are those of `use_t("toolbox")`, through `Ctx`: the build reads this line to carry them.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement};

use super::acts::{self, Pick};
use super::{Paint, paper, share, store};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::toolbox::kit::{self, Did, Tool};
use crate::browser::{api, listen, stay};
use crate::calc::tool::bingo::sync::{Saving, Status, Sync, Then, Timer, View};
use crate::calc::tool::bingo::view::{self, Ctx, Game};
use crate::calc::tool::bingo::{self as cards, Card, Goal, Kind, Play, Setup};
use crate::islands::dialogs::Confirm;

/// How often a set other people may be changing is read again: by someone editing it, and by someone looking at it.
const EDITOR_MS: u32 = 4000;
const VIEWER_MS: u32 = 30_000;
/// Spare squares past a full card, so cards differ in what is on them and not only in where it sits.
const SPARE: usize = 12;
const AI_TIMEOUT_MS: u32 = 60_000;

#[derive(Default)]
struct Ai {
    busy: Option<&'static str>,
    failed: bool,
    added: usize,
}

struct Dealt {
    cards: Vec<Card>,
    pool: Vec<String>,
    key: String,
    of: Setup,
}

struct State {
    sync: Sync,
    /// The tab asked for, by the address and then by the reader.
    tab: Option<String>,
    /// The card a player's link points at, counted from 0.
    player: bool,
    index: usize,
    /// The game as kept: it belongs to one deal, and returns when the list does.
    game: Play,
    /// What someone who cannot change the set plays for on their own device.
    own_goal: Option<Goal>,
    follow: bool,
    layout: usize,
    call_list: bool,
    keeping: bool,
    ai: Ai,
    paint: Paint,
    dealt: Option<Rc<Dealt>>,
    /// What the room holds: whether it may be edited, and the tab drawn (with `!` when it has no cards).
    room: Option<bool>,
    drawn: String,
    timer: Option<TimeoutHandle>,
    poll: Option<(u32, IntervalHandle)>,
    printed: Option<(Element, Setup)>,
}

#[derive(Clone)]
struct Page {
    tool: Tool,
    c: Rc<Ctx>,
    id: Rc<str>,
    device: bool,
    state: Rc<RefCell<State>>,
}

async fn sleep(ms: i32) {
    let wait = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = JsFuture::from(wait).await;
}

/// The cards and calls of `setup`, dealt once for each change.
fn dealt(state: &mut State) -> Rc<Dealt> {
    let setup = &state.sync.setup;
    if let Some(held) = &state.dealt
        && held.of == *setup
    {
        return held.clone();
    }
    let new = Rc::new(Dealt {
        cards: cards::deal_cards(setup),
        pool: cards::call_pool(setup),
        key: cards::deal_key(setup),
        of: setup.clone(),
    });
    state.dealt = Some(new.clone());
    new
}

impl Page {
    fn root(&self) -> &Element {
        &self.tool.root
    }

    fn spot(&self, name: &str) -> Option<Element> {
        find(self.root(), &["[data-o='", name, "']"].concat())
    }

    async fn read(&self, since: &str) -> Result<Option<View>, u16> {
        if self.device {
            return store::read(&self.id, since);
        }
        let mut path = acts::set_path(&self.id);
        if !since.is_empty() {
            path += "?since=";
            path += &crate::address::segment(since);
        }
        let answer = api::get::<Value>(&path).await.map_err(|e| e.status)?;
        if answer["set"].is_null() {
            return Ok(None);
        }
        serde_json::from_value(answer["set"].clone()).map(Some).map_err(|_| 0)
    }

    async fn save(&self, setup: &Setup, base: &str) -> Result<String, u16> {
        if self.device {
            return store::save(&self.id, setup, base);
        }
        let body = json!({ "setup": setup, "base": base });
        let answer = api::send::<Value>("PUT", &acts::set_path(&self.id), &body).await.map_err(|e| e.status)?;
        answer["version"].as_str().map(str::to_owned).ok_or(0)
    }

    fn timer(&self, timer: Option<Timer>) {
        let Some(timer) = timer else { return };
        let mut state = self.state.borrow_mut();
        if let Some(held) = state.timer.take() {
            held.clear();
        }
        if let Timer::Set(ms) = timer {
            state.timer = self.later(ms);
        }
    }

    fn later(&self, ms: u32) -> Option<TimeoutHandle> {
        let this = self.clone();
        set_timeout_with_handle(move || this.flush(), Duration::from_millis(u64::from(ms))).ok()
    }

    /// Saves now.
    fn flush(&self) {
        {
            let mut state = self.state.borrow_mut();
            if let Some(held) = state.timer.take() {
                held.clear();
            }
            if state.sync.running {
                return;
            }
        }
        let this = self.clone();
        spawn_local(async move { this.push().await });
    }

    async fn push(&self) {
        loop {
            let next = self.state.borrow_mut().sync.to_send();
            self.draw();
            let Some((setup, base)) = next else { break };
            match self.save(&setup, &base).await {
                Ok(version) => self.state.borrow_mut().sync.accepted(version),
                Err(status) => {
                    let mut then = Some(self.state.borrow_mut().sync.refused(status));
                    if then == Some(Then::Reread) {
                        let answer = self.read("").await;
                        then = self.state.borrow_mut().sync.reread(answer);
                    }
                    match then {
                        None | Some(Then::Reread) => {}
                        Some(Then::Retry(ms)) => {
                            let timer = self.later(ms);
                            self.state.borrow_mut().timer = timer;
                            break;
                        }
                        Some(Then::Stop) => break,
                    }
                }
            }
        }
        self.draw();
    }

    /// Takes in what others saved.
    async fn check(&self) {
        let (version, tag) = {
            let state = self.state.borrow();
            if !state.sync.may_check() {
                return;
            }
            (state.sync.version().to_owned(), state.sync.tag().to_owned())
        };
        let answer = self.read(&tag).await;
        let quiet = matches!(answer, Ok(None));
        let timer = self.state.borrow_mut().sync.checked(&version, answer);
        self.timer(timer);
        if !quiet {
            self.draw();
        }
    }

    fn poll(&self) {
        let mut state = self.state.borrow_mut();
        let every = match &state.sync.view {
            Some(view) if view.shared && state.sync.status == Status::Open => {
                if view.viewer() {
                    VIEWER_MS
                } else {
                    EDITOR_MS
                }
            }
            _ => 0,
        };
        if state.poll.as_ref().map_or(0, |(ms, _)| *ms) == every {
            return;
        }
        if let Some((_, held)) = state.poll.take() {
            held.clear();
        }
        if every == 0 {
            return;
        }
        let this = self.clone();
        let tick = move || {
            if crate::browser::visible() && this.root().is_connected() {
                let this = this.clone();
                spawn_local(async move { this.check().await });
            }
        };
        state.poll = set_interval_with_handle(tick, Duration::from_millis(u64::from(every))).ok().map(|h| (every, h));
    }

    fn change(&self, edit: impl FnOnce(&mut Setup)) {
        let timer = self.state.borrow_mut().sync.change(edit);
        self.timer(timer);
        self.draw();
    }

    /* ── Drawing ── */

    /// The places of the tab `at` and what stands in each.
    fn regions(&self, state: &mut State, at: &str, dealt: &Dealt) -> Vec<(&'static str, String)> {
        let c = &self.c;
        let setup = state.sync.setup.clone();
        let index = state.index.min(dealt.cards.len().saturating_sub(1));
        match at {
            "edit" => {
                let topic = self.tool.text("topic");
                let ready = cards::trim(&topic).encode_utf16().count() >= 3 && state.ai.busy.is_none();
                vec![
                    ("count", view::square_count(c, dealt.pool.len())),
                    ("hint", view::list_hint(c, &setup, dealt.pool.len())),
                    ("ai-buttons", view::ai_buttons(c, !dealt.pool.is_empty(), ready, state.ai.busy)),
                    ("preview", view::preview(c, &setup, &dealt.cards, index, true)),
                ]
            }
            "print" => vec![
                ("per-page", view::layout_chips(c, setup.kind, state.layout)),
                ("paper", view::preview(c, &setup, &dealt.cards, index, false)),
            ],
            _ => {
                let (play, goal) = game_of(state, dealt);
                let game = Game {
                    setup: &setup,
                    cards: &dealt.cards,
                    pool: &dealt.pool,
                    play: &play,
                    index,
                    goal,
                    follow: state.follow,
                };
                let called = &play.called;
                let left = dealt.pool.iter().filter(|v| !called.contains(v)).count();
                let (card, under) = view::hand(c, &game);
                vec![
                    ("called", view::called_of(c, called.len(), dealt.pool.len())),
                    ("stage", view::stage(c, setup.kind, called)),
                    ("before", view::before(c, setup.kind, called)),
                    ("calls", view::calls(c, left, called.len(), !play.marks.is_empty())),
                    ("goals", view::goal_chips(c, setup.kind, goal)),
                    ("winners", view::winners(c, &game.standing(), index)),
                    ("board", view::board(setup.kind, &dealt.pool, called)),
                    ("card", card),
                    ("under", under),
                ]
            }
        }
    }

    fn whole(&self, state: &mut State, at: &str, can_edit: bool, dealt: &Dealt) -> String {
        let c = &self.c;
        let setup = state.sync.setup.clone();
        let index = state.index.min(dealt.cards.len().saturating_sub(1));
        match at {
            "edit" => view::edit_panel(c, &setup, &dealt.cards, dealt.pool.len(), index),
            _ if dealt.cards.is_empty() => view::no_cards(c, can_edit),
            "print" => view::print_panel(c, &setup, &dealt.cards, index, state.layout, state.call_list),
            _ => {
                let (play, goal) = game_of(state, dealt);
                let game = Game {
                    setup: &setup,
                    cards: &dealt.cards,
                    pool: &dealt.pool,
                    play: &play,
                    index,
                    goal,
                    follow: state.follow,
                };
                view::play_panel(c, &game, state.player)
            }
        }
    }

    fn draw(&self) {
        self.draw_now(false);
    }

    /// Brings the page up to the state. Priming, it only takes note: the server's drawing is the state's.
    fn draw_now(&self, priming: bool) {
        let c = &self.c;
        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            state.paint.priming = priming;
            let root = self.root().clone();
            match state.sync.status {
                Status::Loading => return,
                Status::Missing | Status::Failed => {
                    let html = if state.sync.status == Status::Missing {
                        view::missing(c, &self.id, self.device)
                    } else {
                        view::unopened(c)
                    };
                    if state.room.take().is_some() || state.drawn != "gone" {
                        if let Some(room) = self.spot("room").filter(|_| !priming) {
                            room.set_inner_html(&html);
                        }
                        state.drawn = "gone".into();
                        state.paint.forget();
                        self.tool.out("name", c.t.s("bingo-set", "Bingo set"));
                        for place in ["standing", "actions"] {
                            if let Some(place) = self.spot(place).filter(|_| !priming) {
                                place.set_inner_html("");
                            }
                        }
                    }
                }
                Status::Open => {
                    let Some(shown) = state.sync.view.clone() else { return };
                    let saving = state.sync.saving;
                    let setup = state.sync.setup.clone();
                    let can_edit = !shown.viewer();
                    let at = view::tab_of(state.tab.as_deref(), can_edit, state.player);
                    let dealt = dealt(state);
                    self.tool.out("name", &c.name(&setup.title));
                    state.paint.put(&root, "standing", view::standing(c, &shown, saving, self.device));
                    state.paint.put(&root, "actions", view::actions(c, &shown, self.device, state.keeping));
                    let empty = at != "edit" && dealt.cards.is_empty();
                    let drawn = if empty { format!("{at}!") } else { at.to_owned() };
                    if state.room != Some(can_edit) {
                        // The tabs depend on whether the set may be edited.
                        let linkable = matches!(shown.visibility.as_str(), "UNLISTED" | "PUBLIC");
                        let panels: String = ["edit", "print", "play"]
                            .into_iter()
                            .filter(|id| can_edit || *id != "edit")
                            .map(|id| view::panel("view", id, id == at, ""))
                            .collect();
                        let copy = if !can_edit && linkable { view::copy_link(c, &self.id) } else { String::new() };
                        let html = format!(
                            r#"<div class="bg-notices" data-o="notices"></div>{}<div class="bg-panels">{panels}</div>{copy}"#,
                            view::set_tabs(c, can_edit, at)
                        );
                        if let Some(room) = self.spot("room").filter(|_| !priming) {
                            room.set_inner_html(&html);
                        }
                        state.room = Some(can_edit);
                        state.drawn.clear();
                        state.paint.forget();
                        state.paint.put(&root, "standing", view::standing(c, &shown, saving, self.device));
                        state.paint.put(&root, "actions", view::actions(c, &shown, self.device, state.keeping));
                    }
                    state.paint.put(&root, "notices", view::notices(c, &self.id, &shown, saving, self.device));
                    if let Some(panels) = find::<Element>(&root, ".bg-panels") {
                        set_style(&panels, "--bingo-accent", Some(&setup.accent));
                    }
                    if state.drawn != drawn {
                        let html = self.whole(state, at, can_edit, &dealt);
                        for panel in all::<Element>(&root, "[data-panel]") {
                            let own = panel.get_attribute("data-panel").is_some_and(|p| p == format!("view:{at}"));
                            set_attr(&panel, "hidden", (!own).then_some(""));
                            if !priming {
                                panel.set_inner_html(if own { &html } else { "" });
                            }
                        }
                        state.drawn = drawn;
                        // What was just written is what each place holds.
                        if !empty {
                            state.paint.priming = true;
                            for (name, html) in self.regions(state, at, &dealt) {
                                state.paint.put(&root, name, html);
                            }
                            state.paint.priming = priming;
                        }
                    } else if !empty {
                        for (name, html) in self.regions(state, at, &dealt) {
                            state.paint.put(&root, name, html);
                        }
                    }
                    if !priming && !empty {
                        self.fields(state, at, &dealt);
                    }
                    // Sheets printed before a change are not this set's any more.
                    if state.printed.as_ref().is_some_and(|(_, of)| *of != setup)
                        && let Some((sheets, _)) = state.printed.take()
                    {
                        sheets.remove();
                    }
                }
            }
        }
        if !priming {
            self.poll();
        }
    }

    /// What the reader may be writing in is changed only where it differs.
    fn fields(&self, state: &mut State, at: &str, dealt: &Dealt) {
        let setup = &state.sync.setup;
        let index = state.index.min(dealt.cards.len().saturating_sub(1));
        let switch = |name: &str, on: bool| {
            if let Some(switch) = self.tool.get::<Element>(&["[role=switch][data-f='", name, "']"].concat()) {
                self.tool.check(&switch, on);
            }
        };
        match at {
            "edit" => {
                for (name, value) in [
                    ("title", &setup.title),
                    ("header", &setup.header),
                    ("accent", &setup.accent),
                    ("freeText", &setup.free_text),
                ] {
                    self.tool.put(name, value);
                }
                let focused = document().active_element();
                if let Some(count) = self.tool.get::<Element>("[data-f='cards']")
                    && focused.as_ref() != Some(&count)
                {
                    self.tool.put("cards", &setup.cards.to_string());
                }
                if let Some(area) = self.tool.get::<HtmlTextAreaElement>("[data-f='text']") {
                    let was = area.value();
                    if was != setup.text {
                        // Someone else's change landed: the caret stays on the line it was on.
                        let place = |at: Result<Option<u32>, JsValue>| {
                            let caret = at.ok().flatten().unwrap_or_default() as usize;
                            cards::keep_caret(&was, &setup.text, caret) as u32
                        };
                        let (start, end) = (place(area.selection_start()), place(area.selection_end()));
                        area.set_value(&setup.text);
                        if focused.as_deref() == Some(area.as_ref()) {
                            let _ = area.set_selection_range(start, end.max(start));
                        }
                    }
                }
                for chip in all::<Element>(self.root(), "[data-chips='size'] button") {
                    let on = chip.get_attribute("data-id") == Some(setup.size.to_string());
                    set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
                }
                switch("free", setup.free);
                self.tool.show("free-text", cards::has_free(setup));
                self.tool.show("free", !(setup.kind == Kind::Words && setup.size == 4));
                if let Some(added) = self.spot("ai-added") {
                    let words = if state.ai.added == 0 {
                        String::new()
                    } else {
                        self.c
                            .t
                            .count(
                                "bingo-ai-added",
                                "Added {{count}} square. Edit the list as you like.",
                                "Added {{count}} squares. Edit the list as you like.",
                                state.ai.added,
                            )
                            .into_owned()
                    };
                    if added.text_content().as_deref() != Some(&words) {
                        added.set_text_content(Some(&words));
                    }
                }
                if let Some(failed) = self.spot("ai-failed") {
                    set_attr(&failed, "hidden", (!state.ai.failed).then_some(""));
                }
            }
            "play" => {
                let marked =
                    state.game.key == dealt.key && state.game.marks.get(&(index as u32)).is_some_and(|m| !m.is_empty());
                self.tool.disable("clear-marks", !marked);
                switch("follow", state.follow);
            }
            _ => switch("call-list", state.call_list),
        }
    }

    /* ── Doing ── */

    fn keep_game(&self, state: &State) {
        store::write_game(&self.id, &state.game, state.index);
    }

    /// Changes the game of the deal on the page, keeps it and draws it.
    fn play(&self, edit: impl FnOnce(&mut Play, usize, &Dealt)) {
        {
            let mut state = self.state.borrow_mut();
            let dealt = dealt(&mut state);
            let (mut play, _) = game_of(&state, &dealt);
            let index = state.index.min(dealt.cards.len().saturating_sub(1));
            edit(&mut play, index, &dealt);
            state.game = play;
            self.keep_game(&state);
        }
        self.draw();
    }

    fn go_to(&self, index: usize) {
        {
            let mut state = self.state.borrow_mut();
            state.index = index;
            self.keep_game(&state);
        }
        self.draw();
    }

    fn pick_tab(&self, tab: String) {
        self.state.borrow_mut().tab = Some(tab.clone());
        // The part of the page that is open is in its address.
        let location = window().location();
        if let (Ok(path), Ok(search), Ok(history)) = (location.pathname(), location.search(), window().history()) {
            let mut pairs: Vec<&str> =
                search.trim_start_matches('?').split('&').filter(|p| !p.is_empty() && !p.starts_with("tab=")).collect();
            let named = format!("tab={tab}");
            pairs.push(&named);
            let url = format!("{path}?{}", pairs.join("&"));
            let state = history.state().unwrap_or(JsValue::NULL);
            let _ = history.replace_state_with_url(&state, "", Some(&url));
        }
        self.draw();
    }

    fn shuffle(&self) {
        let playing = {
            let mut state = self.state.borrow_mut();
            let dealt = dealt(&mut state);
            !game_of(&state, &dealt).0.called.is_empty()
        };
        let this = self.clone();
        spawn_local(async move {
            if playing {
                let c = &this.c;
                let question = Confirm {
                    title: c.t.s("bingo-reshuffle-title", "Shuffle every card?").to_owned(),
                    description: Some(
                        c.t.s(
                            "bingo-reshuffle-body",
                            "The game in progress ends, and cards you already handed out will not match this set.",
                        )
                        .to_owned(),
                    ),
                    confirm_label: Some(c.t.s("bingo-shuffle", "Shuffle cards").to_owned()),
                    ..Confirm::default()
                };
                let Ok(answer) = crate::browser::lazy::confirm(question).await else { return };
                if !answer.await {
                    return;
                }
            }
            let mut words = kit::random_word;
            let seed = cards::new_seed(&mut words);
            this.change(|s| s.seed = seed);
        });
    }

    fn restart(&self) {
        let this = self.clone();
        spawn_local(async move {
            let c = &this.c;
            let question = Confirm {
                title: c.t.s("bingo-restart-title", "Start a new game?").to_owned(),
                description: Some(
                    c.t.s("bingo-restart-body", "Every call and every mark is cleared. The cards stay the same.")
                        .to_owned(),
                ),
                confirm_label: Some(c.t.s("bingo-restart", "New game").to_owned()),
                ..Confirm::default()
            };
            let Ok(answer) = crate::browser::lazy::confirm(question).await else { return };
            if answer.await {
                this.play(|play, _, _| {
                    play.called.clear();
                    play.marks.clear();
                });
            }
        });
    }

    /// "Write squares about …": sends the topic, and for Add the list as it stands, only when a button is pressed.
    fn ask(&self, mode: &'static str) {
        let topic = cards::trim(&self.tool.text("topic")).to_owned();
        let (kept, needed) = {
            let mut state = self.state.borrow_mut();
            if state.ai.busy.is_some() || topic.encode_utf16().count() < 3 {
                return;
            }
            let dealt = dealt(&mut state);
            state.ai = Ai { busy: Some(mode), failed: false, added: 0 };
            let kept = if mode == "add" { dealt.pool.clone() } else { Vec::new() };
            (kept, cards::items_needed(&state.sync.setup))
        };
        self.draw();
        let this = self.clone();
        spawn_local(async move {
            let count = (needed + SPARE).saturating_sub(kept.len()).clamp(cards::AI_MIN_COUNT, cards::AI_MAX_COUNT);
            let mut body = json!({ "topic": topic, "count": count });
            if !kept.is_empty() {
                let existing: Vec<&String> = kept
                    .iter()
                    .filter(|s| s.encode_utf16().count() <= cards::AI_ITEM_MAX)
                    .take(cards::AI_EXISTING_MAX)
                    .collect();
                body["existing"] = json!(existing);
            }
            let answer = api::post_within::<Value>("/api/toolbox/bingo-ai", &body, AI_TIMEOUT_MS).await;
            let items: Option<Vec<String>> =
                answer.as_ref().ok().and_then(|a| serde_json::from_value(a["items"].clone()).ok());
            this.state.borrow_mut().ai.busy = None;
            match (answer, items) {
                (Ok(answer), Some(items)) => {
                    this.state.borrow_mut().ai.added = items.len();
                    let title = answer["title"].as_str().unwrap_or_default().to_owned();
                    let mut list = kept;
                    list.extend(items);
                    this.change(|setup| {
                        setup.text = list.join("\n");
                        if !title.is_empty() && (mode == "replace" || cards::trim(&setup.title).is_empty()) {
                            setup.title = title;
                        }
                    });
                }
                _ => {
                    this.state.borrow_mut().ai.failed = true;
                    this.draw();
                }
            }
        });
    }

    fn save_picture(&self, button: Element, all_cards: bool) {
        let (setup, dealt, index) = {
            let mut state = self.state.borrow_mut();
            let dealt = dealt(&mut state);
            let index = state.index.min(dealt.cards.len().saturating_sub(1));
            (state.sync.setup.clone(), dealt, index)
        };
        let buttons: Vec<Element> = all(self.root(), "[data-act='png'], [data-act='zip']");
        for other in &buttons {
            set_attr(other, "disabled", Some(""));
        }
        set_attr(&button, "aria-busy", Some("true"));
        if let Some(failed) = self.spot("save-failed") {
            set_attr(&failed, "hidden", Some(""));
        }
        let this = self.clone();
        spawn_local(async move {
            let c = &this.c;
            let title = cards::trim(&setup.title);
            let title = if title.is_empty() { c.t.s("bingo-file", "Bingo") } else { title };
            let stem = cards::files::safe_name(title, "bingo");
            let made = async {
                if !all_cards {
                    let blob = paper::picture(c, &setup, dealt.cards.get(index)?, index).await?;
                    return Some((blob, format!("{stem} {}.png", index + 1)));
                }
                let mut files = Vec::new();
                for (i, card) in dealt.cards.iter().enumerate() {
                    let blob = paper::picture(c, &setup, card, i).await?;
                    files.push((format!("{stem} {}.png", i + 1), kit::bytes(&blob).await?));
                }
                Some((kit::blob(&cards::files::zip(&files), "application/zip")?, format!("{stem}.zip")))
            }
            .await;
            match made {
                Some((blob, name)) => kit::save(&blob, &name),
                None => {
                    if let Some(failed) = this.spot("save-failed") {
                        set_attr(&failed, "hidden", None);
                    }
                }
            }
            for other in &buttons {
                set_attr(other, "disabled", None);
            }
            set_attr(&button, "aria-busy", None);
        });
    }

    fn print(&self) {
        let mut state = self.state.borrow_mut();
        let dealt = dealt(&mut state);
        if let Some((sheets, _)) = state.printed.take() {
            sheets.remove();
        }
        let setup = state.sync.setup.clone();
        let list = if state.call_list { dealt.pool.as_slice() } else { &[] };
        state.printed = paper::print(&self.c, &setup, &dealt.cards, state.layout, list).map(|sheets| (sheets, setup));
    }

    fn open_menu(&self, anchor: &Element) {
        let (view, title, setup) = {
            let state = self.state.borrow();
            let Some(view) = state.sync.view.clone() else { return };
            (view, state.sync.setup.title.clone(), state.sync.setup.clone())
        };
        let linkable = matches!(view.visibility.as_str(), "UNLISTED" | "PUBLIC");
        let mut picks = Vec::new();
        if !view.viewer() {
            picks.push(Pick::Copy);
        }
        if view.role != "owner" && linkable && self.c.session {
            picks.push(Pick::Report);
        }
        if view.member {
            picks.push(Pick::Leave);
        }
        if view.role == "owner" {
            picks.push(Pick::Delete);
        }
        let this = self.clone();
        acts::menu(&self.c, anchor, &picks, move |pick| {
            let (this, title, setup) = (this.clone(), title.clone(), setup.clone());
            match pick {
                Pick::Share => {}
                Pick::Report => acts::report(&this.id),
                Pick::Copy => spawn_local(async move { acts::copy_of(&this.c, &setup).await }),
                Pick::Leave => spawn_local(async move {
                    if acts::leave(&this.c, &this.id, &title).await {
                        stay::go(&this.c.home);
                    }
                }),
                Pick::Delete => spawn_local(async move {
                    if acts::remove(&this.c, &this.id, &title).await {
                        stay::go(&this.c.home);
                    }
                }),
            }
        });
    }

    fn share(&self) {
        let of = {
            let mut state = self.state.borrow_mut();
            let dealt = dealt(&mut state);
            let Some(view) = &state.sync.view else { return };
            share::Of {
                id: self.id.to_string(),
                title: state.sync.setup.title.clone(),
                visibility: view.visibility.clone(),
                owner: view.role == "owner",
                cards: dealt.cards.len(),
                index: state.index.min(dealt.cards.len().saturating_sub(1)),
            }
        };
        let this = self.clone();
        share::open(
            self.c.clone(),
            of,
            Rc::new(move || {
                let this = this.clone();
                spawn_local(async move { this.check().await });
            }),
        );
    }

    /// Off this device and onto the account, where it can be shared.
    fn move_to_account(&self) {
        self.state.borrow_mut().keeping = true;
        self.draw();
        let this = self.clone();
        spawn_local(async move {
            this.flush();
            while this.state.borrow().sync.running {
                sleep(50).await;
            }
            match acts::keep(&this.c, &[this.id.to_string()]).await {
                Some(next) => {
                    let to = acts::address(&this.c, &next);
                    if window().location().replace(&to).is_err() {
                        stay::go(&to);
                    }
                }
                None => {
                    this.state.borrow_mut().keeping = false;
                    this.draw();
                }
            }
        });
    }

    fn heard(&self, did: &Did) {
        let value = |name: &str| did.on.get_attribute(name).unwrap_or_default();
        let number = |name: &str| value(name).parse::<usize>().unwrap_or_default();
        if !did.act {
            match did.name.as_str() {
                "view" => self.pick_tab(value("data-tab")),
                "title" => {
                    let typed = self.tool.text("title");
                    self.change(|s| s.title = typed);
                }
                "header" => {
                    let typed = self.tool.text("header");
                    self.change(|s| s.header = typed);
                }
                "freeText" => {
                    let typed = self.tool.text("freeText");
                    self.change(|s| s.free_text = typed);
                }
                "accent" => {
                    let typed = self.tool.text("accent");
                    self.change(|s| s.accent = typed);
                }
                "text" => {
                    let typed = self.tool.text("text");
                    self.change(|s| s.text = cards::cut(&typed, cards::TEXT_MAX));
                }
                // What is typed stays as typed until it is a number in range.
                "cards" => {
                    let n = self.tool.num("cards").floor();
                    if n >= 1.0 {
                        self.change(|s| s.cards = n.min(f64::from(cards::MAX_CARDS)) as u32);
                    }
                }
                "free" => {
                    let on = self.tool.on("free");
                    self.change(|s| s.free = on);
                }
                "follow" => {
                    self.state.borrow_mut().follow = value("aria-checked") == "true";
                    self.draw();
                }
                "call-list" => self.state.borrow_mut().call_list = value("aria-checked") == "true",
                "topic" => self.draw(),
                _ => {}
            }
            return;
        }
        match did.name.as_str() {
            "share" => self.share(),
            "keep" => self.move_to_account(),
            "copy-set" => {
                let setup = self.state.borrow().sync.setup.clone();
                let c = self.c.clone();
                spawn_local(async move { acts::copy_of(&c, &setup).await });
            }
            "menu" => self.open_menu(&did.on),
            "to-edit" => {
                // After this press has been heard: the tabs' own listener cannot be entered from inside itself.
                if let Some(tab) = self.tool.get::<HtmlElement>("[data-tab='edit']") {
                    set_timeout(move || tab.click(), Duration::ZERO);
                }
            }
            "copy-link" => share::copy(&value("data-path")),
            "chip" => match value("data-chip").as_str() {
                "size" => {
                    let size = number("data-id") as u8;
                    self.change(|s| s.size = size);
                }
                "per-page" => {
                    let kind = self.state.borrow().sync.setup.kind;
                    let at = view::layouts(kind).iter().position(|l| l.per_page as usize == number("data-id"));
                    self.state.borrow_mut().layout = at.unwrap_or_default();
                    self.draw();
                }
                _ => {
                    let Some(goal) = Goal::of(&value("data-id")) else { return };
                    let can_edit = self.state.borrow().sync.view.as_ref().is_some_and(|v| !v.viewer());
                    if can_edit {
                        self.change(|s| s.goal = goal);
                    } else {
                        self.state.borrow_mut().own_goal = Some(goal);
                        self.draw();
                    }
                }
            },
            "prev" => {
                let index = self.state.borrow().index;
                self.go_to(index.saturating_sub(1));
            }
            "next" => {
                let index = {
                    let mut state = self.state.borrow_mut();
                    let count = dealt(&mut state).cards.len();
                    (state.index + 1).min(count.saturating_sub(1))
                };
                self.go_to(index);
            }
            "winner" => self.go_to(number("data-card")),
            "shuffle" => self.shuffle(),
            "ai" => self.ask(if value("data-mode") == "add" { "add" } else { "replace" }),
            "submit" => {
                let empty = dealt(&mut self.state.borrow_mut()).pool.is_empty();
                self.ask(if empty { "replace" } else { "add" });
            }
            "square" => {
                let cell = number("data-cell");
                self.play(|play, index, _| {
                    let marks = play.marks.entry(index as u32).or_default();
                    match marks.iter().position(|c| *c == cell) {
                        Some(at) => {
                            marks.remove(at);
                        }
                        None => marks.push(cell),
                    }
                });
            }
            "clear-marks" => self.play(|play, index, _| {
                play.marks.insert(index as u32, Vec::new());
            }),
            "call" => self.play(|play, _, dealt| {
                let mut words = kit::random_word;
                if let Some(next) = cards::draw_call(&dealt.pool, &play.called, &mut words) {
                    play.called.push(next);
                }
            }),
            "ball" => {
                let ball = value("data-value");
                self.play(|play, _, _| match play.called.iter().position(|v| *v == ball) {
                    Some(at) => {
                        play.called.remove(at);
                    }
                    None => play.called.push(ball),
                });
            }
            "undo" => self.play(|play, _, _| {
                play.called.pop();
            }),
            "restart" => self.restart(),
            "print" => self.print(),
            "png" => self.save_picture(did.on.clone(), false),
            "zip" => self.save_picture(did.on.clone(), true),
            _ => {}
        }
    }
}

/// The game of the deal on the page, and what is played for.
fn game_of(state: &State, dealt: &Dealt) -> (Play, Goal) {
    let setup = &state.sync.setup;
    let viewer = state.sync.view.as_ref().is_some_and(View::viewer);
    let goal = state.own_goal.filter(|_| viewer).unwrap_or(setup.goal);
    let play = if state.game.key == dealt.key { state.game.clone() } else { Play::empty(&dealt.key) };
    (play, cards::goal_of(setup.kind, goal))
}

pub fn attach(tool: Tool) {
    let attr = |name: &str| tool.root.get_attribute(name).unwrap_or_default();
    let id: Rc<str> = attr("data-id").into();
    let c = Rc::new(Ctx::new(attr("data-home"), crate::browser::member().is_some()));
    let device = cards::is_device(&id);
    let address = web_sys::UrlSearchParams::new_with_str(&window().location().search().unwrap_or_default()).ok();
    let query = |name: &str| address.as_ref().and_then(|a| a.get(name));
    let card = query("card").and_then(|c| c.parse::<usize>().ok()).filter(|c| (1..=200).contains(c)).map(|c| c - 1);
    let (game, index) = store::game(&id);
    let seed: Option<View> = tool.root.get_attribute("data-seed").and_then(|s| serde_json::from_str(&s).ok());
    let tab = query("tab").filter(|t| matches!(t.as_str(), "edit" | "print" | "play"));
    let page = Page {
        tool: tool.clone(),
        c,
        id: id.clone(),
        device,
        state: Rc::new(RefCell::new(State {
            sync: Sync::new(if device { 250 } else { 1000 }),
            tab,
            player: card.is_some(),
            index: card.unwrap_or_default(),
            game: Play::default(),
            own_goal: None,
            follow: true,
            layout: 0,
            call_list: true,
            keeping: false,
            ai: Ai::default(),
            paint: Paint::default(),
            dealt: None,
            room: None,
            drawn: String::new(),
            timer: None,
            poll: None,
            printed: None,
        })),
    };

    // The server drew the set as it was read: take note of that, then bring in what this device keeps.
    let drawn = seed.is_some();
    if let Some(view) = seed {
        {
            let mut state = page.state.borrow_mut();
            state.sync.opened(Ok(view));
            let can_edit = state.sync.view.as_ref().is_some_and(|v| !v.viewer());
            let at = view::tab_of(state.tab.as_deref(), can_edit, state.player);
            let empty = at != "edit" && dealt(&mut state).cards.is_empty();
            state.room = Some(can_edit);
            state.drawn = if empty { format!("{at}!") } else { at.to_owned() };
        }
        page.draw_now(true);
    }
    {
        let mut state = page.state.borrow_mut();
        state.game = game;
        if card.is_none() {
            state.index = index;
        } else {
            page.keep_game(&state);
        }
    }
    if drawn {
        // What was typed before this arrived is kept.
        let typed: Vec<(&str, String)> = ["title", "header", "text"]
            .into_iter()
            .filter(|name| tool.get::<Element>(&["[data-f='", name, "']"].concat()).is_some())
            .map(|name| (name, tool.text(name)))
            .collect();
        for (name, value) in typed {
            let timer = page.state.borrow_mut().sync.change(|s| match name {
                "title" => s.title = value,
                "header" => s.header = value,
                _ => s.text = value,
            });
            page.timer(timer);
        }
        page.draw();
    } else {
        let opening = page.clone();
        spawn_local(async move {
            // A device set that is not here, and an account set the server did not draw.
            let answer = match opening.read("").await {
                Ok(Some(view)) => Ok(view),
                Ok(None) => Err(0),
                Err(status) => Err(status),
            };
            if !opening.device && answer.is_err() && opening.root().query_selector(".bg-empty").ok().flatten().is_some()
            {
                return;
            }
            opening.state.borrow_mut().sync.opened(answer);
            opening.draw();
        });
    }

    let hearing = page.clone();
    tool.hear(move |_, did| hearing.heard(did));

    let leaving = page.clone();
    listen(&tool.root, "focusout", false, move |event| {
        let count = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if count.is_some_and(|t| t.get_attribute("data-f").as_deref() == Some("cards")) {
            // Removing a focused field says this too, while the page is being drawn.
            if let Ok(cards) = leaving.state.try_borrow().map(|s| s.sync.setup.cards) {
                leaving.tool.put("cards", &cards.to_string());
            }
        }
    });
    // Leaving the tab saves, coming back reads.
    let seen = page.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if crate::browser::visible() {
            let this = seen.clone();
            spawn_local(async move { this.check().await });
        } else {
            seen.flush();
        }
    });
    let gone = page.clone();
    listen(&window(), "pagehide", false, move |_| {
        acts::close_menu();
        gone.flush();
        if let Some((sheets, _)) = gone.state.borrow_mut().printed.take() {
            sheets.remove();
        }
    });
    let held = page.clone();
    listen(&window(), "beforeunload", false, move |event: Event| {
        let unsaved = {
            let state = held.state.borrow();
            state.sync.status == Status::Open && state.sync.dirty() && state.sync.saving != Saving::Closed
        };
        if unsaved {
            held.flush();
            event.prevent_default();
            let _ = js_sys::Reflect::set(&event, &"returnValue".into(), &"".into());
        }
    });
}
