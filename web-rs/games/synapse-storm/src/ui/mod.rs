//! The screens, and what happens between them. The rules are `engine`'s; this keeps the run's timers, its cards, the
//! settings, the account's side of a run and the hub's, and picks what is shown.

mod art;
mod board;
mod browser;
mod card;
mod hub;
mod matches;
mod menu;
mod sfx;

use kit::{Answer, Cx, Game, Html, Key, Live, Start, html, use_t};
use serde::{Deserialize, Serialize};

use card::Card;
pub use card::{Drag, Press, Wait};
use hub::{DISPLAY_NAME, Mp};
use matches::Matches;

use crate::engine::dice::Dice;
use crate::engine::run::{Env, Run, Say};
use crate::engine::types::{Category, Flags, Profile, Status};

/// The words of the game.
const NS: &str = "c-synapse-storm";
const SETTINGS: &str = "synapse-storm-settings";
const CUSTOM_STORM: &str = "synapse-storm:custom-storm";

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Start,
    Custom,
    Restart,
    Menu,
    EndRun,
    ToggleSettings,
    ToggleCustom,
    Pick(Category),
    Music(String),
    Sfx(String),
    Card(String, Press),
    Drag(String, Drag),
    HoldPower(String),
    Dismiss,
    Share,
    ShareClose,
    ShareCopy,
    ShareNative,
    Multi,
    Back,
    Name(String),
    Connect,
    Code(String),
    Create,
    Join,
    Ready,
    StartMatch,
    LeaveLobby,
    ReturnToLobby,
    CopyCode,
    CopyLink,
    OpenMatches,
    CloseMatches,
    MatchesTab,
    RivalsTab,
    OpenRival(usize),
    MoreMatches,
    RetryMatches,
    /// The spawn timer, the tick and the hum, each with the run's number: one of an earlier run is late.
    #[serde(skip)]
    Spawn(u32),
    #[serde(skip)]
    Tick(u32),
    #[serde(skip)]
    Ambient(u32),
    #[serde(skip)]
    Waited(String, Wait),
    #[serde(skip)]
    Solve(String, bool),
    #[serde(skip)]
    Profile(Answer),
    #[serde(skip)]
    Assists(Answer),
    #[serde(skip)]
    Scores(Answer),
    #[serde(skip)]
    Refresh(u32),
    #[serde(skip)]
    Scored(Answer),
    #[serde(skip)]
    Shared(Answer),
    #[serde(skip)]
    Copied(bool, bool),
    #[serde(skip)]
    Uncopy(bool, u32),
    #[serde(skip)]
    Heard(Live),
    #[serde(skip)]
    Countdown,
    #[serde(skip)]
    Matches(u32, bool, Answer),
    #[serde(skip)]
    Rivals(u32, Answer),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Top {
    Main,
    Multi,
}

/// `engine/settings.ts`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub music_volume: f64,
    pub sfx_volume: f64,
}

