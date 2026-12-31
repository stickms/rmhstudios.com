//! The Windows 7 popup menu (`os/Menu.tsx`): right-click menus and the power and Ease of Access menus.

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::icons::icon;
use super::msg::{Menu, Msg, Pref};
use super::titles::app_title;
use crate::engine::apps::AppId;
use crate::engine::vfs::{self, RECYCLE};

#[derive(Default)]
pub struct Item {
    pub label: String,
    /// The message, as `kit::act` writes it. Empty: a separator.
    pub then: String,
    pub disabled: bool,
    pub checked: Option<bool>,
    pub bold: bool,
    pub icon: Option<&'static str>,
    pub hint: String,
}

impl Item {
    pub fn new(label: &str, then: &Msg) -> Self {
        Self { label: label.to_owned(), then: kit::act(then), ..Self::default() }
    }
    pub fn separator() -> Self {
        Self::default()
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn off(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }
}

/// A menu that is open, at a point of the window.
pub struct Popup {
    pub x: f64,
    pub y: f64,
    /// Opens upward from the point.
    pub above: bool,
    pub label: String,
    pub items: Vec<Item>,
    /// The item the keyboard is on.
    pub at: usize,
}

impl Popup {
    pub fn new(desk: &Desk, menu: &Menu, x: f64, y: f64, above: bool, selected: &[String]) -> Self {
        let (label, items) = items(desk, menu, selected);
        let at = items.iter().position(|i| !i.then.is_empty() && !i.disabled).unwrap_or(0);
        Self { x, y, above, label, items, at }
    }

    /// Up, down, Home and End go over what can be chosen.
    pub fn step(&mut self, key: &str) {
        let all: Vec<usize> =
            (0..self.items.len()).filter(|&i| !self.items[i].then.is_empty() && !self.items[i].disabled).collect();
        let Some(here) = all.iter().position(|&i| i == self.at) else { return };
        let to = match key {
            "arrowdown" => (here + 1) % all.len(),
            "arrowup" => (here + all.len() - 1) % all.len(),
            "home" => 0,
            "end" => all.len() - 1,
            _ => return,
        };
        self.at = all[to];
    }

