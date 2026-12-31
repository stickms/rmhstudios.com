//! The screens around the story: title, settings, a new story, saves, journal, progress, cast, the end.
//!
//! The shell: [`load`] once, [`stored`] for every write to storage, [`entered`] at the start and whenever
//! `store.state.screen` changes, [`update`], [`view`], [`key`].

mod cast;
mod gallery;
mod journal;
mod menu;
mod parts;
mod progress;
mod saves;
mod settings;
mod setup;
mod web;

use kit::{Cx, Html, Key, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::persistence::{self, PROGRESS, SAVE, SLOTS};
use crate::engine::progress::Progress;
use crate::engine::rules::toned_prompt;
use crate::engine::store::{Act, Store};
use crate::engine::types::Screen;

/// What these screens remember that no save does.
#[derive(Default)]
pub struct Local {
    /// What storage holds under the ten slots' keys.
    slots: [Option<String>; SLOTS],
    /// Counts the screens entered: a wait or an answer of an older one is dropped.
    visit: u32,
    has_save: bool,
    /// The account is being asked whether it has a save.
    checking: bool,
    tagline: u8,
    /// The line of the wait on show.
    step: usize,
    /// Counts the waits, so that one's ticks do not move the next.
    waits: u32,
    form: setup::Form,
    cleared: bool,
    slot_message: Option<String>,
    messages: u32,
    poem: Option<String>,
    account: Option<Progress>,
    syncing: bool,
    copied: bool,
    copies: u32,
    /// The seed to copy by hand, when the clipboard refused.
    by_hand: Option<String>,
    copy_refused: bool,
    toast: Option<Toast>,
    toasts: u32,
    gallery: gallery::Gallery,
}

struct Toast {
    text: String,
    bad: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Go(Screen),
    Back,
    Quit,
    Continue,
    Tagline(u32),
    Step(u32),
    SaveFound(u32, bool),
    Copy(String),
    CopyCheck(u32, u8),
    CopyDone(u32),
    CopyAgain,
    CopyClose,
    Name(String),
    Pronouns(String),
    CustomOn,
    Custom(String),
    Drawn(String),
    Prompt(String),
    Example(usize),
    Intense,
    Seed(String),
    Begin,
    Surprise,
    LoadSeed,
    Replay,
    Gallery,
    Seeds(gallery::Ask),
    ToastGone(u32),
    PlayerName(String),
    PlayerPronouns(String),
    Mature(bool),
    TextSpeed(String),
    Reduced(bool),
    Music(String),
    Sfx(String),
    ClearLocal,
    ClearedDone(u32),
    Slot(usize),
    Delete(usize),
    SlotDone(u32),
    Poem(String),
    Account(u32, Option<String>),
    Escape,
}

/// The value of `data-do` for a message of these screens.
fn press(msg: Msg) -> String {
    act(&crate::ui::Msg::Menu(msg))
}

/// The value of `data-input`: the field's text goes into the message.
fn field(msg: fn(String) -> Msg) -> String {
    press(msg("$value".to_owned()))
}

/// Reads the slots from storage, once, as the game begins.
pub fn load(local: &mut Local, read: impl Fn(&str) -> Option<String>) {
    for (i, slot) in local.slots.iter_mut().enumerate() {
        *slot = read(&persistence::key(i));
    }
}

/// Storage was written (`None`: removed). The shell says so for each write it carries out.
pub fn stored(local: &mut Local, key: &str, value: Option<&str>) {
    if let Some(i) = (0..SLOTS).find(|i| persistence::key(*i) == key) {
        local.slots[i] = value.map(str::to_owned);
    }
}

/// What a slot holds, for `Act::Continue`, `Act::Restore` and `Act::Answer`.
pub fn slot_text(local: &Local, slot: usize) -> Option<String> {
    local.slots.get(slot).cloned().flatten()
}

/// What each screen of React's does as it is put on the page.
pub fn entered<M: 'static>(local: &mut Local, store: &Store, cx: &mut Cx<M>, wrap: fn(Msg) -> M) -> Vec<Act> {
    local.visit = local.visit.wrapping_add(1);
    let visit = local.visit;
    local.copied = false;
    local.by_hand = None;
    local.copy_refused = false;
    local.gallery = gallery::Gallery::default();
    let state = &store.state;
    match state.screen {
        Screen::Menu => {
            local.tagline = 0;
            local.has_save = slot_text(local, 0).is_some_and(|text| persistence::parse(&text).is_some());
            local.checking = !local.has_save && state.is_logged_in;
            if local.checking {
                cx.get(SAVE, move |answer| {
                    #[derive(Default, Deserialize)]
                    #[serde(default, rename_all = "camelCase")]
                    struct Found {
                        save_data: Option<kit::json::Raw>,
                    }
                    let found = answer.found::<Found>().unwrap_or_default();
                    wrap(Msg::SaveFound(visit, found.save_data.is_some_and(|data| data.0 != "null")))
                });
            }
            if state.settings.reduced_motion != Some(true) {
                cx.later(4200.0, wrap(Msg::Tagline(visit)));
            }
        }
        Screen::WorldSetup => local.form = setup::Form::of(&state.settings),
        Screen::Settings => local.cleared = false,
        Screen::Save | Screen::Load => local.slot_message = None,
        Screen::Journal => local.poem = state.poem_history.last().map(|p| p.id.clone()),
        Screen::Progress => {
            local.account = None;
            local.syncing = state.is_logged_in;
            if state.is_logged_in {
                cx.get(PROGRESS, move |answer| wrap(Msg::Account(visit, answer.ok().then_some(answer.text))));
            }
        }
        Screen::Complete if state.world.is_none() => return vec![Act::SetScreen(Screen::Menu)],
        _ => {}
    }
    Vec::new()
}

