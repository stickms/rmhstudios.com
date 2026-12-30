//! The page around the canvas (`features/balatro/ui/`): the loading meter, the toolbar, the rotate hint, toasts and
//! multiplayer's chip and invite dialog. What the buttons do to the browser is `host::page`'s, told as [`Ask`].

mod view;

use kit::{Answer, Cx, Game, Html, Key, Start};
use serde::{Deserialize, Serialize};

use crate::engine::entry::{MpViewState, percent_decode, sanitize_lobby_code};
use crate::engine::pack::{MP_REJOIN_HINT_KEY, Phase};

/// How long a toast stands, and how long "Link copied" does.
const TOAST_MS: f64 = 4_000.0;
const COPIED_MS: f64 = 2_000.0;
const PULSE_MS: f64 = 60_000.0;
const RELOAD_MS: f64 = 800.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Quit,
    Fullscreen,
    Export,
    Import,
    ImportPicked,
    DismissHint,
    InviteToggle,
    InviteClose,
    Copy,
    Invite(String),
    #[serde(skip)]
    Phase(Phase, f64),
    #[serde(skip)]
    Running,
    #[serde(skip)]
    Failed(Failure),
    #[serde(skip)]
    Notice(Notice),
    #[serde(skip)]
    NoticeGone(u32),
    #[serde(skip)]
    Reload,
    #[serde(skip)]
    Fullscreened(bool),
    #[serde(skip)]
    HintGone,
    #[serde(skip)]
    Mp(MpViewState),
    #[serde(skip)]
    Copied,
    #[serde(skip)]
    CopiedOver(u32),
    #[serde(skip)]
    Pulse(u32),
    #[serde(skip)]
    Friends(Answer),
}

/// Why the game did not start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    WebGl,
    SignedOut,
    Boot,
}

/// What a toast says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Notice {
    TooLarge,
    Audio,
    ImportEmpty,
    ImportFailed,
    ImportDone,
    /// The link the clipboard would not take.
    Link(String),
}

/// What the browser is asked to do.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Start { invite: Option<String>, rejoin: bool },
    Quit,
    Fullscreen,
    Export,
    PickFile,
    Import,
    RememberHint,
    Copy(String),
    InviteOpen(bool),
    Invite(String),
    Reload,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Booting(Phase, f64),
    Running,
    Failed(Failure),
}

#[derive(Deserialize)]
pub struct Friend {
    pub user: FriendUser,
}

#[derive(Deserialize)]
pub struct FriendUser {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pulse {
    #[serde(default)]
    active_friends: Option<Vec<Friend>>,
}

#[derive(Serialize)]
struct Want {
    want: [&'static str; 1],
}

pub struct Balatro {
    pub stage: Stage,
    hint_gone: bool,
    fullscreen: bool,
    mp: MpViewState,
    /// The number of the last copy, while it is said.
    copied: Option<u32>,
    copies: u32,
    notices: Vec<(u32, Notice)>,
    next_notice: u32,
    friends: Option<Vec<Friend>>,
    /// Which opening of the dialog the friends are asked for.
    pulse: u32,
    /// What was asked of the browser, for a test.
    #[cfg(not(target_arch = "wasm32"))]
    pub asked: Vec<Ask>,
}

impl Balatro {
    fn ask(&mut self, cx: &mut Cx<Msg>, what: Ask) {
        #[cfg(target_arch = "wasm32")]
        cx.outside(move |say| crate::host::page::carry(what, say));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = cx;
            self.asked.push(what);
        }
    }

    fn friends_wanted(&mut self, cx: &mut Cx<Msg>) {
        cx.send("POST", "/api/pulse", Some(&Want { want: ["activeFriends"] }), Msg::Friends);
        cx.later(PULSE_MS, Msg::Pulse(self.pulse));
    }

    /// The invite dialog is up.
    fn inviting(&self) -> bool {
        self.stage == Stage::Running && self.mp.active && self.mp.invite_open && self.mp.code.is_some()
    }