    pub fn view(&self, desk: &Desk) -> Html {
        // Sized by guess, to stay inside the window.
        let seps = self.items.iter().filter(|i| i.then.is_empty()).count();
        let tall = (self.items.len() - seps) as f64 * 23.0 + seps as f64 * 7.0 + 6.0;
        let mut left = self.x;
        let mut top = if self.above { self.y - tall } else { self.y };
        if left + 220.0 > desk.width - 4.0 {
            left = (desk.width - 224.0).max(4.0);
        }
        if top + tall > desk.height - 4.0 {
            top = self.y - tall;
        }
        let style = format!("left:{}px;top:{}px", kit::js::short(left), kit::js::short(top.max(4.0)));
        html! {
            div class="ds ds-menu7" data-key="menu" role="menu" aria-label=(self.label) style=(style)
                data-down=(kit::act(&Msg::Noop)) data-listen="escape arrowup arrowdown home end tab"
                data-keydown=(kit::act(&Msg::MenuKey("$key".into()))) {
                @for (i, item) in self.items.iter().enumerate() {
                    @if item.then.is_empty() {
                        div role="separator" class="ds-menu7-sep" {}
                    } @else {
                        button type="button" role=(if item.checked.is_some() { "menuitemcheckbox" } else { "menuitem" })
                            aria-checked=[item.checked.map(|c| if c { "true" } else { "false" })]
                            aria-disabled=[item.disabled.then_some("true")]
                            tabindex=(if i == self.at { "0" } else { "-1" })
                            class={ (if item.bold { "ds-menu7-item ds-menu7-item--bold" } else { "ds-menu7-item" }) }
                            data-do=(kit::act(&Msg::Pick(i))) {
                            span class="ds-menu7-icon" aria-hidden="true" {
                                @if item.checked == Some(true) { "✓" } @else if let Some(name) = item.icon {
                                    (icon(name, 16))
                                }
                            }
                            span class="ds-menu7-label" { (item.label) }
                            @if !item.hint.is_empty() { span class="ds-menu7-hint" { (item.hint) } }
                        }
                    }
                }
            }
        }
    }
}

fn items(desk: &Desk, menu: &Menu, selected: &[String]) -> (String, Vec<Item>) {
    use super::msg::End;
    let t = desk.words();
    let prefs = &desk.os.prefs;
    let set = |label: &str, pref: Pref| Item::new(label, &Msg::Set(pref));
    let context = || t.s("ctx-menu", "Context menu").to_owned();
    match menu {
        Menu::App { label, items } => {
            let items = items.iter().map(|e| Item {
                label: e.label.clone(),
                then: e.then.clone(),
                disabled: e.off,
                checked: e.checked,
                bold: e.bold,
                icon: None,
                hint: e.hint.clone(),
            });
            (label.clone(), items.collect())
        }
        Menu::Desk(None) => {
            let size = |key, english, size: &str| {
                set(t.s(key, english), Pref::IconSize(size.to_owned())).checked(prefs.icon_size == size)
            };
            let items = vec![
                size("view-large", "Large icons", "large"),
                size("view-medium", "Medium icons", "medium"),
                size("view-small", "Small icons", "small"),
                Item::separator(),
                set(t.s("auto-arrange", "Auto arrange icons"), Pref::AutoArrange).checked(prefs.auto_arrange),
                set(t.s("show-gadgets", "Show desktop gadgets"), Pref::Gadgets).checked(prefs.show_gadgets),
                set(t.s("sort-name", "Sort by name"), Pref::SortByName),
                Item::new(t.s("refresh", "Refresh"), &Msg::Outside),
                Item::separator(),
                set(t.s("paste", "Paste"), Pref::Paste).off(desk.os.clipboard.is_none()),
                Item::separator(),
                set(t.s("new-folder", "New folder"), Pref::NewFolder),
                set(t.s("new-txt-menu", "New text document"), Pref::NewText),
                Item::separator(),
                Item::new(t.s("personalize", "Personalize"), &Msg::Open(AppId::Personalize, Default::default(), None)),
            ];
            (context(), items)
        }
        Menu::Desk(Some(id)) => {
            let mut items = vec![Item::new(t.s("ctx-open", "Open"), &Msg::IconOpen(id.clone())).bold()];
            let system = id == vfs::ROOT || id == RECYCLE;
            if id == RECYCLE {
                let params = crate::engine::os::params(&[("path", RECYCLE), ("empty", "1")]);
                let empty = vfs::children(&desk.os.vfs, RECYCLE).is_empty();
                let open = Msg::Open(AppId::Explorer, params, None);
                items.push(Item::new(t.s("empty-bin", "Empty Recycle Bin"), &open).off(empty));
            }
            if !system {
                let all = if selected.contains(id) { selected.join("\n") } else { id.clone() };
                items.extend([
                    Item::separator(),
                    set(t.s("ctx-cut", "Cut"), Pref::Cut(all.clone())),
                    set(t.s("ctx-copy", "Copy"), Pref::Copy(all.clone())),
                    Item::separator(),
                    set(t.s("ctx-delete", "Delete"), Pref::Delete(all)),
                    set(t.s("ctx-rename", "Rename"), Pref::Rename(id.clone())),
                ]);
            }
            items.push(Item::separator());
            items.push(set(t.s("ctx-properties", "Properties"), Pref::Properties(id.clone())));
            (context(), items)
        }
        Menu::Jump(app) => {
            let name = app_title(t, *app);
            let wins: Vec<_> = desk.os.windows.iter().filter(|w| w.app == *app).collect();
            let mut items: Vec<Item> = wins
                .iter()
                .map(|w| {
                    let mut item = Item::new(w.title.as_deref().unwrap_or(name), &Msg::Focus(w.id));
                    (item.icon, item.bold) = (Some(app.def().icon), desk.os.active == Some(w.id));
                    item
                })
                .collect();
            if !items.is_empty() {
                items.push(Item::separator());
            }
            let mut fresh = Item::new(name, &Msg::Open(*app, Default::default(), None));
            fresh.icon = Some(app.def().icon);
            items.push(fresh);
            if !wins.is_empty() {
                let label = if wins.len() > 1 {
                    t.s("close-all-windows", "Close all windows")
                } else {
                    t.s("close-window", "Close window")
                };
                items.push(Item::new(label, &Msg::CloseAll(*app)));
            }
            (name.to_owned(), items)
        }
        Menu::Ease => {
            let items = vec![
                set(t.s("ease-text", "Make text larger"), Pref::TextLarger).checked(prefs.text_scale > 1.0),
                set(t.s("ease-contrast", "High contrast"), Pref::Contrast).checked(prefs.high_contrast),
                Item::new(t.s("ease-sounds", "Play sounds"), &Msg::Mute).checked(!desk.muted),
            ];
            (t.s("logon-ease", "Ease of Access").to_owned(), items)
        }
        Menu::Power => {
            let items = vec![
                Item::new(t.s("power-restart", "Restart"), &Msg::Leave(End::Restart)),
                Item::new(t.s("power-shutdown", "Shut down"), &Msg::Leave(End::Shutdown)).bold(),
            ];
            (t.s("power-options", "Shut down options").to_owned(), items)
        }
        Menu::Leave => {
            let items = vec![
                Item::new(t.s("power-switch", "Switch user"), &Msg::Lock),
                Item::new(t.s("power-logoff", "Log off"), &Msg::Leave(End::Logoff)),
                Item::new(t.s("power-lock", "Lock"), &Msg::Lock),
                Item::separator(),
                Item::new(t.s("power-restart", "Restart"), &Msg::Leave(End::Restart)),
            ];
            (t.s("power-options", "Shut down options").to_owned(), items)
        }
    }
}
