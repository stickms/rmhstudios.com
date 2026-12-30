//! `store.ts`: every change of the game goes through [`Store::after`]. What the TypeScript store does outside itself
//! (saving, asking the server) is left in [`Store::out`] for the screens to carry out; what it waits for comes back as
//! [`Act::Answer`]. The click and the effects of the dialogue screens, which are rules, are here too.

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::data::{self, CAST, SCENERY};
use super::generate::client::{self, ChapterRequest, OutlineRequest, WorldRequest};
use super::generate::world::*;
use super::generate::{choice_path, fallback, outline};
use super::json::{Ordered, number, raw, read};
use super::persistence::{self, SAVE};
use super::rng::{Dice, make_seed_code, normalize_seed};
use super::tables::Scene;
use super::types::*;
use super::{progress, rules, scoring, words};

const LINE_ARRANGE: &str = "line_arrange";

/// Something for the screens to do, in the order the TypeScript does them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    /// Put `value` in this device's storage under `key`.
    Store { key: String, value: Raw },
    /// Ask the site. The answer to one of these comes back as [`Act::Answer`] with the same `url` and `body`, but for
    /// the `POST` of the save, whose answer no one reads.
    Ask { method: String, url: String, body: Option<Raw> },
    /// The account's save is due in two seconds: then [`Act::SaveTimer`], and only for the newest of these.
    SaveSoon(bool),
}

/// What is done to the game, at a time and with the chance it has.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Turn {
    /// `Date.now()`.
    pub now: f64,
    /// Where this act's `Math.random` starts.
    pub dice: u32,
    pub act: Act,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Act {
    SetScreen(Screen),
    GoBack,
    SetLoggedIn(bool),
    /// The menu's New Game of the written story.
    NewGame,
    /// Continue: from the account, or else from slot 0, whose text is `local`.
    Continue {
        local: Option<String>,
    },
    /// A reload with a screen in the address (`?s=`): slot 0 is taken up and that screen shown.
    Restore {
        screen: String,
        local: Option<String>,
    },
    /// Load a slot, whose stored text is `local`.
    Load {
        local: Option<String>,
    },
    SaveSlot {
        slot: usize,
    },
    /// Fields of the settings to change, as JSON.
    Settings(String),
    /// A new generated story: from a seed, or a new one.
    Start {
        seed: Option<String>,
        prompt: Option<String>,
        name: Option<String>,
    },
    /// What the site answered to an [`Effect::Ask`]; `text` is None when it was refused or never came.
    Answer {
        url: String,
        /// The request's body as it was asked, empty for a `GET`.
        body: String,
        text: Option<String>,
        /// Slot 0's text, for a `Continue` the account has nothing for.
        local: Option<String>,
    },
    /// A click on a finished line of the generated story.
    Next,
    /// A choice of the generated story.
    Choose(usize),
    AdvanceChapter,
    /// The poem moment's words, given.
    FinishPoem(Vec<String>),
    /// A click on a finished line of the written story.
    StoryNext,
    StoryChoose(usize),
    /// A puzzle, as JSON.
    StartPuzzle(String),
    ToggleWord(String),
    ClearWords,
    SubmitWords,
    ArrangeLines(Vec<String>),
    /// The arrow buttons of a line.
    MoveLine {
        from: i64,
        to: i64,
    },
    SubmitLines,
    ClosePresentation,
    /// The chapter summary's two buttons.
    NextChapter,
    SummaryToMenu,
    AdvanceDialogue,
    SetDialogueIndex(i64),
    SetSceneIndex(i64),
    SetStoryFlag {
        key: String,
        value: String,
    },
    UpdateAffinity {
        id: String,
        change: f64,
    },
    /// A second of play.
    Tick,
    /// The page is being left.
    Flush,
    SaveTimer,
}

/// The advance to a chapter that is still being written.
#[derive(Clone, Debug, Default, PartialEq)]
struct Awaiting {
    key: String,
    prev_act: f64,
}

/// What the new story was asked with.
#[derive(Clone, Debug, Default, PartialEq)]
struct Starting {
    seed: String,
    prompt: String,
    name: String,
    pronouns: String,
    attraction: String,
}

/// The store: the game's data, what it has asked for and what it is waiting on.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    pub state: State,
    pub out: Vec<Effect>,
    /// The last line of a chapter was read and the rest of it has not come.
    #[serde(default)]
    pub waiting: bool,
    /// Requests under way, so that none is made twice.
    #[serde(skip)]
    flying: Vec<String>,
    #[serde(skip)]
    awaiting: Option<Awaiting>,
    #[serde(skip)]
    starting: Option<Starting>,
    /// The chapters whose rest is being asked for, as they were then.
    #[serde(skip)]
    streaming: Vec<(String, GenChapter)>,
}

