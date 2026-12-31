//! The Run box (`RunApp.tsx`): a program, a folder, a file or a web address. What was run is kept under `dunesday:run`.

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::engine::apps::{ALIASES, AppId};
use crate::engine::os::{Params, params};
use crate::engine::vfs;
use crate::ui::app::{App, At, Ctx};
use crate::ui::icons::icon;
use crate::ui::sfx::Sfx;

const HISTORY: &str = "dunesday:run";

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    Run,
    Cancel,
    Key(String),
}

pub struct Run {
    value: String,
    history: Vec<String>,
}

impl App for Run {
    type Msg = Msg;
    const KEYS: &'static [&'static str] = &[HISTORY];

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let mut history: Vec<String> = ctx.read(HISTORY).and_then(kit::json::read).unwrap_or_default();
        history.truncate(10);
        ctx.focus(".ds-run input");
        Self { value: history.first().cloned().unwrap_or_default(), history }
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Typed(value) => self.value = value,
            Msg::Cancel => ctx.close(),
            Msg::Key(_) => ctx.close(),
            Msg::Run => self.run(ctx),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t: T = at.t;
        let blurb = "Type the name of a program, folder, document, or Internet resource, and Dunesday 7 will open it for you.";
        let list = format!("ds-run-{}", at.win.id);
        html! {
            form class="ds-run" data-submit=(at.act(Msg::Run)) {
                div class="ds-run-head" { (icon("run", 32)) p { (t.s("run-blurb", blurb)) } }
                label class="ds-run-field" {
                    span { (t.s("run-open", "Open:")) }
                    input class="ds-field7" list=(list) value=(self.value) spellcheck="false" autocomplete="off"
                        data-input=(at.act(Msg::Typed("$value".into())))
                        data-listen="escape" data-keydown=(at.act(Msg::Key("$key".into())));
                    datalist id=(list) {
                        @for h in self.history.iter().map(String::as_str).chain(ALIASES.iter().map(|a| a.0)) {
                            option value=(h) {}
                        }
                    }
                }
                div class="ds-dialog-foot" {
                    button type="submit" class="ds-btn7" disabled[self.value.trim().is_empty()] { (t.s("ok", "OK")) }
                    button type="button" class="ds-btn7" data-do=(at.act(Msg::Cancel)) { (t.s("cancel", "Cancel")) }
                }
            }
        }
    }
}

impl Run {
    fn run(&mut self, ctx: &mut Ctx<Msg>) {
        let input = self.value.trim().to_owned();
        if input.is_empty() {
            return;
        }
        let lower = input.to_lowercase();
        let lower = lower.strip_suffix(".exe").unwrap_or(&lower);
        let web = ["http://", "https://", "www.", "about:"].iter().any(|start| lower.starts_with(start));
        if let Some(&(_, app)) = ALIASES.iter().find(|a| a.0 == lower) {
            ctx.open(app, Params::new());
        } else if web {
            let url = if input.starts_with("www.") { ["https://", &input].concat() } else { input.clone() };
            ctx.open(AppId::Ie, params(&[("url", &url)]));
        } else {
            let found = vfs::resolve(&ctx.desk.os.vfs, vfs::HOME, &input).and_then(|id| ctx.desk.os.vfs.get(&id));
            let Some(open) = found.map(|node| ctx.desk.open_node(node)) else {
                let text = ctx.desk.words().with(
                    "run-not-found",
                    "Windows cannot find “{{name}}”. Make sure you typed the name correctly, and then try again.",
                    &[("name", &input)],
                );
                ctx.message("error", Some(input.clone()), &text);
                return;
            };
            ctx.desktop(open);
        }
        self.history.retain(|h| *h != input);
        self.history.insert(0, input);
        self.history.truncate(10);
        ctx.store_json(HISTORY, &self.history);
        ctx.sfx(Sfx::Tick);
        ctx.close();
    }
}
