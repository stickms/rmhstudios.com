//! Commands, pages and files by name (`CommandPalette.tsx`).

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::pages::PAGES;
use tf2_hud::view::Tab;
use tf2_ui::{FIELD, Modal, t};

use crate::core::Core;
use crate::{Msg as All, Over};

const MOST: usize = 80;
const MOST_FILES: usize = 40;

#[derive(Default)]
pub struct Palette {
    typed: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Switch {
    Hidden,
    Bounds,
    Minmode,
    Play,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    /// Enter in the field: the first of the list.
    First,
    Page(String),
    File(String),
    Switch(Switch),
}

struct Line {
    label: String,
    hint: &'static str,
    press: String,
}

fn on(msg: Msg) -> String {
    act(&All::Palette(msg))
}

impl Palette {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Typed(text) => self.typed = text,
            Msg::First => {
                if let Some(first) = self.lines(core).into_iter().next().and_then(|line| kit::json::read(&line.press)) {
                    cx.later(0.0, first);
                }
            }
            Msg::Page(page) => core.show_page(&page),
            Msg::File(path) => {
                core.open(cx, &path);
                core.prefer(cx, |prefs| (prefs.right_tab, prefs.right_open) = (Tab::Code, true));
            }
            Msg::Switch(Switch::Hidden) => core.view.show_hidden = !core.view.show_hidden,
            Msg::Switch(Switch::Bounds) => core.view.show_bounds = !core.view.show_bounds,
            Msg::Switch(Switch::Minmode) => core.view.minmode = !core.view.minmode,
            Msg::Switch(Switch::Play) => core.play(!core.view.play),
        }
    }

    fn lines(&self, core: &Core) -> Vec<Line> {
        let t = t();
        let typed = self.typed.trim().to_lowercase();
        let commands = [
            (t.s("download-hud", "Download HUD"), "Ctrl+Shift+E", act(&All::Over(Over::Export))),
            (t.s("save-share", "Save & share"), "Ctrl+S", act(&All::Over(Over::Save))),
            (t.s("undo", "Undo"), "Ctrl+Z", act(&All::Undo)),
            (t.s("redo", "Redo"), "Ctrl+Shift+Z", act(&All::Redo)),
            (t.s("toggle-hidden", "Toggle hidden panels"), "", on(Msg::Switch(Switch::Hidden))),
            (t.s("toggle-bounds", "Toggle panel bounds"), "", on(Msg::Switch(Switch::Bounds))),
            (t.s("toggle-minmode", "Toggle minmode"), "", on(Msg::Switch(Switch::Minmode))),
            (t.s("revert-all-changes", "Revert all changes"), "", act(&All::Over(Over::Revert))),
            (t.s("toggle-play", "Toggle Play mode"), "", on(Msg::Switch(Switch::Play))),
            (t.s("show-blocks", "Show blocks"), "", act(&All::Tab(Tab::Blocks))),
            (t.s("show-history", "Show edit history"), "", act(&All::Tab(Tab::History))),
            (t.s("shortcuts", "Keyboard shortcuts"), "?", act(&All::Over(Over::Shortcuts))),
            (t.s("show-changes", "Show changed files"), "", act(&All::Tab(Tab::Diff))),
            (t.s("show-problems", "Show problems"), "", act(&All::Tab(Tab::Problems))),
        ];
        let commands = commands.into_iter().map(|(label, hint, press)| Line { label: label.to_owned(), hint, press });
        let pages = PAGES.pages.iter().map(|page| Line {
            label: t.with("go-page", "Preview: {{page}}", &[("page", &page.label)]).into_owned(),
            hint: page.group.0,
            press: on(Msg::Page(page.id.0.to_owned())),
        });
        let fits = |text: &str| text.to_lowercase().contains(&typed);
        let mut all: Vec<Line> = commands.chain(pages).filter(|line| fits(&line.label) || fits(line.hint)).collect();
        if typed.chars().count() >= 2 {
            let paths = core.paths();
            all.extend(paths.iter().filter(|path| fits(path)).take(MOST_FILES).map(|path| Line {
                label: t.with("open-file", "Open: {{file}}", &[("file", path)]).into_owned(),
                hint: "",
                press: on(Msg::File(path.to_string())),
            }));
        }
        all.truncate(MOST);
        all
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let hint = t.s("palette-ph", "Type a command, page or file name");
        let lines = self.lines(core);
        Modal { title: t.s("command-palette", "Command palette"), close: &act(&All::Away), ..Modal::default() }.html(
            html! {
                div data-menu {
                    input autofocus value=(self.typed) placeholder=(hint) aria-label=(hint) data-input=(r#"{"Palette":{"Typed":"$value"}}"#) data-enter=(on(Msg::First))
                        class={ (FIELD) "h-10 w-full text-sm" };
                    div role="listbox" aria-label=(t.s("command-palette", "Command palette")) class="mt-2 max-h-72 overflow-y-auto" {
                        @for line in &lines {
                            button type="button" role="option" aria-selected="false" tabindex="-1" data-do=(line.press) data-key=(line.press)
                                class="flex w-full items-center justify-between gap-3 rounded-app-sm px-2 py-1.5 text-start text-sm text-app-text-muted hover:bg-app-accent-dim hover:text-app-text focus-visible:bg-app-accent-dim focus-visible:text-app-text pointer-coarse:min-h-11" {
                                span class="truncate" { (line.label) }
                                @if !line.hint.is_empty() { span class="shrink-0 text-[11px] text-app-text-dim" { (line.hint) } }
                            }
                        }
                        @if lines.is_empty() { p class="px-2 py-6 text-center text-xs text-app-text-dim" { (t.s("no-results", "Nothing matches.")) } }
                    }
                }
            },
            None,
        )
    }
}