fn default_settings() -> Settings {
    let mut presentations = Ordered::default();
    for character in CAST.characters.iter() {
        presentations.insert(&character.id, character.default_presentation.0.to_owned());
    }
    Settings {
        player_name: "Ash".to_owned(),
        player_pronouns: "they/them".to_owned(),
        custom_pronouns: Some(String::new()),
        attraction: Some("everyone".to_owned()),
        character_presentations: presentations,
        sprite_pack: Some("default".to_owned()),
        text_speed: "normal".to_owned(),
        music_volume: 0.7,
        sfx_volume: 0.8,
        mature_default: Some(true),
        reduced_motion: Some(false),
        rest: Ordered::default(),
    }
}

/// `createInitialState`.
pub fn initial_state() -> State {
    let mut affinity = Ordered::default();
    for character in CAST.characters.iter() {
        affinity.insert(&character.id, Affinity::default());
    }
    State {
        current_chapter: "ch01".to_owned(),
        affinity,
        settings: default_settings(),
        mode: "generated".to_owned(),
        ..Default::default()
    }
}

/// `getAffinityLevel`.
pub fn affinity_level(points: f64) -> f64 {
    let levels = CAST.affinity_levels.0;
    levels.iter().rposition(|at| points >= *at).unwrap_or(0) as f64
}

fn add_points(bond: &mut Affinity, change: f64) {
    bond.affinity = (bond.affinity + change).max(0.0);
    bond.level = affinity_level(bond.affinity);
}

/// The written chapter's scenes, those after the puzzle last.
pub fn story_scenes(chapter: &str) -> Vec<&'static Scene> {
    data::chapter(chapter).map_or_else(Vec::new, |c| c.scenes.iter().chain(c.post.iter()).collect())
}

fn at<T>(list: &[T], index: i64) -> Option<&T> {
    usize::try_from(index).ok().and_then(|i| list.get(i))
}

impl Store {
    pub fn new() -> Self {
        Self { state: initial_state(), ..Default::default() }
    }

    /// The store after an act. None when the act changes nothing and asks for nothing.
    pub fn after(&self, turn: &Turn) -> Option<Self> {
        let mut next = self.clone();
        next.out.clear();
        next.apply(turn);
        next.settle(turn);
        // An answer is always taken, so that what flew is down.
        let same = next.state == self.state && next.out.is_empty() && next.waiting == self.waiting;
        (!same || matches!(turn.act, Act::Answer { .. })).then_some(next)
    }

    /// The written story's scene and line on show.
    pub fn story_node(&self) -> Option<(&'static Scene, &'static super::tables::DialogueNode)> {
        let s = &self.state;
        let scene = *at(&story_scenes(&s.current_chapter), s.current_scene_index)?;
        Some((scene, at(scene.dialogue_nodes.0, s.current_dialogue_index)?))
    }

    /// The generated chapter being played.
    pub fn chapter(&self) -> Option<&GenChapter> {
        self.state.generated_chapters.get(&number(self.state.current_chapter_index as f64))
    }

    /// The generated story's scene and line on show.
    pub fn node(&self) -> Option<(&GenScene, &Node)> {
        let scene = at(&self.chapter()?.scenes, self.state.current_scene_index)?;
        Some((scene, at(&scene.nodes, self.state.current_dialogue_index)?))
    }

