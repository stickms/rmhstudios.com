//! The options (`components/tf2-game/menus/OptionsDialog.tsx`), the same from the main menu and from the pause menu.
//! TF2's own parts are not here: the player's name and the advanced options of its file.

use kit::{Html, html};
use serde::{Deserialize, Serialize};
use tf2_client::input::{Action, Keybinds, key_label};
use tf2_client::menus::keys::{self, Row};
use tf2_client::menus::options::{Choice, Control, ControlKind, Format, OPTIONS, Tab, Value, controls};
use tf2_client::settings::Settings;
use tf2_client::{Game, input};
use tf2_hud::js::number;
use tf2_ui::{Btn, Choice as Line, Icon, Kind, Select, Size, Tab as Leaf, Tabs, icons};

use crate::files::{Files, key_rows, say};
use crate::{SHELL, To, hud, t};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Tab(Tab),
    /// The tabs as a list, on a narrow page.
    Tabs(bool),
    /// What is behind a tab's "Advanced".
    More(Tab),
    /// A list to choose from, by its control.
    Open(String),
    Shut,
    On(String, bool),
    /// A slider, or what was chosen.
    Set(String, String),
    /// Waits for a key, for the action of a row; or no longer.
    Bind(Action, String),
    /// The key that came. None is Escape.
    #[serde(skip)]
    Key(Option<String>),
    Unbind(Action),
    UsualKeys,
    Reset,
    Full,
}

pub struct Options {
    pub tab: Tab,
    listed: bool,
    more: Option<Tab>,
    open: Option<String>,
    /// The action that waits for a key, and its row.
    pub binding: Option<(Action, String)>,
    notice: String,
}

impl Default for Options {
    fn default() -> Self {
        Self { tab: Tab::Keyboard, listed: false, more: None, open: None, binding: None, notice: String::new() }
    }
}

/// What the page has to do after a message.
#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// The settings are others now.
    Changed,
    /// The next key or button of the mouse is a [`Msg::Key`].
    Listen,
    /// Or no longer.
    Deaf,
    Full,
}

/// The name of an action where the game's list has none.
fn action_name(action: Action) -> String {
    let own = SHELL.actions.iter().find(|name| &*name.id == action.word());
    own.map_or_else(|| action.word().to_owned(), |name| t().of(&name.key, name.text.0).to_owned())
}

fn tab_name(tab: Tab, files: Option<&Files>) -> String {
    let t = t();
    let own = match tab {
        Tab::Keyboard => t.s("set_keys", "Keyboard"),
        Tab::Mouse => t.s("set_mouse", "Mouse"),
        Tab::Audio => t.s("set_audio", "Audio"),
        Tab::Video => t.s("set_video", "Video"),
        Tab::Voice => t.s("opt_tab_voice", "Voice"),
        Tab::Multiplayer => t.s("opt_tab_multiplayer", "Multiplayer"),
        Tab::Controller => t.s("set_pad", "Controller"),
        Tab::Touch => t.s("set_touch", "Touch"),
    };
    let token = OPTIONS.tabs.iter().find(|name| name.id == tab).and_then(|name| name.token);
    say(files, token.map(|token| token.0), own)
}

fn choice_name(choice: &Choice, files: Option<&Files>) -> String {
    let own = match choice.key.strip_prefix("ch_crosshair") {
        Some(n) => t().with("ch_numbered", "Crosshair {{n}}", &[("n", &n)]).into_owned(),
        None => t().of(&choice.key, choice.fallback.0).to_owned(),
    };
    say(files, choice.token.map(|token| token.0), &own)
}

/// A number as `toFixed` has it.
fn fixed(n: f64, digits: i32) -> String {
    let ten = 10_i64.pow(digits as u32);
    let all = (n.abs() * ten as f64).round() as i64;
    let rest = (all % ten).to_string();
    let zeros = &"000"[..digits as usize - rest.len()];
    [if n < 0.0 && all > 0 { "-" } else { "" }, &(all / ten).to_string(), ".", zeros, &rest].concat()
}

fn written(format: Option<Format>, n: f64) -> String {
    let whole = |n: f64| (n.round() as i64).to_string();
    match format {
        Some(Format::Percent) => whole(n * 100.0) + "%",
        Some(Format::Degrees) => whole(n) + "°",
        Some(Format::Whole) => whole(n),
        Some(Format::Fixed3) => fixed(n, 3),
        _ => fixed(n, 2),
    }
}

fn find(id: &str) -> Option<&'static Control> {
    OPTIONS.controls.iter().find(|control| &*control.id == id)
}