/// Starts the lines of a wait going.
fn wait<M: 'static>(local: &mut Local, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    local.step = 0;
    local.waits = local.waits.wrapping_add(1);
    cx.later(1600.0, wrap(Msg::Step(local.waits)));
}

fn say<M: 'static>(local: &mut Local, text: &str, bad: bool, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    local.toast = Some(Toast { text: text.to_owned(), bad });
    local.toasts = local.toasts.wrapping_add(1);
    cx.later(4000.0, wrap(Msg::ToastGone(local.toasts)));
}

/// `{"key":value}` for `Act::Settings`.
fn patch(key: &str, value: &impl Serialize) -> Act {
    let value = kit::json::write(value).unwrap_or_else(|| "null".to_owned());
    Act::Settings(["{\"", key, "\":", &value, "}"].concat())
}

fn start(local: &mut Local, seed: Option<String>, random: bool) -> Vec<Act> {
    let form = &local.form;
    let name = match form.name.trim() {
        "" => "You",
        name => name,
    };
    let custom = if form.custom_on { form.custom.trim() } else { "" };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Chosen<'a> {
        player_name: &'a str,
        player_pronouns: &'a str,
        custom_pronouns: &'a str,
        attraction: &'a str,
    }
    let chosen = Chosen {
        player_name: name,
        player_pronouns: &form.pronouns,
        custom_pronouns: custom,
        attraction: &form.attraction,
    };
    // A shared seed keeps the tone it was written with.
    let prompt = seed.is_none().then(|| toned_prompt(if random { "" } else { &form.prompt }, form.intense));
    let name = Some(name.to_owned());
    vec![Act::Settings(kit::json::write(&chosen).unwrap_or_default()), Act::Start { seed, prompt, name }]
}