    fn apply(&mut self, turn: &Turn) {
        let now = turn.now;
        let mut dice = Dice::new(turn.dice);
        match &turn.act {
            Act::SetScreen(screen) => self.set_screen(*screen),
            Act::GoBack => {
                self.state.screen = self.state.screen_stack.pop().unwrap_or(Screen::Menu);
            }
            Act::SetLoggedIn(yes) => self.state.is_logged_in = *yes,
            Act::NewGame => {
                self.reset();
                self.state.screen = Screen::Settings;
                self.state.game_started = true;
            }
            Act::Continue { local } => {
                if self.state.is_logged_in {
                    self.state.is_syncing = true;
                    self.ask("GET", SAVE, None);
                } else {
                    self.load(local.as_deref(), true);
                }
            }
            Act::Restore { screen, local } => {
                let restorable = ["dialogue", "journal", "save", "load", "settings", "progress"];
                if restorable.contains(&screen.as_str())
                    && let Some(screen) = json::read::<Screen>(&["\"", screen, "\""].concat())
                    && self.load(local.as_deref(), false)
                {
                    self.state.screen = screen;
                }
            }
            Act::Load { local } => {
                self.load(local.as_deref(), true);
            }
            Act::SaveSlot { slot } => self.save(*slot, now),
            Act::Settings(patch) => {
                if let Some(patch) = json::read::<Ordered<Raw>>(patch) {
                    self.state.settings.merge(&patch);
                }
            }
            Act::Start { seed, prompt, name } => {
                self.start(seed.as_deref(), prompt.as_deref(), name.as_deref(), now, &mut dice);
            }
            Act::Answer { url, body, text, local } => self.answer(url, body, text.as_deref(), local.as_deref(), now),
            Act::Next => self.next(now, &mut dice),
            Act::Choose(i) => self.choose(*i),
            Act::AdvanceChapter => self.advance(now),
            Act::FinishPoem(words) => self.finish_poem(words),
            Act::StoryNext => self.story_next(now, &mut dice),
            Act::StoryChoose(i) => self.story_choose(*i),
            Act::StartPuzzle(puzzle) => {
                if let Some(puzzle) = json::read::<Puzzle>(puzzle) {
                    self.start_puzzle(puzzle);
                }
            }
            Act::ToggleWord(id) => self.toggle_word(id),
            Act::ClearWords => self.state.selected_words.clear(),
            Act::SubmitWords => self.submit_words(now),
            Act::ArrangeLines(ids) => self.state.arranged_line_ids = ids.clone(),
            Act::MoveLine { from, to } => {
                let ids = &mut self.state.arranged_line_ids;
                let len = ids.len() as i64;
                if *to >= 0 && *to < len && *from >= 0 && *from < len {
                    let moved = ids.remove(*from as usize);
                    ids.insert(*to as usize, moved);
                }
            }
            Act::SubmitLines => self.submit_lines(now, &mut dice),
            Act::ClosePresentation => {
                let s = &mut self.state;
                s.current_poem_score = None;
                s.current_puzzle = None;
                s.screen = Screen::Dialogue;
                s.current_scene_index += 1;
                s.current_dialogue_index = 0;
            }
            Act::NextChapter => {
                self.complete_chapter(now);
                self.next_chapter(now);
            }
            Act::SummaryToMenu => {
                self.complete_chapter(now);
                self.set_screen(Screen::Menu);
            }
            Act::AdvanceDialogue => self.state.current_dialogue_index += 1,
            Act::SetDialogueIndex(i) => self.state.current_dialogue_index = *i,
            Act::SetSceneIndex(i) => self.set_scene(*i, now),
            Act::SetStoryFlag { key, value } => self.state.story_flags.insert(key, Raw(value.clone())),
            Act::UpdateAffinity { id, change } => {
                if let Some(bond) = self.state.affinity.get_mut(id) {
                    add_points(bond, *change);
                }
            }
            Act::Tick => self.state.playtime += 1.0,
            Act::Flush => {
                if self.state.game_started {
                    self.save(0, now);
                    self.save_soon();
                }
            }
            Act::SaveTimer => {
                if self.state.is_logged_in && self.state.game_started {
                    self.db_save();
                }
            }
        }
    }

    fn set_screen(&mut self, screen: Screen) {
        let s = &mut self.state;
        let mut stack = std::mem::take(&mut s.screen_stack);
        stack.push(s.screen);
        if let Some(seen) = stack.iter().position(|had| *had == screen) {
            stack.truncate(seen);
        }
        let max = SCENERY.screen_stack_max as usize;
        stack.drain(..stack.len().saturating_sub(max));
        s.screen_stack = stack;
        s.screen = screen;
    }

    /// `set(createInitialState())`: what the store has beside the game stays.
    fn reset(&mut self) {
        let old = std::mem::replace(&mut self.state, initial_state());
        let s = &mut self.state;
        s.gen_loading = old.gen_loading;
        s.current_gen_poem = old.current_gen_poem;
        s.is_logged_in = old.is_logged_in;
        s.is_syncing = old.is_syncing;
        s.rest = old.rest;
        s.rest.0.retain(|(key, _)| !State::FIELDS.contains(&key.as_str()));
    }

    // ── Saving and asking ───────────────────────────────────────────────────────────────────────────────────────────

    fn save(&mut self, slot: usize, now: f64) {
        let value = persistence::save_file(&self.state, slot, now);
        self.out.push(Effect::Store { key: persistence::key(slot), value });
    }

    fn save_soon(&mut self) {
        self.out.push(Effect::SaveSoon(true));
    }

    fn db_save(&mut self) {
        let body = persistence::db_payload(&self.state);
        self.ask("POST", SAVE, Some(body));
    }

    fn ask(&mut self, method: &str, url: &str, body: Option<Raw>) {
        self.out.push(Effect::Ask { method: method.to_owned(), url: url.to_owned(), body });
    }

    /// Takes up a stored save over what is there. Whether there was one.
    fn load(&mut self, stored: Option<&str>, from_menu: bool) -> bool {
        let Some(file) = stored.and_then(persistence::parse) else { return false };
        self.take(&persistence::saved_state(&file), from_menu);
        true
    }

    /// `{ ...state, ...saved }`. Who is signed in, and what is under way, is as it is now and not as it was saved.
    fn take(&mut self, saved: &Ordered<Raw>, defaults: bool) {
        let logged_in = self.state.is_logged_in;
        self.state.merge(saved);
        let s = &mut self.state;
        if defaults {
            // `genLoadDefaults`.
            if saved.get("ledger").is_none_or(|v| v.0 == "null") {
                s.ledger = Vec::new();
                s.rest.remove("ledger");
            }
            if !saved.has("outline") {
                s.outline = None;
            }
        }
        // A save from before there were generated stories is one of the written story.
        if !saved.has("mode") && !saved.has("world") {
            s.mode = "legacy".to_owned();
        }
        s.is_logged_in = logged_in;
        s.gen_loading = false;
        s.is_syncing = false;
        s.screen = Screen::Dialogue;
        s.screen_stack = Vec::new();
        s.current_poem_score = None;
        for key in ["isLoggedIn", "genLoading", "isSyncing", "screen", "screenStack", "currentPoemScore"] {
            s.rest.remove(key);
        }
        self.waiting = false;
        self.awaiting = None;
        self.starting = None;
    }

