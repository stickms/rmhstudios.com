//! `/controller/<code>`: the phone as a game's controller (`ControllerPad`, `lib/controller/client.ts`), on the site's hub.

use kit::json;
use kit::{Cx, Html, Live, html, use_t};
use serde::{Deserialize, Serialize};

use crate::app::Msg;

#[derive(Serialize, Deserialize)]
pub enum PadMsg {
    /// A button goes down or comes up.
    Press(String, bool),
    #[serde(skip)]
    Hub(Live),
}

#[derive(Default, PartialEq)]
enum Status {
    #[default]
    Connecting,
    Ready,
    NotFound,
    Full,
    Closed,
}

#[derive(Default)]
pub struct Pad {
    code: String,
    status: Status,
    slot: i64,
}

impl Pad {
    pub fn open(&mut self, code: String, cx: &mut Cx<Msg>) {
        self.code = code.to_uppercase();
        cx.join("/socket/", |live| Msg::Pad(PadMsg::Hub(live)));
    }

    pub fn update(&mut self, msg: PadMsg, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        struct Join<'a> {
            code: &'a str,
        }
        #[derive(Serialize)]
        struct Input<'a> {
            b: &'a str,
            down: bool,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Said {
            slot: i64,
            code: String,
        }
        match msg {
            PadMsg::Press(b, down) => {
                if self.status == Status::Ready {
                    cx.emit("controller:input", &Input { b: &b, down });
                    if down {
                        cx.vibrate(8);
                    }
                }
            }
            PadMsg::Hub(Live::Connected { .. }) => cx.emit("controller:join", &Join { code: &self.code }),
            PadMsg::Hub(Live::Lost) => self.status = Status::Connecting,
            PadMsg::Hub(Live::Event(name, data)) => {
                let said: Said = json::read(&data).unwrap_or_default();
                match name.as_str() {
                    "controller:joined" => (self.status, self.slot) = (Status::Ready, said.slot),
                    "controller:error" => {
                        self.status = if said.code == "FULL" { Status::Full } else { Status::NotFound };
                    }
                    "controller:closed" => self.status = Status::Closed,
                    _ => {}
                }
            }
        }
    }

    pub fn view(&self) -> Html {
        let t = use_t("f-party");
        if self.status != Status::Ready {
            let said = match self.status {
                Status::Connecting | Status::Ready => t.s("pad-connecting", "Connecting to the screen..."),
                Status::Full => t.s("pad-full", "This game already has four controllers."),
                Status::Closed => t.s("pad-closed", "The screen closed the session."),
                Status::NotFound => t.s("pad-notfound", "That code is not active. Scan the QR on the screen again."),
            };
            return html! {
                main class="flex min-h-dvh items-center justify-center bg-site-bg ps-[calc(1.5rem+var(--safe-left))] pe-[calc(1.5rem+var(--safe-right))] py-6 text-center text-site-text" {
                    p role="status" { (said) }
                }
            };
        }
        let key = "flex select-none items-center justify-center text-site-text active:bg-site-accent active:text-site-accent-fg border border-site-border";
        let button = |b: &str, label: &str, face: &str, class: &str| {
            html! {
                button type="button" aria-label=(label) class={ (key) " " (class) }
                    data-down=(kit::act(&Msg::Pad(PadMsg::Press(b.into(), true))))
                    data-release=(kit::act(&Msg::Pad(PadMsg::Press(b.into(), false)))) { (face) }
            }
        };
        html! {
            // The page's directions are the game's, so it is not mirrored.
            main dir="ltr" class="relative flex min-h-dvh touch-none select-none items-center justify-between gap-6 bg-site-bg pt-[calc(1.5rem+var(--safe-top))] pr-[calc(1.5rem+var(--safe-right))] pb-[calc(1.5rem+var(--safe-bottom))] pl-[calc(1.5rem+var(--safe-left))] text-site-text" {
                p class="absolute left-[calc(0.75rem+var(--safe-left))] top-[calc(0.5rem+var(--safe-top))] text-xs text-site-text-muted" {
                    (t.with("pad-player", "Player {{n}}", &[("n", &(self.slot + 1))]))
                }
                div class="grid grid-cols-3 grid-rows-3 gap-2 touch-none" {
                    span {}
                    (button("up", t.s("pad-up", "Up"), "▲", "h-20 w-20 rounded-site"))
                    span {}
                    (button("left", t.s("pad-left", "Left"), "◀", "h-20 w-20 rounded-site"))
                    span {}
                    (button("right", t.s("pad-right", "Right"), "▶", "h-20 w-20 rounded-site"))
                    span {}
                    (button("down", t.s("pad-down", "Down"), "▼", "h-20 w-20 rounded-site"))
                    span {}
                }
                div class="flex items-end gap-4" {
                    (button("b", t.s("pad-b", "Button B"), "B", "mb-10 h-24 w-24 rounded-full text-xl font-bold"))
                    (button("a", t.s("pad-a", "Button A"), "A", "h-24 w-24 rounded-full text-xl font-bold"))
                }
            }
        }
    }
}