/// What a message of these screens does to the store, in order. `wrap` makes a message of theirs into the game's,
/// for an answer or a wait.
pub fn update<M: 'static>(local: &mut Local, msg: Msg, store: &Store, cx: &mut Cx<M>, wrap: fn(Msg) -> M) -> Vec<Act> {
    let state = &store.state;
    match msg {
        Msg::Go(screen) => return vec![Act::SetScreen(screen)],
        Msg::Back => return vec![Act::GoBack],
        Msg::Quit => cx.go("/games"),
        Msg::Continue => {
            if !state.is_syncing {
                wait(local, cx, wrap);
                return vec![Act::Continue { local: slot_text(local, 0) }];
            }
        }
        Msg::Tagline(visit) => {
            if visit == local.visit && state.screen == Screen::Menu && state.settings.reduced_motion != Some(true) {
                local.tagline = (local.tagline + 1) % 4;
                cx.later(4200.0, wrap(Msg::Tagline(visit)));
            }
        }
        Msg::Step(waits) => {
            if waits == local.waits && (state.is_syncing || state.gen_loading) && local.step < 6 {
                local.step += 1;
                cx.later(1600.0, wrap(Msg::Step(waits)));
            }
        }
        Msg::SaveFound(visit, found) => {
            if visit == local.visit {
                local.has_save |= found;
                local.checking = false;
            }
        }
        Msg::Copy(seed) => {
            web::copy(&seed);
            local.copies = local.copies.wrapping_add(1);
            local.by_hand = Some(seed);
            local.copy_refused = false;
            return copy_check(local, local.copies, 0, cx, wrap);
        }
        Msg::CopyCheck(copy, tries) => return copy_check(local, copy, tries, cx, wrap),
        Msg::CopyDone(copy) => {
            if copy == local.copies {
                local.copied = false;
            }
        }
        Msg::CopyAgain => {
            if let Some(seed) = &local.by_hand {
                web::copy(seed);
                cx.focus("#vc-copy-text");
            }
        }
        Msg::CopyClose => local.by_hand = None,
        Msg::Name(name) => local.form.name = name,
        Msg::Pronouns(pronouns) => (local.form.custom_on, local.form.pronouns) = (false, pronouns),
        Msg::CustomOn => local.form.custom_on = true,
        Msg::Custom(custom) => local.form.custom = custom,
        Msg::Drawn(attraction) => local.form.attraction = attraction,
        Msg::Prompt(prompt) => local.form.prompt = prompt,
        Msg::Example(i) => {
            if let Some(example) = setup::EXAMPLES.get(i) {
                local.form.prompt = (*example).to_owned();
                local.form.filled = local.form.filled.wrapping_add(1);
            }
        }
        Msg::Intense => local.form.intense = !local.form.intense,
        Msg::Seed(seed) => local.form.seed = seed,
        Msg::Begin | Msg::Surprise | Msg::LoadSeed if state.gen_loading => {}
        Msg::Begin => {
            wait(local, cx, wrap);
            return start(local, None, false);
        }
        Msg::Surprise => {
            wait(local, cx, wrap);
            return start(local, None, true);
        }
        Msg::LoadSeed => {
            if !local.form.seed.trim().is_empty() {
                wait(local, cx, wrap);
                let seed = local.form.seed.clone();
                return start(local, Some(seed), false);
            }
        }
        Msg::Replay => {
            if let Some(world) = state.world.as_ref().filter(|_| !state.gen_loading) {
                return vec![Act::Start { seed: Some(world.seed.clone()), prompt: None, name: None }];
            }
        }
        Msg::Gallery => gallery::open(local, cx, wrap),
        Msg::Seeds(ask) => return gallery::update(local, ask, store, cx, wrap),
        Msg::ToastGone(toast) => {
            if toast == local.toasts {
                local.toast = None;
            }
        }
        Msg::PlayerName(name) => {
            let name = if name.is_empty() { "You" } else { &name };
            return vec![patch("playerName", &name)];
        }
        Msg::PlayerPronouns(pronouns) => return vec![patch("playerPronouns", &pronouns)],
        Msg::Mature(on) => return vec![patch("matureDefault", &on)],
        Msg::TextSpeed(speed) => return vec![patch("textSpeed", &speed)],
        Msg::Reduced(on) => return vec![patch("reducedMotion", &on)],
        Msg::Music(volume) => return volume_patch("musicVolume", &volume),
        Msg::Sfx(volume) => return volume_patch("sfxVolume", &volume),
        Msg::ClearLocal => {
            cx.forget(&persistence::key(0));
            local.slots[0] = None;
            local.cleared = true;
            local.messages = local.messages.wrapping_add(1);
            cx.later(1800.0, wrap(Msg::ClearedDone(local.messages)));
        }
        Msg::ClearedDone(message) => {
            if message == local.messages {
                local.cleared = false;
            }
        }
        Msg::Slot(i) if i < SLOTS => {
            let t = use_t("c-versecraft");
            if state.screen == Screen::Save {
                let message = t.with("saved-to-slot", "Saved to slot {{slotId}}", &[("slotId", &i)]).into_owned();
                slot_say(local, message, cx, wrap);
                return vec![Act::SaveSlot { slot: i }];
            }
            match slot_text(local, i).filter(|text| persistence::parse(text).is_some()) {
                Some(text) => return vec![Act::Load { local: Some(text) }],
                None => slot_say(local, t.s("no-save-in-slot", "No save in this slot").to_owned(), cx, wrap),
            }
        }
        Msg::Slot(_) => {}
        Msg::Delete(i) => {
            // The auto-save is not deleted from this list.
            if state.screen == Screen::Save && (1..SLOTS).contains(&i) {
                cx.forget(&persistence::key(i));
                local.slots[i] = None;
            }
        }
        Msg::SlotDone(message) => {
            if message == local.messages {
                local.slot_message = None;
            }
        }
        Msg::Poem(id) => local.poem = Some(id),
        Msg::Account(visit, text) => {
            if visit == local.visit {
                #[derive(Default, Deserialize)]
                #[serde(default)]
                struct Found {
                    progress: Option<Progress>,
                }
                local.account = text.and_then(|text| kit::json::read::<Found>(&text)).and_then(|f| f.progress);
                local.syncing = false;
            }
        }
        Msg::Escape => {
            let g = &mut local.gallery;
            if local.by_hand.take().is_none()
                && g.asking.take().is_none()
                && g.report.take().is_none()
                && g.publish.take().is_none()
            {
                g.open = false;
            }
        }
    }
    Vec::new()
}