    // ── The generated story ─────────────────────────────────────────────────────────────────────────────────────────

    fn start(&mut self, seed: Option<&str>, prompt: Option<&str>, name: Option<&str>, now: f64, dice: &mut Dice) {
        let seed = match seed.filter(|s| !s.trim().is_empty()) {
            Some(seed) => normalize_seed(seed),
            None => make_seed_code(&[number(now), number(dice.draw())].join("-")),
        };
        let settings = &self.state.settings;
        let name = [name.unwrap_or(""), &settings.player_name, "You"]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or("You")
            .to_owned();
        let starting = Starting {
            seed,
            prompt: prompt.unwrap_or("").to_owned(),
            name,
            pronouns: settings.player_pronouns.clone(),
            attraction: settings.attraction.clone().unwrap_or_else(|| "everyone".to_owned()),
        };
        self.state.gen_loading = true;
        let body = raw(&WorldRequest {
            seed: starting.seed.clone(),
            prompt: starting.prompt.clone(),
            pronouns: starting.pronouns.clone(),
            attraction: starting.attraction.clone(),
            with_opening: true,
        });
        self.starting = Some(starting);
        self.awaiting = None;
        self.ask("POST", client::WORLD, Some(body));
    }

    fn answer(&mut self, url: &str, body: &str, text: Option<&str>, local: Option<&str>, now: f64) {
        match url {
            client::WORLD => self.world_answered(body, text, now),
            client::CHAPTER => self.chapter_answered(body, text, now),
            client::OUTLINE => {
                let ours = json::read::<OutlineRequest>(body).is_some_and(|asked| asked.seed == self.state.seed);
                if ours && let Some(outline) = client::outline(text) {
                    self.state.outline = Some(outline);
                }
            }
            SAVE => {
                self.state.is_syncing = false;
                let saved: Option<Ordered<Raw>> = client::object(text).and_then(|a| a.get("saveData").and_then(read));
                match saved {
                    Some(saved) => {
                        self.take(&saved, true);
                        self.state.is_logged_in = true;
                    }
                    None => {
                        self.load(local, true);
                    }
                }
            }
            _ => {}
        }
    }

    fn world_answered(&mut self, body: &str, text: Option<&str>, now: f64) {
        let asked = json::read::<WorldRequest>(body);
        let Some(starting) = self.starting.take_if(|s| asked.is_some_and(|a| a.seed == s.seed)) else { return };
        let (mut world, opening) = match client::world(text) {
            Some((world, opening)) => (world, opening),
            None => (fallback::world(&starting.seed, &starting.prompt, &starting.name, &starting.pronouns), None),
        };
        world.seed = starting.seed.clone();
        world.mc.name = starting.name;
        world.mc.attraction.get_or_insert(starting.attraction);
        let mut stream = false;
        let first = match opening {
            Some(mut chapter) => {
                stream = chapter.rest.get(client::OPENING_PARTIAL).is_some_and(|p| p.0 == "true");
                chapter.rest.remove(client::OPENING_PARTIAL);
                chapter
            }
            None => fallback::chapter(&world, 0.0),
        };

        self.reset();
        let skeleton = outline::skeleton(&world);
        let s = &mut self.state;
        let mut affinity = Ordered::default();
        for character in &world.characters {
            affinity.insert(&character.id, Affinity { route_started: true, ..Affinity::default() });
        }
        s.seed = starting.seed.clone();
        s.mc_prompt = starting.prompt;
        s.world = Some(world);
        s.outline = Some(skeleton);
        s.generated_chapters.insert("0", first);
        s.affinity = affinity;
        s.game_started = true;
        s.gen_loading = false;
        s.screen = Screen::Dialogue;
        self.waiting = false;
        self.save(0, now);
        self.save_soon();
        if stream {
            self.stream_rest(0);
        }
        self.fetch_outline(Vec::new(), 1.0);
    }

    fn fetch_outline(&mut self, ledger: Vec<LedgerEntry>, from_act: f64) {
        let body = raw(&OutlineRequest { seed: self.state.seed.clone(), ledger, from_act });
        self.ask("POST", client::OUTLINE, Some(body));
    }

    /// The outline's beat for a chapter, from the skeleton where there is none yet.
    fn beat(&self, index: f64) -> Option<ChapterBeat> {
        let skeleton;
        let arc = match &self.state.outline {
            Some(outline) => outline,
            None => {
                skeleton = outline::skeleton(self.state.world.as_ref()?);
                &skeleton
            }
        };
        outline::beat_for_chapter(arc, index).cloned()
    }

    fn path_hash(&self) -> String {
        choice_path::hash(&self.state.gen_choice_log)
    }