impl Settings {
    fn read(raw: Option<String>) -> Self {
        #[derive(Default, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        struct Kept {
            music_volume: Option<f64>,
            sfx_volume: Option<f64>,
        }
        let kept: Kept = raw.and_then(|raw| kit::json::read(&raw)).unwrap_or_default();
        Self {
            music_volume: kept.music_volume.unwrap_or(0.25).clamp(0.0, 1.0),
            sfx_volume: kept.sfx_volume.unwrap_or(0.3).clamp(0.0, 1.0),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    rank: i64,
    user_id: String,
    display_name: String,
    high_score: f64,
    #[serde(default)]
    max_combo: i64,
    #[serde(default)]
    peak_difficulty: f64,
}

#[derive(Deserialize)]
struct Board {
    leaderboard: Vec<Row>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Moment {
    kind: String,
    score: f64,
    previous: Option<f64>,
    rank: Option<f64>,
}

pub struct Sheet {
    /// The moment's id and address.
    made: Option<(String, String)>,
    error: Option<String>,
    copy_failed: bool,
}

pub struct Storm {
    top: Top,
    run: Run,
    cards: Vec<(String, Card)>,
    /// The assists of the run on screen.
    flags: Flags,
    user_id: Option<String>,
    has_hub: bool,
    sound: Settings,
    settings_open: bool,
    custom_open: bool,
    picked: Vec<Category>,
    /// The run's number, which its timers carry.
    timers: u32,
    /// The categories of the training storm on screen.
    training: Option<Vec<Category>>,
    /// A run that waits for its assists.
    pending: bool,
    assists_on: bool,
    /// None while it is being read.
    scores: Option<Vec<Row>>,
    refreshing: u32,
    score_saved: bool,
    new_best: bool,
    moment: Option<Moment>,
    moment_gone: bool,
    ranked: Option<bool>,
    share: Option<Sheet>,
    /// The full board's colour, and when it last changed.
    saturated: bool,
    colored_at: f64,
    /// The card whose field last took the keyboard.
    focused: Option<String>,
    mp: Mp,
    matches: Matches,
    stored_name: String,
    stored_id: Option<String>,
    /// The lobby an invite link names, until it is joined.
    invite: Option<String>,
    /// The seconds left before a match, while they are counted.
    seconds: Option<i64>,
    copied_code: u32,
    copied_link: u32,
}

/// `toFixed(1)`.
fn tenth(value: f64) -> String {
    let tenths = (value * 10.0).round() as i64;
    [&(tenths / 10).to_string(), ".", &(tenths % 10).abs().to_string()].concat()
}

/// `sanitizeLobbyCode`.
fn lobby_code(raw: &str) -> Option<String> {
    let code = raw.trim();
    let fine = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let good = (3..=32).contains(&code.len())
        && code.bytes().all(fine)
        && code.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric());
    good.then(|| code.to_owned())
}

impl Storm {
    fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|(had, _)| had == id).map(|(_, card)| card)
    }

    /// Does something to the run, lets its sounds and reports be heard, and keeps the cards to its puzzles.
    fn engine<R>(&mut self, cx: &mut Cx<Msg>, with: impl FnOnce(&mut Run, &mut Env) -> R) -> R {
        let was = self.run.state.status;
        let now = cx.clock;
        let (out, said) = {
            let mut random = || cx.random();
            let mut env = Env { now, hour: browser::hour(), dice: Dice(&mut random), said: Vec::new() };
            let out = with(&mut self.run, &mut env);
            (out, env.said)
        };
        for say in said {
            self.hear(say, cx);
        }
        self.sync(cx);
        self.color(cx.clock);
        if was == Status::Playing && self.run.state.status == Status::Gameover {
            self.over(cx);
        }
        out
    }

    fn hear(&mut self, say: Say, cx: &mut Cx<Msg>) {
        match say {
            Say::MusicPlay => browser::music_play(self.sound.music_volume),
            Say::MusicStop => browser::music_stop(),
            Say::Score(stats) => self.send_score(stats, cx),
            Say::Finished(stats) => self.send_finish(stats, cx),
            _ => {
                let sounds = sfx::of(say, self.sound.sfx_volume);
                if !sounds.is_empty() {
                    cx.play(sounds);
                }
            }
        }
    }

    fn sync(&mut self, cx: &mut Cx<Msg>) {
        let state = &self.run.state;
        self.cards.retain(|(id, _)| state.active_puzzles.iter().any(|p| &p.id == id));
        for puzzle in &state.active_puzzles {
            if !self.cards.iter().any(|(id, _)| *id == puzzle.id) {
                self.cards.push((puzzle.id.clone(), Card::new(puzzle, state, cx)));
            }
        }
    }

    /// A field that has appeared takes the keyboard, once, and not where that would raise a keyboard on the screen.
    fn focus_new(&mut self, cx: &mut Cx<Msg>) {
        if self.run.state.status != Status::Playing || browser::coarse() {
            return;
        }
        let newest = self.run.state.active_puzzles.iter().rev().find(|p| p.live() && card::takes_focus(p));
        if let Some(puzzle) = newest
            && self.focused.as_deref() != Some(puzzle.id.as_str())
        {
            self.focused = Some(puzzle.id.clone());
            cx.focus("input[data-focus=now]");
        }
    }

    /// The full board's colour: under calm visuals it changes once a second at most.
    fn color(&mut self, now: f64) {
        let full = self.run.state.is_saturated;
        if !self.flags.calm {
            self.saturated = full;
        } else if full != self.saturated && now - self.colored_at >= 1000.0 {
            self.colored_at = now;
            self.saturated = full;
        }
    }

    fn reset_run(&mut self, cx: &mut Cx<Msg>) {
        self.timers += 1;
        self.engine(cx, Run::menu);
        self.focused = None;
    }

    fn begin(&mut self, custom: Option<Vec<Category>>, cx: &mut Cx<Msg>) {
        self.moment = None;
        self.share = None;
        self.score_saved = false;
        self.new_best = false;
        self.ranked = None;
        self.timers += 1;
        self.refreshing += 1;
        self.cards.clear();
        self.saturated = false;
        let run = self.timers;
        if let Some(delay) = self.engine(cx, |engine, env| engine.start(custom, env)) {
            cx.later(delay, Msg::Spawn(run));
        }
        cx.later(100.0, Msg::Tick(run));
        cx.later(6000.0, Msg::Ambient(run));
    }

    /// A run alone: a signed-in player's assists are asked for first, and the server notes that the run has them.
    fn play(&mut self, custom: Option<Vec<Category>>, cx: &mut Cx<Msg>) {
        if self.pending {
            return;
        }
        self.training = custom;
        if self.sound.music_volume > 0.0 {
            browser::music_unlock();
        }
        if self.user_id.is_some() {
            self.pending = true;
            cx.send("POST", "/api/games/synapse-storm/assist-run", None::<&()>, Msg::Profile);
        } else {
            self.assisted(None, cx);
        }
    }

    fn assisted(&mut self, profile: Option<Profile>, cx: &mut Cx<Msg>) {
        self.flags = Flags::of(profile);
        self.run.assist = self.flags;
        self.run.mp = None;
        let custom = self.training.clone();
        self.begin(custom, cx);
    }

    fn load_scores(&mut self, cx: &mut Cx<Msg>) {
        cx.get("/api/games/synapse-storm/leaderboard?limit=20", Msg::Scores);
    }

    fn show_menu(&mut self, cx: &mut Cx<Msg>) {
        self.refreshing += 1;
        self.scores = None;
        self.load_scores(cx);
        if self.user_id.is_some() {
            cx.get("/api/settings/game-assists", Msg::Assists);
        }
    }

    /// The run is over: its score goes to the board, unless it was training or a match.
    fn over(&mut self, cx: &mut Cx<Msg>) {
        self.timers += 1;
        self.moment_gone = false;
        if self.top != Top::Main {
            return;
        }
        let state = &self.run.state;
        if self.training.is_none() {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Score {
                score: i64,
                puzzles_solved: i32,
                max_combo: i32,
                peak_difficulty: f64,
                total_time: f64,
            }
            if self.user_id.is_some() {
                let body = Score {
                    score: state.score,
                    puzzles_solved: state.puzzles_solved,
                    max_combo: state.max_combo,
                    peak_difficulty: state.difficulty,
                    total_time: state.total_time,
                };
                cx.send("POST", "/api/games/synapse-storm/score", Some(&body), Msg::Scored);
            } else {
                self.score_saved = true;
            }
            self.refreshing += 1;
            self.scores = None;
            self.load_scores(cx);
            cx.later(30_000.0, Msg::Refresh(self.refreshing));
        }
    }

    fn scored(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Scored {
            ranked: Option<bool>,
            moment: Option<Moment>,
        }
        let body: Scored = answer.found().unwrap_or_default();
        self.score_saved = true;
        self.ranked = body.ranked;
        let moment = body.moment.filter(|m| m.kind == "pb" || m.kind == "first-score");
        self.new_best = moment.is_some();
        self.moment = moment;
        // With the score in, the board may say more.
        if self.run.state.status == Status::Gameover && self.training.is_none() {
            self.load_scores(cx);
        }
    }

    fn share_moment(&mut self, cx: &mut Cx<Msg>) {
        let Some((headline, score, detail)) = self.moment_words() else { return };
        #[derive(Serialize)]
        struct Payload {
            title: &'static str,
            value: String,
            subtitle: String,
        }
        #[derive(Serialize)]
        struct Body {
            kind: &'static str,
            payload: Payload,
        }
        let subtitle = [headline, &detail].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        let body = Body { kind: "arcade", payload: Payload { title: Self::NAME, value: score, subtitle } };
        self.share = Some(Sheet { made: None, error: None, copy_failed: false });
        cx.send("POST", "/api/moments", Some(&body), Msg::Shared);
    }

    fn shared(&mut self, answer: Answer) {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Made {
            id: String,
            url: String,
        }
        let status = answer.status;
        let made = answer.found::<Made>().filter(|m| !m.id.is_empty() && !m.url.is_empty());
        let Some(sheet) = &mut self.share else { return };
        match made {
            Some(made) => sheet.made = Some((made.id, made.url)),
            None => {
                let t = use_t("site");
                sheet.error = Some(
                    if status == 401 {
                        t.s("share-moment-sign-in", "Please sign in to share.")
                    } else {
                        t.s("share-moment-error", "Could not create share link")
                    }
                    .to_owned(),
                );
            }
        }
    }

    fn countdown_seconds(&self) -> Option<i64> {
        self.seconds.filter(|&s| s > 0)
    }

    fn msg(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Start => self.play(None, cx),
            Msg::Custom => {
                // In the menu's order, and remembered in the order they were picked.
                let chosen: Vec<Category> = menu::CUSTOM.into_iter().filter(|c| self.picked.contains(c)).collect();
                if chosen.iter().any(|&c| c != Category::Powerup) {
                    cx.store_json(CUSTOM_STORM, &self.picked);
                    self.play(Some(chosen), cx);
                }
            }
            Msg::Restart => {
                let custom = self.training.clone();
                self.play(custom, cx);
            }
            Msg::Menu => {
                self.reset_run(cx);
                self.moment = None;
                self.share = None;
                self.show_menu(cx);
            }
            Msg::EndRun => self.engine(cx, Run::end),
            Msg::ToggleSettings => self.settings_open = !self.settings_open,
            Msg::ToggleCustom => self.custom_open = !self.custom_open,
            Msg::Pick(c) => {
                if self.picked.contains(&c) {
                    self.picked.retain(|&had| had != c);
                } else {
                    self.picked.push(c);
                }
            }
            Msg::Music(value) => {
                self.sound.music_volume = value.parse::<u32>().map_or(0.0, |v| f64::from(v.min(100)) / 100.0);
                browser::music_volume(self.sound.music_volume);
                cx.store_json(SETTINGS, &self.sound);
            }
            Msg::Sfx(value) => {
                self.sound.sfx_volume = value.parse::<u32>().map_or(0.0, |v| f64::from(v.min(100)) / 100.0);
                cx.store_json(SETTINGS, &self.sound);
            }
            Msg::Card(id, press) => {
                let puzzle = self.run.state.active_puzzles.iter().find(|p| p.id == id);
                let card = self.cards.iter_mut().find(|(had, _)| *had == id);
                if let (Some(puzzle), Some((_, card))) = (puzzle, card) {
                    if press.is_ready() {
                        self.engine(cx, |run, _| run.skip(&id));
                    } else {
                        card.press(puzzle, press, self.flags, self.sound.sfx_volume, cx);
                    }
                }
            }
            Msg::Drag(id, drag) => {
                let puzzle = self.run.state.active_puzzles.iter().find(|p| p.id == id);
                let card = self.cards.iter_mut().find(|(had, _)| *had == id);
                if let (Some(puzzle), Some((_, card))) = (puzzle, card) {
                    card.dragged(puzzle, &drag, cx);
                }
            }
            Msg::HoldPower(id) => {
                let puzzle = self.run.state.active_puzzles.iter().find(|p| p.id == id);
                let card = self.cards.iter_mut().find(|(had, _)| *had == id);
                if let (Some(puzzle), Some((_, card))) = (puzzle, card) {
                    card.hold_power(puzzle, cx);
                }
            }
            Msg::Waited(id, wait) => {
                let puzzle = self.run.state.active_puzzles.iter().find(|p| p.id == id);
                let card = self.cards.iter_mut().find(|(had, _)| *had == id);
                if let (Some(puzzle), Some((_, card))) = (puzzle, card) {
                    card.waited(puzzle, wait, cx);
                }
            }
            Msg::Solve(id, correct) => self.engine(cx, |run, env| run.solve(&id, correct, env)),
            Msg::Spawn(run) if run == self.timers => {
                if let Some(next) = self.engine(cx, Run::spawn) {
                    cx.later(next, Msg::Spawn(run));
                }
            }
            Msg::Tick(run) if run == self.timers => {
                self.engine(cx, Run::tick);
                if run == self.timers {
                    cx.later(100.0, Msg::Tick(run));
                }
            }
            Msg::Ambient(run) if run == self.timers => {
                if self.sound.sfx_volume > 0.0 {
                    cx.play(sfx::ambient(self.sound.sfx_volume));
                }
                cx.later(6000.0, Msg::Ambient(run));
            }
            Msg::Profile(answer) => {
                #[derive(Deserialize)]
                struct Run {
                    profile: Profile,
                }
                if std::mem::take(&mut self.pending) && self.top == Top::Main {
                    self.assisted(answer.found::<Run>().map(|r| r.profile), cx);
                }
            }
            Msg::Assists(answer) => {
                #[derive(Default, Deserialize)]
                #[serde(rename_all = "camelCase", default)]
                struct Assists {
                    hold_to_press: bool,
                    speed_floor: Option<f64>,
                    calm_visuals: bool,
                    color_safe: bool,
                    no_timed_input: bool,
                }
                #[derive(Deserialize)]
                struct View {
                    assists: Assists,
                }
                self.assists_on = answer.found::<View>().is_some_and(|view| {
                    let a = view.assists;
                    a.hold_to_press
                        || a.calm_visuals
                        || a.color_safe
                        || a.no_timed_input
                        || a.speed_floor.is_some_and(|s| s < 1.0)
                });
            }
            Msg::Scores(answer) => {
                self.scores = Some(answer.found::<Board>().map(|b| b.leaderboard).unwrap_or_default());
            }
            Msg::Refresh(n) if n == self.refreshing && self.run.state.status == Status::Gameover => {
                self.load_scores(cx);
                cx.later(30_000.0, Msg::Refresh(n));
            }
            Msg::Scored(answer) => self.scored(answer, cx),
            Msg::Dismiss => self.moment_gone = true,
            Msg::Share => self.share_moment(cx),
            Msg::ShareClose => self.share = None,
            Msg::ShareCopy => {
                if let Some((_, url)) = self.share.as_ref().and_then(|s| s.made.as_ref()) {
                    cx.copy(url, |done| Msg::Copied(true, done));
                }
            }
            Msg::ShareNative => {
                if let Some((_, url)) = self.share.as_ref().and_then(|s| s.made.as_ref()) {
                    let value = self.moment.as_ref().map(|m| kit::number(m.score)).unwrap_or_default();
                    browser::share(Self::NAME, &value, url);
                }
            }
            Msg::Shared(answer) => self.shared(answer),
            Msg::Multi if self.has_hub && self.run.state.status == Status::Menu => {
                self.pending = false;
                self.open_multiplayer(cx);
                cx.focus("#ss-mp-display-name");
            }
            Msg::Back => self.leave_multiplayer(cx),
            Msg::Name(name) => {
                self.mp.name = name.chars().take(20).collect();
                self.stored_name = self.mp.name.clone();
                cx.store(DISPLAY_NAME, &self.mp.name);
            }
            Msg::Connect if !self.mp.name.trim().is_empty() => {
                if self.sound.music_volume > 0.0 {
                    browser::music_unlock();
                }
                self.connect(cx);
                self.mp.choosing = true;
            }
            Msg::Code(code) => {
                self.mp.join_code = code.to_uppercase().chars().filter(char::is_ascii_alphanumeric).take(5).collect();
            }
            Msg::Create => self.create_lobby(cx),
            Msg::Join if !self.mp.join_code.is_empty() => {
                let code = self.mp.join_code.clone();
                self.join_lobby(&code, cx);
            }
            Msg::Ready => {
                if self.sound.music_volume > 0.0 {
                    browser::music_unlock();
                }
                self.toggle_ready(cx);
            }
            Msg::StartMatch => self.start_match(cx),
            Msg::LeaveLobby => self.leave_lobby(cx),
            Msg::ReturnToLobby => self.return_to_lobby(cx),
            Msg::CopyCode => {
                if let Some(lobby) = &self.mp.lobby {
                    cx.copy(&lobby.code, |done| Msg::Copied(false, done));
                }
            }
            Msg::CopyLink => {
                if let Some(lobby) = &self.mp.lobby {
                    let link = Start::address_of(&["/synapse-storm?lobby=", &lobby.code].concat());
                    cx.copy(&link, |done| Msg::Copied(true, done));
                }
            }
            Msg::Copied(link, done) => {
                if let Some(sheet) = &mut self.share {
                    sheet.copy_failed = !done;
                }
                if done {
                    let count = if link { &mut self.copied_link } else { &mut self.copied_code };
                    *count += 1;
                    let n = *count;
                    cx.later(2000.0, Msg::Uncopy(link, n));
                }
            }
            Msg::Uncopy(link, n) => {
                let count = if link { &mut self.copied_link } else { &mut self.copied_code };
                if *count == n {
                    *count = 0;
                }
            }
            Msg::Heard(live) => self.heard(live, cx),
            Msg::Countdown => self.countdown_step(cx),
            Msg::OpenMatches => self.open_matches(cx),
            Msg::CloseMatches => self.matches.shown = false,
            Msg::MatchesTab => self.show_matches(cx),
            Msg::RivalsTab => self.show_rivals(cx),
            Msg::OpenRival(at) => self.open_rival(at, cx),
            Msg::MoreMatches => self.more_matches(cx),
            Msg::RetryMatches => self.retry_matches(cx),
            Msg::Matches(generation, more, answer) => self.matches_came(generation, more, answer),
            Msg::Rivals(generation, answer) => self.rivals_came(generation, answer),
            _ => {}
        }
    }
}