    fn toggle_invite(&mut self, cx: &mut Cx<Msg>, open: bool) {
        // Shown at once; the session is told.
        let mut mp = self.mp.clone();
        mp.invite_open = open;
        self.update(Msg::Mp(mp), cx);
        self.ask(cx, Ask::InviteOpen(open));
    }
}

impl Game for Balatro {
    const ID: &'static str = "balatro";
    const NAME: &'static str = "Balatro";
    type Msg = Msg;

    fn cover() -> Html {
        view::cover()
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut game = Self {
            stage: Stage::Booting(Phase::Download, 0.0),
            hint_gone: false,
            fullscreen: false,
            mp: MpViewState::default(),
            copied: None,
            copies: 0,
            notices: Vec::new(),
            next_notice: 0,
            friends: None,
            pulse: 0,
            #[cfg(not(target_arch = "wasm32"))]
            asked: Vec::new(),
        };
        let invite = start
            .query("lobby")
            .and_then(|raw| percent_decode(&raw.replace('+', " ")))
            .and_then(|raw| sanitize_lobby_code(&raw).map(str::to_owned));
        let rejoin = start.read(MP_REJOIN_HINT_KEY).is_some_and(|hint| !hint.is_empty());
        game.ask(cx, Ask::Start { invite, rejoin });
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Quit => self.ask(cx, Ask::Quit),
            Msg::Fullscreen => self.ask(cx, Ask::Fullscreen),
            Msg::Export if self.stage == Stage::Running => self.ask(cx, Ask::Export),
            Msg::Import if self.stage == Stage::Running => self.ask(cx, Ask::PickFile),
            Msg::ImportPicked => self.ask(cx, Ask::Import),
            Msg::Export | Msg::Import => {}
            Msg::DismissHint => {
                self.hint_gone = true;
                self.ask(cx, Ask::RememberHint);
                cx.focus("#canvas");
            }
            Msg::HintGone => self.hint_gone = true,
            Msg::InviteToggle => {
                let open = !self.mp.invite_open;
                self.toggle_invite(cx, open);
            }
            Msg::InviteClose => self.toggle_invite(cx, false),
            Msg::Copy => {
                if let Some(code) = self.mp.code.clone() {
                    self.ask(cx, Ask::Copy(code));
                }
            }
            Msg::Invite(user) => self.ask(cx, Ask::Invite(user)),
            Msg::Phase(phase, progress) => {
                if matches!(self.stage, Stage::Booting(..)) {
                    self.stage = Stage::Booting(phase, progress);
                }
            }
            Msg::Running => self.stage = Stage::Running,
            Msg::Failed(failure) => self.stage = Stage::Failed(failure),
            Msg::Notice(notice) => {
                if notice == Notice::ImportDone {
                    cx.later(RELOAD_MS, Msg::Reload);
                }
                self.next_notice += 1;
                cx.later(TOAST_MS, Msg::NoticeGone(self.next_notice));
                self.notices.push((self.next_notice, notice));
            }
            Msg::NoticeGone(id) => self.notices.retain(|(at, _)| *at != id),
            Msg::Reload => self.ask(cx, Ask::Reload),
            Msg::Fullscreened(on) => self.fullscreen = on,
            Msg::Mp(mp) => {
                let was = self.inviting();
                if mp.code != self.mp.code {
                    self.copied = None;
                }
                self.mp = mp;
                if self.inviting() != was {
                    self.pulse += 1;
                    if !was {
                        self.friends_wanted(cx);
                    }
                }
            }
            Msg::Copied => {
                self.copies += 1;
                self.copied = Some(self.copies);
                cx.later(COPIED_MS, Msg::CopiedOver(self.copies));
            }
            Msg::CopiedOver(copy) => {
                if self.copied == Some(copy) {
                    self.copied = None;
                }
            }
            Msg::Pulse(pulse) => {
                if pulse == self.pulse && self.inviting() {
                    self.friends_wanted(cx);
                }
            }
            // A throttled answer has no section: what was known stays.
            Msg::Friends(answer) => {
                if let Some(friends) = answer.found::<Pulse>().and_then(|p| p.active_friends) {
                    self.friends = Some(friends);
                }
            }
        }
    }

    fn view(&self) -> Html {
        view::page(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape" && self.inviting()).then_some(Msg::InviteClose)
    }
}