    /// What the player has been doing and wanting, for the writer of the next chapter.
    fn choice_context(&self) -> String {
        let s = &self.state;
        let Some(world) = &s.world else { return String::new() };
        let log = &s.gen_choice_log;
        let recent = log[log.len().saturating_sub(4)..]
            .iter()
            .map(|c| match c.direction.as_deref().filter(|d| !d.is_empty()) {
                Some(direction) => ["chose to ", direction].concat(),
                None => ["answered ", &c.tone].concat(),
            })
            .collect::<Vec<_>>()
            .join("; ");
        let mut bonds: Vec<(&String, f64)> =
            s.affinity.iter().filter(|(_, a)| a.affinity > 0.0).map(|(id, a)| (id, a.affinity)).collect();
        // The closest first, equals as they were.
        for i in 1..bonds.len() {
            let mut at = i;
            while at > 0 && bonds[at - 1].1 < bonds[at].1 {
                bonds.swap(at - 1, at);
                at -= 1;
            }
        }
        let bonds = bonds
            .iter()
            .take(3)
            .map(|(id, points)| {
                let name = world.character(id).map_or(id.as_str(), |c| &c.name);
                [name, " (closeness ", &number(*points), ")"].concat()
            })
            .collect::<Vec<_>>()
            .join(", ");
        let flags: Vec<String> = s
            .story_flags
            .iter()
            .filter(|(k, _)| !k.starts_with("poem_") && k != "route_complete")
            .map(|(k, v)| [k, "=", &read::<String>(v).unwrap_or_else(|| v.0.clone())].concat())
            .collect();
        let flags = flags[flags.len().saturating_sub(5)..].join(", ");
        let mut parts = Vec::new();
        for (head, body) in [("Recently the player ", recent), ("Closest bonds: ", bonds), ("Active flags: ", flags)] {
            if !body.is_empty() {
                parts.push([head, &body, "."].concat());
            }
        }
        parts.join(" ")
    }

    fn request_chapter(&mut self, index: f64, opening: Option<GenScene>) {
        let body = raw(&ChapterRequest {
            seed: self.state.seed.clone(),
            index,
            choice_path_hash: self.path_hash(),
            beat: self.beat(index),
            ledger: self.state.ledger.clone(),
            context: self.choice_context(),
            opening,
        });
        self.ask("POST", client::CHAPTER, Some(body));
    }

    fn flight(seed: &str, index: f64, path: &str) -> String {
        [seed, &number(index), path].join(":")
    }

    fn stream_key(seed: &str, index: f64) -> String {
        ["stream", seed, &number(index)].join(":")
    }

    fn stream_rest(&mut self, index: i64) {
        let Some(chapter) = self.state.generated_chapters.get(&number(index as f64)) else { return };
        if self.state.world.is_none() || !chapter.is_partial() {
            return;
        }
        let opening = chapter.scenes.first().cloned();
        let key = Self::stream_key(&self.state.seed, index as f64);
        if self.flying.contains(&key) {
            return;
        }
        let chapter = chapter.clone();
        self.streaming.push((key.clone(), chapter));
        self.flying.push(key);
        self.request_chapter(index as f64, opening);
    }

    /// Asks for a chapter under the choices made, unless it is being asked already (`loadChapterOnce`).
    fn load_chapter(&mut self, index: i64) -> String {
        let key = Self::flight(&self.state.seed, index as f64, &self.path_hash());
        if !self.flying.contains(&key) {
            self.flying.push(key.clone());
            self.request_chapter(index as f64, None);
        }
        key
    }

    fn prefetch(&mut self, index: i64) {
        let Some(world) = &self.state.world else { return };
        if index < 0 || index as f64 >= world.route_plan.total_chapters {
            return;
        }
        if !self.state.generated_chapters.has(&number(index as f64)) {
            self.load_chapter(index);
        }
    }

    fn absorb(&mut self, entry: LedgerEntry) {
        let ledger = &mut self.state.ledger;
        ledger.retain(|e| e.index != entry.index);
        let at = ledger.iter().position(|e| e.index > entry.index).unwrap_or(ledger.len());
        ledger.insert(at, entry);
    }

    fn chapter_answered(&mut self, body: &str, text: Option<&str>, now: f64) {
        let Some(asked) = json::read::<ChapterRequest>(body) else { return };
        let stream = asked.opening.is_some();
        let key = if stream {
            Self::stream_key(&asked.seed, asked.index)
        } else {
            Self::flight(&asked.seed, asked.index, &asked.choice_path_hash)
        };
        let Some(flown) = self.flying.iter().position(|k| *k == key) else { return };
        self.flying.remove(flown);
        let asked_with = self.streaming.iter().position(|(k, _)| *k == key).map(|at| self.streaming.remove(at).1);
        // An answer for a story that has been left is dropped.
        if asked.seed != self.state.seed {
            return;
        }
        let answered = client::chapter(text);
        let slot = number(asked.index);
        if stream {
            let (full, entry) = match answered {
                Some((chapter, entry)) => (Some(chapter), entry),
                None => (None, None),
            };
            let Some(mut merged) = full.or(asked_with) else { return };
            merged.partial = Some(false);
            self.state.generated_chapters.insert(&slot, merged);
            if let Some(entry) = entry {
                self.absorb(entry);
            }
            self.save(0, now);
            self.save_soon();
            return;
        }
        let Some(world) = &self.state.world else { return };
        let (chapter, entry) = match answered {
            Some((chapter, entry)) => (chapter, entry),
            None => (fallback::chapter(world, asked.index), None),
        };
        if let Some(entry) = entry {
            self.absorb(entry);
        }
        if !self.state.generated_chapters.has(&slot) {
            self.state.generated_chapters.insert(&slot, chapter);
        }
        if let Some(awaiting) = self.awaiting.take_if(|a| a.key == key) {
            self.arrive(asked.index as i64, awaiting.prev_act, now);
        }
    }