fn volume_patch(key: &str, typed: &str) -> Vec<Act> {
    match kit::json::read::<f64>(typed) {
        Some(volume) if (0.0..=1.0).contains(&volume) => vec![patch(key, &volume)],
        _ => Vec::new(),
    }
}

fn slot_say<M: 'static>(local: &mut Local, message: String, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    local.slot_message = Some(message);
    local.messages = local.messages.wrapping_add(1);
    cx.later(2000.0, wrap(Msg::SlotDone(local.messages)));
}

/// The clipboard answers in its own time: asked again for a second, then the seed is shown to copy by hand.
fn copy_check<M: 'static>(local: &mut Local, copy: u32, tries: u8, cx: &mut Cx<M>, wrap: fn(Msg) -> M) -> Vec<Act> {
    if copy != local.copies {
        return Vec::new();
    }
    match web::copied() {
        Some(true) => {
            local.by_hand = None;
            local.copied = true;
            cx.later(1600.0, wrap(Msg::CopyDone(copy)));
        }
        None if tries < 10 => cx.later(100.0, wrap(Msg::CopyCheck(copy, tries + 1))),
        _ => local.copy_refused = true,
    }
    Vec::new()
}

/// Escape closes the dialog on top. The shell gives these screens the keys it has no use for.
pub fn key(local: &Local, key: &Key) -> Option<Msg> {
    if !key.dialog {
        return None;
    }
    match key.key.as_str() {
        "Escape" => Some(Msg::Escape),
        "ArrowLeft" | "ArrowRight" if key.at == "gallery-tab" && local.gallery.open => {
            Some(Msg::Seeds(gallery::Ask::Sort((key.key == "ArrowRight") != (kit::words::language() == "ar"))))
        }
        _ => None,
    }
}

fn by_hand(local: &Local, t: &T) -> Html {
    // While the clipboard may still answer, nothing is shown.
    let Some(seed) = local.by_hand.as_ref().filter(|_| local.copy_refused) else { return html! {} };
    let ui = use_t("c-ui");
    parts::dialog(
        "copy",
        t.s("share-seed-copy-prompt", "Copy this seed to share your version:"),
        "",
        Msg::CopyClose,
        html! {
            input id="vc-copy-text" class=(parts::INPUT) readonly value=(seed)
                aria-label=(t.s("share-seed-copy-prompt", "Copy this seed to share your version:"));
            button type="button" class=(parts::BUTTON) data-do=(press(Msg::CopyAgain)) { (ui.s("copy", "Copy")) }
        },
    )
}

/// The screen `store.state.screen` names, of those that are theirs.
pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    let screen = match store.state.screen {
        Screen::Menu => menu::view(store, local, t),
        Screen::WorldSetup => setup::view(store, local, t),
        Screen::Settings => settings::view(store, local, t),
        Screen::Save => saves::view(store, local, t, true),
        Screen::Load => saves::view(store, local, t, false),
        Screen::Journal => journal::view(store, local, t),
        Screen::Progress => progress::view(store, local, t),
        Screen::Cast => cast::cast(store, local),
        Screen::Complete => cast::completion(store, local),
        _ => return html! {},
    };
    html! {
        (screen)
        (gallery::dialogs(store, local))
        (by_hand(local, t))
        (parts::toast(local))
    }
}
