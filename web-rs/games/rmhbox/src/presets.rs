//! The host's saved settings per minigame (`PresetBar`, `ManagePresets`, `use-presets`). Applying one only fills the form:
//! the values go out over the ordinary settings event, which the server holds to the game's schema.

use std::collections::{BTreeMap, BTreeSet};

use kit::cx::Answer;
use kit::{Cx, Html, html, use_t};
use rmhbox_rules::c2s;
use serde::{Deserialize, Serialize};

use crate::app::{App, Msg};
use crate::view::act;
use crate::wire::{self, Values};

const PATH: &str = "/api/rmhbox/presets";
const PER_GAME: usize = 10;

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub minigame_id: String,
    pub name: String,
    pub values: Values,
    pub is_default: bool,
    /// Some stored values no longer fit the game.
    pub reset: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Listed {
    presets: Vec<Preset>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Made {
    preset: Preset,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Refused {
    code: String,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Buttons,
    Save,
    Rename,
    Delete,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Done {
    Saved,
    Updated,
    Renamed,
    Deleted,
}

#[derive(Serialize, Deserialize)]
pub enum PresetMsg {
    Apply(String),
    Mode(Mode),
    Name(String),
    Submit,
    Update,
    Default,
    Remove,
    ManageRename(String),
    ManageName(String),
    ManageSubmit,
    ManageDelete(String),
    ManageRemove,
    ManageCancel,
    #[serde(skip)]
    Listed(Option<String>, Answer),
    #[serde(skip)]
    Auto(String, String, Answer),
    #[serde(skip)]
    Answered(Done, Answer),
}

#[derive(Default)]
pub struct Presets {
    /// Of the game whose settings are open.
    game: Vec<Preset>,
    /// Every one of the member's.
    all: Option<Vec<Preset>>,
    failed: bool,
    loading: bool,
    busy: bool,
    selected: BTreeMap<String, String>,
    notice: BTreeSet<String>,
    auto_key: Option<String>,
    mode: Mode,
    name: String,
    renaming: Option<(String, String)>,
    deleting: Option<String>,
}

impl Presets {
    /// Asks for one game's presets, or for all of them.
    pub fn load(&mut self, game: Option<String>, cx: &mut Cx<Msg>) {
        (self.loading, self.failed, self.mode) = (true, false, Mode::Buttons);
        (self.renaming, self.deleting) = (None, None);
        let path = match &game {
            Some(id) => format!("{PATH}?minigame={id}"),
            None => PATH.to_owned(),
        };
        cx.get(&path, move |answer| Msg::Preset(PresetMsg::Listed(game, answer)));
    }

    /// The default preset, applied once for this pick.
    pub fn auto(&mut self, key: &str, game: &str, cx: &mut Cx<Msg>) {
        if self.auto_key.as_deref() == Some(key) {
            return;
        }
        self.auto_key = Some(key.to_owned());
        self.game.clear();
        let (key, game) = (key.to_owned(), game.to_owned());
        cx.get(&format!("{PATH}?minigame={game}"), move |answer| Msg::Preset(PresetMsg::Auto(key, game, answer)));
    }

    fn chosen(&self, game: &str) -> Option<&Preset> {
        let id = self.selected.get(game)?;
        self.game.iter().find(|p| &p.id == id)
    }

    pub fn bar(&self, app: &App) -> Html {
        let t = use_t("rmhbox-presets");
        let Some(settings) = &app.store.settings else { return html!() };
        if app.user.is_none() {
            return html!();
        }
        let id = settings.minigame_id.as_str();
        let chosen = self.chosen(id);
        let full = self.game.len() >= PER_GAME;
        let button = "min-h-11 rounded-app-sm bg-app-surface-hover px-3 py-1.5 text-xs font-semibold text-app-text transition-colors hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-40";
        let send = |msg: PresetMsg| act(Msg::Preset(msg));
        html! {
            div class="mb-3 space-y-2 border-b border-app-border pb-3" {
                div class="flex flex-wrap items-center gap-2" {
                    label for="rmhbox-preset-select" class="text-xs font-semibold text-app-text-muted" { (t.s("preset", "Preset")) }
                    select id="rmhbox-preset-select" data-change=(send(PresetMsg::Apply("$value".into()))) disabled[self.loading || self.failed || self.busy]
                        class="min-h-11 w-auto min-w-36 rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text" {
                        option value="" selected[chosen.is_none()] { (t.s("game-defaults", "Game defaults")) }
                        @for p in &self.game {
                            option value=(p.id) selected[chosen.is_some_and(|c| c.id == p.id)] {
                                @if p.is_default { (t.with("default-option", "{{name}} (default)", &[("name", &p.name)])) } @else { (p.name) }
                            }
                        }
                    }
                    @if self.failed { span class="text-xs text-app-text-muted" { (t.s("load-failed", "Presets could not be loaded")) } }
                }
                @if self.mode == Mode::Buttons {
                    div class="flex flex-wrap gap-2" {
                        button type="button" class=(button) disabled[self.busy || self.loading || full] data-do=(send(PresetMsg::Mode(Mode::Save))) { (t.s("save-as", "Save as preset")) }
                        @if let Some(p) = chosen {
                            button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::Update)) { (t.s("update", "Update")) }
                            button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::Mode(Mode::Rename))) { (t.s("rename", "Rename")) }
                            button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::Default)) aria-pressed=(if p.is_default { "true" } else { "false" }) {
                                (if p.is_default { t.s("clear-default", "Stop using by default") } else { t.s("use-default", "Use by default") })
                            }
                            button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::Mode(Mode::Delete))) { (t.s("delete", "Delete")) }
                        }
                    }
                    @if full { p class="text-xs text-app-text-muted" { (t.s("game-limit", "You can keep 10 presets per game")) } }
                }
                @if matches!(self.mode, Mode::Save | Mode::Rename) {
                    form class="flex flex-wrap items-center gap-2" data-submit=(send(PresetMsg::Submit)) {
                        label for="rmhbox-preset-name" class="sr-only" { (t.s("name-label", "Preset name")) }
                        input id="rmhbox-preset-name" value=(self.name) maxlength="40" data-input=(send(PresetMsg::Name("$value".into())))
                            placeholder=(t.s("name-placeholder", "Quick round")) autocomplete="off"
                            class="h-11 min-w-40 flex-1 rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text";
                        button type="submit" class=(button) disabled[self.busy || self.name.trim().is_empty()] {
                            (if self.mode == Mode::Save { t.s("save", "Save") } else { t.s("rename", "Rename") })
                        }
                        button type="button" class=(button) data-do=(send(PresetMsg::Mode(Mode::Buttons))) { (t.s("cancel", "Cancel")) }
                    }
                }
                @if self.mode == Mode::Delete && chosen.is_some() {
                    div class="flex flex-wrap items-center gap-2" role="group" aria-label=(t.s("delete-title", "Delete this preset?")) {
                        span class="text-xs text-app-text" { (t.s("delete-title", "Delete this preset?")) }
                        button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::Remove)) { (t.s("delete", "Delete")) }
                        button type="button" class=(button) data-do=(send(PresetMsg::Mode(Mode::Buttons))) { (t.s("cancel", "Cancel")) }
                    }
                }
                p role="status" aria-live="polite" class="text-xs text-app-text-muted" {
                    @if self.notice.contains(id) { (t.s("reset-notice", "Some settings were reset because the game changed")) }
                }
            }
        }
    }

    pub fn manage(&self, app: &App) -> Html {
        let t = use_t("rmhbox-presets");
        if app.user.is_none() {
            return html!();
        }
        let button = "min-h-11 rounded-app-sm bg-app-surface-hover px-2.5 py-1 text-xs font-semibold text-app-text transition-colors hover:brightness-110 disabled:opacity-40";
        let send = |msg: PresetMsg| act(Msg::Preset(msg));
        let mut groups: BTreeMap<&str, Vec<&Preset>> = BTreeMap::new();
        for p in self.all.iter().flatten() {
            groups.entry(&p.minigame_id).or_default().push(p);
        }
        html! {
            section class="space-y-2" aria-label=(t.s("manage-title", "Manage presets")) {
                h4 class="text-xs font-semibold text-app-text-muted" { (t.s("manage-title", "Manage presets")) }
                @if self.loading { p class="text-xs text-app-text-muted" { (t.s("loading", "Loading presets")) } }
                @if self.failed { p class="text-xs text-app-text-muted" { (t.s("load-failed", "Presets could not be loaded")) } }
                @if self.all.as_ref().is_some_and(Vec::is_empty) {
                    p class="text-xs text-app-text-muted" { (t.s("manage-empty", "No presets yet. Save one from a game’s settings.")) }
                }
                @for (game, presets) in &groups {
                    div data-key=(game) {
                        p class="text-xs font-semibold text-app-text" { (rmhbox_rules::minigame(game).map_or(*game, |g| g.display_name)) }
                        ul {
                            @for p in presets {
                                li data-key=(p.id) class="flex flex-wrap items-center gap-2 border-b border-app-border py-1.5" {
                                    @if let Some((_, name)) = self.renaming.as_ref().filter(|(id, _)| *id == p.id) {
                                        form class="flex flex-1 items-center gap-2" data-submit=(send(PresetMsg::ManageSubmit)) {
                                            input aria-label=(t.s("name-label", "Preset name")) value=(name) maxlength="40"
                                                data-input=(send(PresetMsg::ManageName("$value".into()))) autocomplete="off"
                                                class="h-11 min-w-0 flex-1 rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text";
                                            button type="submit" class=(button) disabled[self.busy || name.trim().is_empty()] { (t.s("save", "Save")) }
                                            button type="button" class=(button) data-do=(send(PresetMsg::ManageCancel)) { (t.s("cancel", "Cancel")) }
                                        }
                                    } @else if self.deleting.as_deref() == Some(p.id.as_str()) {
                                        span class="flex-1 text-xs text-app-text" { (t.s("delete-title", "Delete this preset?")) }
                                        button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::ManageRemove)) { (t.s("delete", "Delete")) }
                                        button type="button" class=(button) data-do=(send(PresetMsg::ManageCancel)) { (t.s("cancel", "Cancel")) }
                                    } @else {
                                        span class="min-w-0 flex-1 truncate text-sm text-app-text" {
                                            (p.name)
                                            @if p.is_default { span class="ms-2 text-xs text-app-text-muted" { (t.s("default-badge", "Default")) } }
                                        }
                                        button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::ManageRename(p.id.clone()))) { (t.s("rename", "Rename")) }
                                        button type="button" class=(button) disabled[self.busy] data-do=(send(PresetMsg::ManageDelete(p.id.clone()))) { (t.s("delete", "Delete")) }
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct New<'a> {
    minigame_id: &'a str,
    name: &'a str,
    values: &'a Values,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Patch<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<&'a Values>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_default: Option<bool>,
}

/// Fills the form from a preset, or goes back to the game's defaults.
fn apply(app: &mut App, game: &str, preset: Option<&Preset>, cx: &mut Cx<Msg>) {
    let lobby_id = app.lobby_id();
    if lobby_id.is_empty() {
        return;
    }
    match preset {
        Some(p) => cx.emit(c2s::GAME_UPDATE_SETTINGS, &wire::Settings { lobby_id: &lobby_id, settings: &p.values }),
        None => cx.emit(c2s::GAME_RESET_SETTINGS, &wire::InLobby { lobby_id: &lobby_id }),
    }
    let presets = &mut app.presets;
    match preset {
        Some(p) => presets.selected.insert(game.to_owned(), p.id.clone()),
        None => presets.selected.remove(game),
    };
    if preset.is_some_and(|p| p.reset) {
        presets.notice.insert(game.to_owned());
    } else {
        presets.notice.remove(game);
    }
}

fn answered(done: Done) -> impl FnOnce(Answer) -> Msg {
    move |answer| Msg::Preset(PresetMsg::Answered(done, answer))
}

pub fn update(app: &mut App, msg: PresetMsg, cx: &mut Cx<Msg>) {
    let t = use_t("rmhbox-presets");
    let game = app.store.settings.as_ref().map(|s| s.minigame_id.clone()).unwrap_or_default();
    match msg {
        PresetMsg::Apply(id) => {
            let preset = app.presets.game.iter().find(|p| p.id == id).cloned();
            apply(app, &game, preset.as_ref(), cx);
        }
        PresetMsg::Mode(mode) => {
            app.presets.mode = mode;
            app.presets.name = match mode {
                Mode::Rename => app.presets.chosen(&game).map(|p| p.name.clone()).unwrap_or_default(),
                _ => String::new(),
            };
            match mode {
                Mode::Save | Mode::Rename => cx.focus("#rmhbox-preset-name"),
                Mode::Buttons => cx.focus("#rmhbox-preset-select"),
                Mode::Delete => {}
            }
        }
        PresetMsg::Name(name) => app.presets.name = name.chars().take(40).collect(),
        PresetMsg::Submit => {
            let name = app.presets.name.trim().to_owned();
            if name.is_empty() || app.presets.busy {
                return;
            }
            if app.presets.mode == Mode::Save {
                let Some(settings) = &app.store.settings else { return };
                let body = New { minigame_id: &game, name: &name, values: &settings.values };
                cx.send("POST", PATH, Some(&body), answered(Done::Saved));
                app.presets.busy = true;
            } else if let Some(id) = app.presets.chosen(&game).map(|p| p.id.clone()) {
                let body = Patch { name: Some(&name), ..Patch::default() };
                cx.send("PATCH", &format!("{PATH}/{id}"), Some(&body), answered(Done::Renamed));
                app.presets.busy = true;
            }
        }
        PresetMsg::Update => {
            let Some(id) = app.presets.chosen(&game).map(|p| p.id.clone()) else { return };
            let Some(settings) = &app.store.settings else { return };
            let body = Patch { values: Some(&settings.values), ..Patch::default() };
            cx.send("PATCH", &format!("{PATH}/{id}"), Some(&body), answered(Done::Updated));
            app.presets.busy = true;
        }
        PresetMsg::Default => {
            let Some((id, is)) = app.presets.chosen(&game).map(|p| (p.id.clone(), p.is_default)) else { return };
            let body = Patch { is_default: Some(!is), ..Patch::default() };
            cx.send("PATCH", &format!("{PATH}/{id}"), Some(&body), answered(Done::Renamed));
            app.presets.busy = true;
        }
        PresetMsg::Remove => {
            let Some(id) = app.presets.chosen(&game).map(|p| p.id.clone()) else { return };
            cx.send("DELETE", &format!("{PATH}/{id}"), None::<&wire::Nothing>, answered(Done::Deleted));
            app.presets.busy = true;
        }
        PresetMsg::ManageRename(id) => {
            let name = app.presets.all.iter().flatten().find(|p| p.id == id).map(|p| p.name.clone());
            (app.presets.renaming, app.presets.deleting) = (name.map(|n| (id, n)), None);
        }
        PresetMsg::ManageName(name) => {
            if let Some((_, held)) = &mut app.presets.renaming {
                *held = name.chars().take(40).collect();
            }
        }
        PresetMsg::ManageSubmit => {
            let Some((id, name)) = app.presets.renaming.clone() else { return };
            let name = name.trim();
            if name.is_empty() {
                return;
            }
            let body = Patch { name: Some(name), ..Patch::default() };
            cx.send("PATCH", &format!("{PATH}/{id}"), Some(&body), answered(Done::Renamed));
            app.presets.busy = true;
        }
        PresetMsg::ManageDelete(id) => (app.presets.deleting, app.presets.renaming) = (Some(id), None),
        PresetMsg::ManageRemove => {
            let Some(id) = app.presets.deleting.clone() else { return };
            cx.send("DELETE", &format!("{PATH}/{id}"), None::<&wire::Nothing>, answered(Done::Deleted));
            app.presets.busy = true;
        }
        PresetMsg::ManageCancel => (app.presets.renaming, app.presets.deleting) = (None, None),
        PresetMsg::Listed(of, answer) => {
            app.presets.loading = false;
            match answer.found::<Listed>() {
                Some(listed) if of.is_some() => app.presets.game = listed.presets,
                Some(listed) => app.presets.all = Some(listed.presets),
                None => app.presets.failed = true,
            }
        }
        PresetMsg::Auto(key, of, answer) => {
            // The pick has moved on.
            if app.presets.auto_key.as_deref() != Some(key.as_str()) || of != game {
                return;
            }
            let Some(listed) = answer.found::<Listed>() else { return };
            let preset = listed.presets.iter().find(|p| p.is_default).cloned();
            app.presets.game = listed.presets;
            match preset {
                Some(preset) => apply(app, &game, Some(&preset), cx),
                // No default: the form opens on the game's own.
                None => {
                    app.presets.selected.remove(&game);
                }
            }
        }
        PresetMsg::Answered(done, answer) => {
            app.presets.busy = false;
            if !answer.ok() {
                let code = kit::json::read::<Refused>(&answer.text).unwrap_or_default().code;
                let said = match code.as_str() {
                    "name-taken" => t.s("name-taken", "You already have a preset with that name"),
                    "game-limit" => t.s("game-limit", "You can keep 10 presets per game"),
                    "total-limit" => t.s("total-limit", "You can keep 100 presets in total"),
                    _ => t.s("save-failed", "Could not save the preset"),
                };
                app.toast("error", said, cx);
                return;
            }
            let managing = app.presets.renaming.is_some() || app.presets.deleting.is_some();
            match done {
                Done::Saved => {
                    if let Some(made) = answer.found::<Made>() {
                        app.presets.selected.insert(game.clone(), made.preset.id);
                    }
                    app.toast("success", t.s("saved", "Preset saved"), cx);
                }
                Done::Updated => app.toast("success", t.s("updated", "Preset updated"), cx),
                Done::Deleted => {
                    if !managing {
                        app.presets.selected.remove(&game);
                    }
                    app.toast("success", t.s("deleted", "Preset deleted"), cx);
                }
                Done::Renamed => {}
            }
            app.presets.load((!managing).then_some(game), cx);
        }
    }
}