    /// The act the outline puts a chapter in, 1 with no outline.
    fn outline_act(&self, index: i64) -> f64 {
        let arc = self.state.outline.as_ref();
        arc.and_then(|o| outline::beat_for_chapter(o, index as f64)).map_or(1.0, |b| b.act)
    }

    fn advance(&mut self, now: f64) {
        if self.state.gen_loading {
            return;
        }
        let Some(world) = &self.state.world else { return };
        let next = self.state.current_chapter_index + 1;
        if next as f64 >= world.route_plan.total_chapters {
            for (_, bond) in &mut self.state.affinity.0 {
                bond.route_completed = true;
            }
            self.state.screen = Screen::Complete;
            self.state.story_flags.insert("route_complete", Raw("true".to_owned()));
            self.save(0, now);
            if self.state.is_logged_in {
                self.db_save();
            }
            return;
        }
        self.state.gen_loading = true;
        let prev_act = self.outline_act(self.state.current_chapter_index);
        if self.state.generated_chapters.has(&number(next as f64)) {
            self.arrive(next, prev_act, now);
        } else {
            let key = self.load_chapter(next);
            self.awaiting = Some(Awaiting { key, prev_act });
        }
    }

    /// The next chapter is here.
    fn arrive(&mut self, next: i64, prev_act: f64, now: f64) {
        let slot = number(next as f64);
        if self.state.generated_chapters.get(&slot).is_none_or(|c| c.scenes.is_empty()) {
            let Some(world) = &self.state.world else { return };
            let chapter = fallback::chapter(world, next as f64);
            self.state.generated_chapters.insert(&slot, chapter);
        }
        let s = &mut self.state;
        s.current_chapter_index = next;
        s.current_scene_index = 0;
        s.current_dialogue_index = 0;
        s.gen_loading = false;
        s.current_gen_poem = None;
        s.screen = Screen::Dialogue;
        self.save(0, now);
        self.save_soon();
        let next_act = self.outline_act(next);
        if next_act > prev_act {
            self.fetch_outline(self.state.ledger.clone(), next_act);
        }
    }

    fn open_poem(&mut self, dice: &mut Dice) {
        let s = &self.state;
        let Some(world) = &s.world else { return };
        let mut present: Vec<&String> = Vec::new();
        for id in self.chapter().into_iter().flat_map(|c| &c.scenes).flat_map(|sc| &sc.characters_present) {
            if !present.contains(&id) {
                present.push(id);
            }
        }
        let of = |id: &str| s.affinity.get(id).map_or(0.0, |a| a.affinity);
        let closest = present.iter().fold(None, |best: Option<&String>, id| match best {
            Some(best) if of(id) <= of(best) => Some(best),
            _ => Some(id),
        });
        let who = closest.and_then(|id| world.character(id)).or_else(|| world.characters.first());
        let Some(who) = who else { return };
        let at = usize::try_from(s.current_chapter_index).ok();
        let motif =
            at.and_then(|i| world.motifs.get(i % world.motifs.len().max(1))).map_or("what remains", String::as_str);
        let poem = GenPoem {
            prompt: ["Compose a few lines for ", &who.name, " — about ", motif, "."].concat(),
            character_id: who.id.clone(),
            character_name: who.name.clone(),
            words: words::pool(24, &rules::poem_categories(world), dice),
            ..Default::default()
        };
        self.state.current_gen_poem = Some(poem);
        self.state.screen = Screen::GenPoem;
    }

    fn finish_poem(&mut self, selected: &[String]) {
        let Some(poem) = &self.state.current_gen_poem else { return };
        let (score, _) = rules::poem_result(poem, selected);
        let gain = rules::poem_gain(score);
        let id = poem.character_id.clone();
        if let Some(bond) = self.state.affinity.get_mut(&id) {
            bond.level = affinity_level(bond.affinity + gain);
            bond.affinity = (bond.affinity + gain).max(0.0);
            bond.poems_shared += 1.0;
            if score >= 80.0 {
                bond.poems_loved += 1.0;
            }
        }
        self.state.total_poems_written += 1.0;
        let flag = ["poem_", &number(self.state.current_chapter_index as f64)].concat();
        self.state.story_flags.insert(&flag, Raw("true".to_owned()));
        self.save_soon();
    }