impl Game for Storm {
    const ID: &'static str = "synapse-storm";
    const NAME: &'static str = "Synapse Storm";
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="synapse-storm-root" { div class="app-container" { div class="ssm-screen" { (art::backdrop()) } } } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        browser::watch_keyboard();
        browser::music_source(start.asset("/music/synapse-storm/when-you-find-me.mp3"));
        let picked: Vec<Category> = start
            .read_json::<Vec<String>>(CUSTOM_STORM)
            .map(|words| {
                words.iter().filter_map(|w| menu::CUSTOM.into_iter().find(|c| c.word() == w)).collect::<Vec<_>>()
            })
            .filter(|picked| !picked.is_empty())
            .unwrap_or_else(|| vec![Category::Math, Category::Pattern]);
        let mut game = Self {
            top: Top::Main,
            run: Run::default(),
            cards: Vec::new(),
            flags: Flags::default(),
            user_id: start.user.as_ref().map(|u| u.id.clone()),
            has_hub: start.has_hub(),
            sound: Settings::read(start.read(SETTINGS)),
            settings_open: false,
            custom_open: false,
            picked,
            timers: 0,
            training: None,
            pending: false,
            assists_on: false,
            scores: None,
            refreshing: 0,
            score_saved: false,
            new_best: false,
            moment: None,
            moment_gone: false,
            ranked: None,
            share: None,
            saturated: false,
            colored_at: 0.0,
            focused: None,
            mp: Mp::default(),
            matches: Matches::default(),
            stored_name: start.read(DISPLAY_NAME).unwrap_or_default(),
            stored_id: start.read("ss_mp_userId").filter(|id| !id.is_empty()),
            invite: None,
            seconds: None,
            copied_code: 0,
            copied_link: 0,
        };
        game.show_menu(cx);
        // An invite opens on the multiplayer side, and joins once there is a connection.
        if game.has_hub
            && let Some(code) = start.query("lobby").and_then(lobby_code)
        {
            game.open_multiplayer(cx);
            game.invite = Some(code);
            cx.address("/synapse-storm");
            if !game.mp.name.trim().is_empty() {
                game.connect(cx);
                game.mp.choosing = true;
            }
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.msg(msg, cx);
        self.focus_new(cx);
        // The countdown's number is of the hub's clock, which only a message has.
        self.seconds = self.mp.countdown.map(|ends| ((ends - self.server_time(cx)) / 1000.0).ceil().max(0.0) as i64);
    }