impl Options {
    /// Closed and opened again it begins anew, as React's does.
    pub fn begin(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, msg: Msg, game: Game, settings: &mut Settings) -> Then {
        match msg {
            Msg::Tab(tab) => (self.tab, self.listed, self.open) = (tab, false, None),
            Msg::Tabs(on) => self.listed = on,
            Msg::More(tab) => self.more = if self.more == Some(tab) { None } else { Some(tab) },
            Msg::Open(id) => self.open = if self.open.as_ref() == Some(&id) { None } else { Some(id) },
            Msg::Shut => self.open = None,
            Msg::On(id, on) => {
                let Some(control) = find(&id) else { return Then::Nothing };
                control.knob().write(game, settings, &Value::On(on));
                return Then::Changed;
            }
            Msg::Set(id, text) => {
                self.open = None;
                let Some(control) = find(&id) else { return Then::Nothing };
                let value = match control.kind {
                    ControlKind::Slider => Value::Number(number(&text).unwrap_or(f64::NAN)),
                    _ => Value::Word(text),
                };
                control.knob().write(game, settings, &value);
                return Then::Changed;
            }
            Msg::Bind(action, row) => {
                let again = self.binding.as_ref().is_some_and(|(_, had)| *had == row);
                self.binding = (!again).then_some((action, row));
                return if again { Then::Deaf } else { Then::Listen };
            }
            Msg::Key(code) => {
                let (Some((action, _)), Some(code)) = (self.binding.take(), code) else { return Then::Nothing };
                return self.bind(action, &code, &mut settings.keybinds);
            }
            Msg::Unbind(action) => {
                settings.keybinds.unbind(action);
                return Then::Changed;
            }
            Msg::UsualKeys => {
                settings.keybinds = Keybinds::usual(game);
                return Then::Changed;
            }
            Msg::Reset => {
                *settings = Settings::usual(game);
                return Then::Changed;
            }
            Msg::Full => return Then::Full,
        }
        Then::Nothing
    }

    fn bind(&mut self, action: Action, code: &str, binds: &mut Keybinds) -> Then {
        let (t, key) = (t(), key_label(code));
        let Some(lost) = keys::bind(binds, action, code) else {
            let words = "{{key}} is reserved (the menu and the console).";
            self.notice = t.with("opt_key_reserved", words, &[("key", &key)]).into_owned();
            return Then::Nothing;
        };
        let does = action_name(action);
        self.notice = if lost.is_empty() {
            t.with("opt_key_set", "{{key}} now does {{action}}.", &[("key", &key), ("action", &does)])
        } else {
            let other = lost.into_iter().map(action_name).collect::<Vec<_>>().join(", ");
            let words = "{{key}} now does {{action}}; it no longer does {{other}}.";
            t.with("opt_key_moved", words, &[("key", &key), ("action", &does), ("other", &other)])
        }
        .into_owned();
        Then::Changed
    }

    pub fn view(&self, on: &On, to: To) -> Html {
        let name = say(on.files, Some("#GameUI_Options"), t().s("settings", "Options"));
        let all = [
            Tab::Keyboard,
            Tab::Mouse,
            Tab::Audio,
            Tab::Video,
            Tab::Voice,
            Tab::Multiplayer,
            Tab::Controller,
            Tab::Touch,
        ];
        let names: Vec<_> = all.iter().map(|tab| tab_name(*tab, on.files)).collect();
        let tabs = all.iter().zip(&names).map(|(tab, name)| Leaf {
            label: name,
            icon: None,
            count: None,
            press: to(Msg::Tab(*tab).into()),
            on: *tab == self.tab,
        });
        html! {
            div class="flex flex-col gap-3" data-tab=(self.tab.word()) {
                (Tabs {
                    id: "options-tabs",
                    label: &name,
                    small: true,
                    tabs: tabs.collect(),
                    open: self.listed,
                    toggle: to(Msg::Tabs(!self.listed).into()),
                    close: to(Msg::Tabs(false).into()),
                }.html())
                div class="flex flex-col" data-key=(self.tab.word()) { (self.body(on, to)) }
                p role="status" aria-live="polite" class="min-h-4 text-xs text-app-text-muted" { (self.notice) }
                div class="flex justify-end border-t border-app-border pt-3" {
                    (Btn { kind: Kind::Ghost, text: t().s("settings_reset", "Reset all options"), press: to(Msg::Reset.into()), ..Btn::default() }.html())
                }
            }
        }
    }