    /// `genApplyChoice`, for a choice of the line on show.
    fn choose(&mut self, i: usize) {
        if self.state.gen_loading {
            return;
        }
        let Some(choice) = self.node().and_then(|(_, n)| n.choices.as_ref()?.get(i)).cloned() else { return };
        let s = &mut self.state;
        for (id, change) in choice.affinity.iter().flat_map(|a| a.iter()) {
            if !s.affinity.has(id) {
                s.affinity.insert(id, Affinity { route_started: true, ..Affinity::default() });
            }
            if let Some(bond) = s.affinity.get_mut(id) {
                add_points(bond, *change);
            }
        }
        for (key, value) in choice.flags.iter().flat_map(|f| f.iter()) {
            s.story_flags.insert(key, value.clone());
        }
        s.gen_choice_log.push(ChoiceEntry {
            chapter: s.current_chapter_index as f64,
            tone: choice.tone,
            text: choice.text,
            direction: choice.direction,
            ..Default::default()
        });
        s.current_dialogue_index += 1;
        self.save_soon();
    }

    /// `handleClick` of the generated story.
    fn next(&mut self, now: f64, dice: &mut Dice) {
        if self.state.gen_loading {
            return;
        }
        let Some((scene, node)) = self.node() else { return };
        if node.choices.is_some() {
            return;
        }
        let lines = scene.nodes.len() as i64;
        let Some(chapter) = self.chapter() else { return };
        let (scenes, partial) = (chapter.scenes.len() as i64, chapter.is_partial());
        if self.state.current_dialogue_index + 1 < lines {
            self.state.current_dialogue_index += 1;
        } else if self.state.current_scene_index + 1 < scenes {
            self.set_scene(self.state.current_scene_index + 1, now);
        } else if partial {
            self.waiting = true;
        } else if rules::poem_due(&self.state) {
            self.open_poem(dice);
        } else {
            self.advance(now);
        }
    }

    /// What the dialogue screen's effects do by themselves: ask early for the next chapter once this one's choices
    /// are made, pass over a place that is not there, and go on when the rest of a chapter has come.
    fn settle(&mut self, turn: &Turn) {
        let mut dice = Dice::new(turn.dice);
        for _ in 0..64 {
            if self.state.screen != Screen::Dialogue || self.state.mode != "generated" || self.state.world.is_none() {
                self.waiting = false;
                return;
            }
            let before =
                (self.state.screen, self.state.current_chapter_index, self.state.current_scene_index, self.waiting);
            let (scene, line) = (self.state.current_scene_index, self.state.current_dialogue_index);
            let index = self.state.current_chapter_index;
            let Some(chapter) = self.chapter() else { return };
            let scenes = chapter.scenes.len() as i64;
            let partial = chapter.is_partial();
            let lines = at(&chapter.scenes, scene).map(|s| s.nodes.len() as i64);
            if !partial && rules::choices_committed(&chapter.scenes, scene, line) {
                self.prefetch(index + 1);
            }
            if !self.state.gen_loading {
                match lines {
                    None if scene >= scenes => self.advance(turn.now),
                    Some(lines) if line < 0 || line >= lines => {
                        if scene + 1 < scenes {
                            self.set_scene(scene + 1, turn.now);
                        } else {
                            self.advance(turn.now);
                        }
                    }
                    _ => {}
                }
            }
            if self.waiting && self.state.current_chapter_index == index {
                if scene + 1 < scenes {
                    self.waiting = false;
                    self.set_scene(scene + 1, turn.now);
                } else if !partial {
                    self.waiting = false;
                    if rules::poem_due(&self.state) {
                        self.open_poem(&mut dice);
                    } else {
                        self.advance(turn.now);
                    }
                }
            }
            let after =
                (self.state.screen, self.state.current_chapter_index, self.state.current_scene_index, self.waiting);
            if after == before {
                return;
            }
        }
    }

    // ── The written story ───────────────────────────────────────────────────────────────────────────────────────────

    fn set_scene(&mut self, index: i64, now: f64) {
        self.state.current_scene_index = index;
        self.state.current_dialogue_index = 0;
        if self.state.game_started {
            self.save(0, now);
            self.save_soon();
        }
    }

    fn story_next(&mut self, now: f64, dice: &mut Dice) {
        let Some((scene, node)) = self.story_node() else { return };
        if node.choices.is_some() {
            return;
        }
        if self.state.current_dialogue_index + 1 < scene.dialogue_nodes.len() as i64 {
            self.state.current_dialogue_index += 1;
            return;
        }
        let Some(chapter) = data::chapter(&self.state.current_chapter) else { return };
        let next = self.state.current_scene_index + 1;
        if let Some(puzzle) = chapter.puzzle
            && self.state.current_scene_index == chapter.scenes.len() as i64 - 1
        {
            let Some(mut puzzle) = json::read::<Puzzle>(&puzzle) else { return };
            if puzzle.required_word_count.is_some() {
                let categories: Vec<&str> = chapter.puzzle_categories.iter().map(|c| c.0).collect();
                puzzle.word_pool = Some(words::pool(50, &categories, dice));
            }
            self.start_puzzle(puzzle);
        } else if next < story_scenes(&self.state.current_chapter).len() as i64 {
            self.set_scene(next, now);
        } else {
            self.set_screen(Screen::Summary);
        }
    }