    fn view(&self) -> Html {
        let calm = self.top == Top::Main && self.flags.calm;
        let safe = self.top == Top::Main && self.flags.color_safe;
        let status = self.run.state.status;
        let screen = match self.top {
            Top::Main => match status {
                Status::Menu => html! {
                    @if self.assists_on && self.user_id.is_some() {
                        p class="assist-note" role="status" data-testid="assist-start-notice" {
                            (use_t("game-assists").s("start-notice", "Assists on: this run will not be ranked."))
                            " "
                            a href="/settings/game-assists" class="underline" { (use_t("game-assists").s("start-notice-link", "Change assists")) }
                        }
                    }
                    (self.main_menu())
                },
                Status::Playing => self.game_board(),
                Status::Gameover => html! { (self.moment_card()) (self.game_over()) },
            },
            Top::Multi => {
                let over = self.mp.match_.is_some()
                    && (self.mp.match_.as_ref().is_some_and(|m| m.finished) || status == Status::Gameover);
                if over {
                    self.match_over()
                } else if self.match_running() {
                    self.match_board()
                } else if self.mp.lobby.is_some() {
                    self.lobby()
                } else if self.matches.shown {
                    matches::view(&self.matches)
                } else {
                    self.multiplayer_menu()
                }
            }
        };
        html! {
            div class="synapse-storm-root" data-assist-calm[calm] data-assist-color-safe[safe] {
                div class="scanline-overlay" {}
                div class="app-container" { (screen) }
                (self.share_sheet())
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape" && self.share.is_some()).then_some(Msg::ShareClose)
    }

    fn moving(&self) -> bool {
        self.run.state.status == Status::Playing && self.cards.iter().any(|(_, card)| card.gliding())
    }

    fn frame(&mut self, _cx: &mut Cx<Msg>) {
        for (_, card) in &mut self.cards {
            card.glide();
        }
    }

    fn playing(&self) -> bool {
        self.run.state.status == Status::Playing
    }
}