    fn body(&self, on: &On, to: To) -> Html {
        let main = controls(on.game, self.tab, false);
        let more = controls(on.game, self.tab, true);
        let all = |list: &[&'static Control]| html! { @for control in list { (self.control(control, on, to)) } };
        let t = t();
        match self.tab {
            Tab::Keyboard => html! {
                (self.keyboard(on, to))
                (self.advanced(on, to, html! {
                    (all(&more))
                    p class=(HINT) { (t.s("set_dev_console_hint", "Open it with the ` key, or from the pause menu.")) }
                }))
            },
            Tab::Video => html! {
                (self.full(on, to))
                (all(&main))
                p class=(HINT) { (t.s("opt_next_load", "Quality and detail apply when the next level loads.")) }
                (self.advanced(on, to, all(&more)))
            },
            Tab::Voice => html! {
                (all(&main))
                p class="text-xs text-app-text-muted" {
                    (t.s("opt_voice_note", "Voice chat is not part of this game yet. Text chat and voice commands work as usual."))
                }
            },
            Tab::Multiplayer => {
                let look = &on.settings.crosshair;
                html! {
                    (all(&main))
                    div class="flex items-center gap-3 py-1" {
                        span class="relative inline-grid size-12 place-items-center rounded-app-sm bg-app-bg" aria-hidden="true" {
                            (hud::crosshair(look.style, &look.color, 32.0 * look.scale))
                        }
                        span class="text-xs text-app-text-dim" { (t.s("opt_crosshair_preview", "Preview")) }
                    }
                }
            }
            _ => html! {
                (all(&main))
                @if !more.is_empty() { (self.advanced(on, to, all(&more))) }
            },
        }
    }

    fn advanced(&self, on: &On, to: To, inside: Html) -> Html {
        let open = self.more == Some(self.tab);
        let shape: Icon = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
        let name = say(on.files, Some("#GameUI_AdvancedEllipsis"), t().s("opt_advanced", "Advanced…"));
        html! {
            div class="mt-2 border-t border-app-border pt-2" {
                (Btn { kind: Kind::Ghost, icon: Some(shape), text: &name, press: to(Msg::More(self.tab).into()), pressed: Some(open), ..Btn::default() }.html())
                @if open { div class="mt-1 flex flex-col" { (inside) } }
            }
        }
    }

    fn full(&self, on: &On, to: To) -> Html {
        let (t, files) = (t(), on.files);
        let now = if on.full {
            say(files, Some("#GameUI_Fullscreen"), t.s("opt_fullscreen", "Full screen"))
        } else {
            say(files, Some("#GameUI_Windowed"), t.s("opt_windowed", "Windowed"))
        };
        html! {
            div class=(ROW) {
                span class="min-w-0 text-sm text-app-text" {
                    (say(files, Some("#GameUI_DisplayMode"), t.s("opt_display_mode", "Display mode")))
                }
                (Btn { icon: Some(icons::MAXIMIZE), text: &now, press: to(Msg::Full.into()), off: !on.can_full, pressed: Some(on.full), ..Btn::default() }.html())
            }
            @if !on.can_full {
                p class=(HINT) { (t.s("opt_fullscreen_na", "This browser does not allow full screen here.")) }
            }
        }
    }

    fn keyboard(&self, on: &On, to: To) -> Html {
        let (t, files) = (t(), on.files);
        html! {
            div class="tf2m-keys" role="group" aria-label=(tab_name(Tab::Keyboard, files)) {
                @for row in key_rows(files, on.game) {
                    @match row {
                        Row::Title { id, label } => {
                            p class="tf2m-keys-title" data-key=(id) { (say(files, Some(&label), "")) }
                        }
                        Row::Bind { id, action, label, .. } => {
                            @let label = say(files, label.as_deref(), &action_name(action));
                            @let keys = on.settings.keybinds.keys(action);
                            @let waits = self.binding.as_ref().is_some_and(|(_, row)| *row == id);
                            @let written = keys.iter().map(|key| input::key_label(key)).collect::<Vec<_>>().join(" / ");
                            @let shown = if waits { t.s("bind_press", "Press a key…") } else if keys.is_empty() { t.s("bind_none", "Unbound") } else { &written };
                            div class="contents" data-bind-row=(id) data-key=(id) {
                                span class="min-w-0 text-sm text-app-text" { (label) }
                                (Btn {
                                    size: Size::Xs,
                                    kind: if waits { Kind::Primary } else { Kind::Secondary },
                                    label: Some(&t.with("bind_aria", "Change key for {{action}}", &[("action", &label)])),
                                    text: shown,
                                    press: to(Msg::Bind(action, id.clone()).into()),
                                    ..Btn::default()
                                }.html())
                                (Btn {
                                    size: Size::Xs,
                                    kind: Kind::Ghost,
                                    text: &say(files, Some("#GameUI_ClearKey"), t.s("bind_clear", "Clear")),
                                    press: to(Msg::Unbind(action).into()),
                                    off: keys.is_empty(),
                                    ..Btn::default()
                                }.html())
                            }
                        }
                    }
                }
            }
            div class="flex flex-wrap items-center gap-2 pt-2" {
                (Btn { text: &say(files, Some("#GameUI_UseDefaults"), t.s("bind_defaults", "Use defaults")), press: to(Msg::UsualKeys.into()), ..Btn::default() }.html())
            }
        }
    }

    fn control(&self, control: &'static Control, on: &On, to: To) -> Html {
        let files = on.files;
        let (label, tip) = files.zip(control.res.as_ref()).map(|(files, of)| files.of_control(of)).unwrap_or_default();
        let raw = label.as_deref().or(control.token.map(|token| token.0));
        let label = say(files, raw, t().of(&control.key, control.fallback.0));
        let tip = tip.as_deref().or(control.tooltip.map(|token| token.0));
        let tip = tip.map(|tip| say(files, Some(tip), "")).filter(|tip| !tip.is_empty());
        let id = control.id.0;
        match (control.kind, control.knob().read(on.game, on.settings)) {
            (ControlKind::Slider, Value::Number(n)) => {
                let (least, most) = control.range(on.game);
                let input = to(Msg::Set(id.to_owned(), "$value".to_owned()).into());
                html! {
                    div class="flex flex-col gap-1 py-1" title=[tip] data-key=(id) {
                        div class="flex items-baseline justify-between gap-3 text-sm" {
                            span class="min-w-0 text-app-text" { (label) }
                            span class="shrink-0 tabular-nums text-app-text-muted" { (written(control.format, n)) }
                        }
                        div data-cvar=(control.cvar) {
                            (tf2_ui::Number { label: &label, value: n, least, most, step: control.step.unwrap_or(0.01), input: &input, class: "w-full" }.slider())
                        }
                    }
                }
            }
            (ControlKind::Select, Value::Word(now)) => {
                let choices: Vec<_> = control
                    .choices
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|choice| choice.is_for(on.game))
                    .map(|choice| (choice.value.0, choice_name(choice, files)))
                    .collect();
                let choices = choices.iter().map(|(value, name)| Line {
                    label: name,
                    pick: to(Msg::Set(id.to_owned(), (*value).to_owned()).into()),
                    on: *value == now,
                    group: "",
                });
                html! {
                    div class=(ROW) title=[tip] data-key=(id) {
                        span class="min-w-0 text-sm text-app-text" { (label) }
                        div data-cvar=(control.cvar) class="min-w-36" {
                            (Select {
                                id: &["set-", id].concat(),
                                label: &label,
                                open: self.open.as_deref() == Some(id),
                                toggle: to(Msg::Open(id.to_owned()).into()),
                                close: to(Msg::Shut.into()),
                                choices: choices.collect(),
                                class: "h-8 w-full",
                                off: false,
                            }.html())
                        }
                    }
                }
            }
            (kind, value) => {
                let ticked = value == Value::On(true);
                let off = kind == ControlKind::Unavailable;
                html! {
                    div class=(ROW) title=[tip] data-key=(id) {
                        label class="flex min-w-0 items-center gap-2 text-sm text-app-text" data-cvar=(control.cvar) {
                            input type="checkbox" class="tf2hud-check" checked[ticked] disabled[off] aria-label=(label)
                                data-change=(to(Msg::On(id.to_owned(), !ticked).into()));
                            span class="min-w-0" { (label) }
                        }
                        @if off {
                            span class="text-xs text-app-text-dim" { (t().s("opt_unavailable", "Not in this game yet")) }
                        } @else { span {} }
                    }
                }
            }
        }
    }
}

const ROW: &str = "grid min-h-9 grid-cols-[minmax(0,1fr)_auto] items-center gap-3 py-0.5 pointer-coarse:min-h-11";
const HINT: &str = "text-[11px] text-app-text-dim pointer-coarse:text-xs";

/// What the options are shown for.
pub struct On<'a> {
    pub game: Game,
    pub settings: &'a Settings,
    pub files: Option<&'a Files>,
    pub full: bool,
    pub can_full: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_in_react() {
        assert_eq!([fixed(3.0, 2), fixed(0.022, 3), fixed(-0.5, 2), fixed(1.005, 2)], ["3.00", "0.022", "-0.50", "1.00"]);
        assert_eq!(
            [written(Some(Format::Percent), 0.6), written(Some(Format::Degrees), 74.6), written(Some(Format::Whole), 200.0)],
            ["60%", "75°", "200"]
        );
    }
}