    fn story_choose(&mut self, i: usize) {
        let Some(choice) = self.story_node().and_then(|(_, n)| n.choices.as_ref()?.0.get(i)) else { return };
        for (id, change) in choice.affinity.iter() {
            if let Some(bond) = self.state.affinity.get_mut(id) {
                add_points(bond, *change);
            }
        }
        for (key, value) in choice.flags.iter() {
            self.state.story_flags.insert(key, Raw(value.0.to_owned()));
        }
        self.state.current_dialogue_index += 1;
        self.save_soon();
    }

    fn start_puzzle(&mut self, puzzle: Puzzle) {
        let lines = puzzle.rest.get("type").and_then(read::<String>).is_some_and(|t| t == LINE_ARRANGE);
        let s = &mut self.state;
        s.selected_words = Vec::new();
        s.arranged_line_ids = puzzle.lines.iter().flatten().map(|l| l.id.clone()).collect();
        s.current_puzzle = Some(puzzle);
        s.current_poem_score = None;
        s.screen = if lines { Screen::PuzzleLineArrange } else { Screen::PuzzleWordSelect };
    }

    fn toggle_word(&mut self, id: &str) {
        let Some(puzzle) = &self.state.current_puzzle else { return };
        let most = puzzle.required_word_count;
        let selected = &mut self.state.selected_words;
        if selected.iter().any(|w| w == id) {
            selected.retain(|w| w != id);
        } else if most.is_none_or(|most| (selected.len() as f64) < most) {
            selected.push(id.to_owned());
        }
    }

    fn submit_words(&mut self, now: f64) {
        let Some(puzzle) = &self.state.current_puzzle else { return };
        if puzzle.required_word_count != Some(self.state.selected_words.len() as f64) {
            return;
        }
        let chosen = words::by_ids(&self.state.selected_words);
        let text = chosen.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        let score = scoring::word_select(&chosen);
        self.submit_poem(score, self.state.selected_words.clone(), text, "word_select", now);
    }

    /// The puzzle's lines in the order they stand.
    pub fn arranged_lines(&self) -> Vec<&PoemLine> {
        let lines = self.state.current_puzzle.as_ref().and_then(|p| p.lines.as_ref());
        let Some(lines) = lines else { return Vec::new() };
        self.state.arranged_line_ids.iter().filter_map(|id| lines.iter().find(|l| l.id == *id)).collect()
    }

    fn submit_lines(&mut self, now: f64, dice: &mut Dice) {
        let Some(puzzle) = &self.state.current_puzzle else { return };
        let arranged = self.arranged_lines();
        let text = arranged.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let ids = arranged.iter().map(|l| l.id.clone()).collect();
        let score = scoring::line_arrange(&arranged, puzzle.optimal_orders.as_deref().unwrap_or_default(), dice);
        self.submit_poem(score, ids, text, LINE_ARRANGE, now);
    }

    fn submit_poem(&mut self, score: PoemScore, words: Vec<String>, text: String, kind: &str, now: f64) {
        let s = &mut self.state;
        let mut scores = Ordered::default();
        for (id, one) in score.character_scores.iter() {
            scores.insert(id, one.score);
            if let Some(bond) = s.affinity.get_mut(id) {
                add_points(bond, one.affinity_change);
                bond.poems_shared += 1.0;
                if one.score >= 80.0 {
                    bond.poems_loved += 1.0;
                }
                if one.score <= 30.0 {
                    bond.poems_hated += 1.0;
                }
            }
        }
        s.poem_history.push(PoemRecord {
            id: ["poem-", &number(now)].concat(),
            words,
            text,
            timestamp: now,
            chapter: s.current_chapter.clone(),
            puzzle_type: kind.to_owned(),
            scores,
            grade: score.grade.clone(),
            ..Default::default()
        });
        s.current_poem_score = Some(score);
        s.total_poems_written += 1.0;
        s.screen = Screen::Presentation;
        self.save(0, now);
        if self.state.is_logged_in {
            self.db_save();
        }
    }

    fn complete_chapter(&mut self, now: f64) {
        let s = &mut self.state;
        if !s.completed_chapters.contains(&s.current_chapter) {
            s.completed_chapters.push(s.current_chapter.clone());
        }
        self.save(0, now);
        if self.state.is_logged_in {
            self.db_save();
        }
    }

    fn next_chapter(&mut self, now: f64) {
        let Some(next) = progress::next_chapter(&self.state.current_chapter) else { return };
        let s = &mut self.state;
        s.current_chapter = next.to_owned();
        s.current_scene_index = 0;
        s.current_dialogue_index = 0;
        s.current_puzzle = None;
        s.current_poem_score = None;
        s.screen = Screen::Dialogue;
        self.save(0, now);
        self.save_soon();
    }
}
