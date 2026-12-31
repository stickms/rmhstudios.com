//! `/rmhmusic/friends`: `social/FriendsPage.tsx` and `SharedLinks.tsx`.

use kit::{Answer, Cx, Html, Key, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::line::SOCIAL;
use super::parts::{TEXT_BUTTON, avatar, dialog, switch};
use super::text::{
    friend_daily_line, friend_song_line, friend_units_line, learner_name, share_expiry_line, share_link_label,
};
use crate::engine::sprint::social::{Friend, Friends as List, Share, Shares, Social, SocialBody, SongMode};
use crate::ui::shell::{PRIMARY, Page, SECONDARY, page, t};
use crate::ui::{Msg as App, Screen, Shared};

const FRIENDS: &str = "/api/rmhmusic/friends?limit=100";
const SHARES: &str = "/api/rmhmusic/share";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Switch {
    Board,
    Friends,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Social(Answer),
    #[serde(skip)]
    Friends(u32, Answer),
    #[serde(skip)]
    Shares(Answer),
    #[serde(skip)]
    Saved(Answer),
    #[serde(skip)]
    Stopped(Answer),
    Flip(Switch, bool),
    ReloadFriends,
    ReloadShares,
    Stop(String),
    AskStopAll,
    StopAll,
    Cancel,
}

fn app(msg: Msg) -> App {
    App::Friends(msg)
}

/// One read: nothing yet, failed, or what came.
#[derive(Default)]
enum Read<T> {
    #[default]
    Waiting,
    Failed,
    Got(T),
}

impl<T> Read<T> {
    /// A failed re-read keeps what is shown.
    fn take(&mut self, answer: Option<T>) {
        match answer {
            Some(got) => *self = Read::Got(got),
            None => {
                if !matches!(self, Read::Got(_)) {
                    *self = Read::Failed;
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Friends {
    social: Option<Social>,
    friends: Read<List>,
    /// Which answer of friends this is: rows are keyed by it.
    fetch: u32,
    shares: Read<Shares>,
    /// Saves in the order they were tapped; the first is under way.
    queue: Vec<(Switch, bool)>,
    failed: bool,
    /// The link being stopped, or "all".
    stopping: Option<String>,
    stop_failed: bool,
    confirming: bool,
}

impl Friends {
    fn read_friends(&mut self, cx: &mut Cx<App>) {
        self.fetch += 1;
        let fetch = self.fetch;
        cx.get(FRIENDS, move |answer| app(Msg::Friends(fetch, answer)));
    }

    fn read_shares(cx: &mut Cx<App>) {
        cx.get(SHARES, |answer| app(Msg::Shares(answer)));
    }

    fn set(&mut self, key: Switch, on: bool) {
        let social = self.social.get_or_insert_default();
        match key {
            Switch::Board => social.board = on,
            Switch::Friends => social.friends = on,
        }
    }

    fn send_next(&self, cx: &mut Cx<App>) {
        let Some(&(key, on)) = self.queue.first() else { return };
        let body = match key {
            Switch::Board => SocialBody { board: Some(on), friends: None },
            Switch::Friends => SocialBody { board: None, friends: Some(on) },
        };
        cx.send("PUT", SOCIAL, Some(&body), |answer| app(Msg::Saved(answer)));
    }

    fn stop(&mut self, path: String, id: String, cx: &mut Cx<App>) {
        if self.stopping.is_some() {
            return;
        }
        self.stopping = Some(id);
        self.stop_failed = false;
        cx.send("DELETE", &path, None::<&()>, |answer| app(Msg::Stopped(answer)));
    }

    fn switch_row(&self, id: &str, help_id: &str, label: &str, help: &str, key: Switch, checked: bool) -> Html {
        let pending = self.queue.iter().any(|(k, _)| *k == key);
        html! {
            div class="flex min-h-16 items-center justify-between gap-4 px-4 py-3" {
                div class="min-w-0" {
                    label for=(id) class="text-sm leading-5 font-medium text-app-text" { (label) }
                    p id=(help_id) class="text-sm leading-5 text-app-text-muted" { (help) }
                }
                (switch(id, checked, self.social.is_none() || pending, help_id, &app(Msg::Flip(key, !checked))))
            }
        }
    }

    fn row(&self, friend: &Friend, i: usize) -> Html {
        let t = t();
        let name = learner_name(friend.user.name.as_deref());
        html! {
            li data-key={ (self.fetch) ":" (i) } class="flex gap-3 px-4 py-3" {
                (avatar(friend.user.image.as_deref(), 40))
                div class="min-w-0 flex-1" {
                    p class="truncate text-base leading-6 text-app-text" { (name) }
                    p class="text-sm leading-5 text-app-text-muted" { (friend_daily_line(friend.daily)) }
                    p class="text-sm leading-5 text-app-text-muted" { (friend_units_line(&friend.units)) }
                    @if !friend.songs.is_empty() {
                        details class="group" {
                            summary class={ (TEXT_BUTTON) " cursor-pointer" } {
                                (t.count("friends-song-bests", "{{count}} song best", "{{count}} song bests", friend.songs.len() as i64))
                            }
                            ul class="divide-y divide-app-border" {
                                @for song in &friend.songs {
                                    li data-key={ (song.song_id) ":" (if song.mode == SongMode::Play { "play" } else { "wait" }) }
                                        class="py-2 text-sm leading-5 text-app-text" {
                                        (friend_song_line(song))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn friends_section(&self) -> Html {
        let t = t();
        html! {
            section class="space-y-2" aria-labelledby="rmm-friends-heading" {
                h2 id="rmm-friends-heading" class="rmm-display text-2xl leading-8 text-app-text" { (t.s("friends-heading", "Friends")) }
                @match &self.friends {
                    Read::Waiting => {
                        div data-key="loading" {
                            p role="status" class="sr-only" { (t.s("friends-loading", "Loading your friends…")) }
                            ul aria-hidden="true" class="rmm-sheet divide-y divide-app-border" {
                                @for _ in 0..3 {
                                    li class="flex gap-3 px-4 py-3" {
                                        span class="h-10 w-10 shrink-0 rounded-full bg-app-surface-hover" {}
                                        span class="flex-1 space-y-1" {
                                            span class="block h-6 py-1" { span class="block h-4 w-32 rounded-app-sm bg-app-surface-hover" {} }
                                            span class="block h-5 py-0.5" { span class="block h-4 w-48 max-w-full rounded-app-sm bg-app-surface-hover" {} }
                                            span class="block h-5 py-0.5" { span class="block h-4 w-40 max-w-full rounded-app-sm bg-app-surface-hover" {} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Read::Failed => {
                        div class="rmm-sheet space-y-2 p-4" data-key="failed" {
                            p class="text-app-text" { (t.s("friends-failed", "Couldn't load your friends.")) }
                            button type="button" data-do=(act(&app(Msg::ReloadFriends))) class=(TEXT_BUTTON) { (t.s("retry", "Try again")) }
                        }
                    }
                    Read::Got(list) => {
                        @if !list.opted_in {
                            p class="rmm-sheet p-4 text-base leading-6 text-app-text-muted" data-key="off" {
                                (t.s("friends-off", "You see friends who share their progress while you share yours."))
                            }
                        } @else if list.friends.is_empty() {
                            p class="rmm-sheet p-4 text-base leading-6 text-app-text-muted" data-key="empty" {
                                (t.s("friends-empty", "None of your friends share their progress yet. Friends are people you follow who follow you back."))
                            }
                        } @else {
                            ul class="rmm-sheet divide-y divide-app-border" data-key="list" {
                                @for (i, friend) in list.friends.iter().enumerate() {
                                    (self.row(friend, i))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn link(&self, share: &Share) -> Html {
        let t = t();
        let id = format!("rmm-share-{}", share.id);
        let named = if share.show_name {
            t.s("shares-with-name", "With your name")
        } else {
            t.s("shares-without-name", "Without your name")
        };
        html! {
            li data-key=(share.id) class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-3" {
                div class="min-w-0" {
                    a id=(id) href=(share.path) class="text-base leading-6 text-app-text underline decoration-1 underline-offset-4" {
                        (share_link_label(&share.payload))
                    }
                    p class="text-sm leading-5 text-app-text-muted" { (named) " · " (share_expiry_line(&share.expires_at)) }
                }
                button type="button" disabled[self.stopping.is_some()] aria-describedby=(id)
                    data-do=(act(&app(Msg::Stop(share.id.clone())))) class=(TEXT_BUTTON) {
                    (t.s("shares-stop", "Stop sharing"))
                }
            }
        }
    }

    fn links_section(&self) -> Html {
        let t = t();
        html! {
            section class="space-y-2" aria-labelledby="rmm-shared-links" {
                h2 id="rmm-shared-links" class="rmm-display text-2xl leading-8 text-app-text" { (t.s("shares-heading", "Shared links")) }
                p class="text-sm leading-5 text-app-text-muted" {
                    (t.s("shares-about", "Anyone with one of these links can see that result until it stops working. The switches above do not stop them; Stop sharing does."))
                }
                @match &self.shares {
                    Read::Waiting => {
                        p role="status" class="rmm-sheet p-4 text-base leading-6 text-app-text-muted" { (t.s("shares-loading", "Loading your links…")) }
                    }
                    Read::Failed => {
                        div class="rmm-sheet space-y-2 p-4" {
                            p class="text-app-text" { (t.s("shares-failed", "Couldn't load your links.")) }
                            button type="button" data-do=(act(&app(Msg::ReloadShares))) class=(TEXT_BUTTON) { (t.s("retry", "Try again")) }
                        }
                    }
                    Read::Got(got) => {
                        @if got.shares.is_empty() {
                            p class="rmm-sheet p-4 text-base leading-6 text-app-text-muted" {
                                (t.s("shares-empty", "You are not sharing any results. Share one from a Daily result or a song best."))
                            }
                        } @else {
                            ul class="rmm-sheet divide-y divide-app-border" {
                                @for share in &got.shares {
                                    (self.link(share))
                                }
                            }
                            button type="button" disabled[self.stopping.is_some()] data-do=(act(&app(Msg::AskStopAll))) class=(TEXT_BUTTON) {
                                (t.s("shares-stop-all", "Stop sharing all"))
                            }
                        }
                    }
                }
                @if self.stop_failed {
                    p role="status" class="text-sm leading-5 text-app-danger" { (t.s("shares-stop-failed", "Couldn't stop sharing. Try again.")) }
                }
            }
        }
    }

    fn confirm() -> Html {
        let t = t();
        let ui = use_t("c-ui");
        let body = html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="rmm-confirm-title" class="rmm-display text-2xl leading-8 text-app-text" {
                    (t.s("shares-stop-all-confirm-title", "Stop sharing all your links?"))
                }
                p id="rmm-confirm-about" class="text-sm text-app-text-muted" {
                    (t.s("shares-stop-all-confirm-body", "Every link above stops working at once. You can share a result again later."))
                }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                button type="button" data-do=(act(&app(Msg::Cancel))) class=(SECONDARY) { (ui.s("cancel", "Cancel")) }
                button type="button" data-do=(act(&app(Msg::StopAll))) class=(PRIMARY) { (t.s("shares-stop-all", "Stop sharing all")) }
            }
        };
        dialog("rmm-confirm-title", Some("rmm-confirm-about"), "confirm", &app(Msg::Cancel), body)
    }
}

impl Screen for Friends {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        cx.get(SOCIAL, |answer| app(Msg::Social(answer)));
        self.read_friends(cx);
        Self::read_shares(cx);
    }

    fn update(&mut self, msg: App, _shared: &mut Shared, cx: &mut Cx<App>) {
        let App::Friends(msg) = msg else { return };
        match msg {
            Msg::Social(answer) => self.social = answer.found::<Social>().or(self.social),
            Msg::Friends(fetch, answer) => {
                if fetch == self.fetch {
                    self.friends.take(answer.found::<List>());
                }
            }
            Msg::Shares(answer) => self.shares.take(answer.found::<Shares>()),
            Msg::Flip(key, on) => {
                if self.social.is_none() || self.queue.iter().any(|(k, _)| *k == key) {
                    return;
                }
                self.failed = false;
                self.set(key, on);
                self.queue.push((key, on));
                if self.queue.len() == 1 {
                    self.send_next(cx);
                }
            }
            Msg::Saved(answer) => {
                if self.queue.is_empty() {
                    return;
                }
                let (key, on) = self.queue.remove(0);
                match answer.found::<Social>() {
                    Some(next) => {
                        self.social = Some(next);
                        // The viewer's own friends switch decides whether they see friends at all.
                        self.read_friends(cx);
                    }
                    None => {
                        self.set(key, !on);
                        self.failed = true;
                    }
                }
                self.send_next(cx);
            }
            Msg::ReloadFriends => {
                self.friends = Read::Waiting;
                self.read_friends(cx);
            }
            Msg::ReloadShares => {
                self.shares = Read::Waiting;
                Self::read_shares(cx);
            }
            Msg::Stop(id) => self.stop([SHARES, "/", &id].concat(), id, cx),
            Msg::AskStopAll => self.confirming = true,
            Msg::Cancel => self.confirming = false,
            Msg::StopAll => {
                if self.confirming {
                    self.confirming = false;
                    self.stop(SHARES.to_owned(), "all".to_owned(), cx);
                }
            }
            Msg::Stopped(answer) => {
                self.stopping = None;
                if answer.ok() {
                    Self::read_shares(cx);
                } else {
                    self.stop_failed = true;
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        (key.dialog && key.key == "Escape" && self.confirming).then(|| app(Msg::Cancel))
    }

    fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let value = self.social.unwrap_or_default();
        let body = html! {
            p class="text-base leading-6 text-app-text-muted" {
                (t.s("friends-about", "Friends are people you follow who follow you back. Nothing here is shown to anyone until you turn it on."))
            }
            section class="rmm-sheet divide-y divide-app-border" {
                (self.switch_row("rmm-board-switch", "rmm-board-help",
                    t.s("social-board-label", "Show my Daily challenge scores on the board"),
                    t.s("social-board-help", "Signed-in learners see your name, picture and score. Off hides every day at once."),
                    Switch::Board, value.board))
                (self.switch_row("rmm-friends-switch", "rmm-friends-help",
                    t.s("social-friends-label", "Share my progress with friends"),
                    t.s("social-friends-help", "Friends see your Daily challenge streak, finished units and song bests, and your Daily scores on the board's Friends tab. You see theirs while this is on. Friends stop seeing yours within a minute of turning it off."),
                    Switch::Friends, value.friends))
                @if self.failed {
                    p role="status" class="px-4 py-3 text-sm leading-5 text-app-danger" { (t.s("board-switch-failed", "Couldn't save. Try again.")) }
                }
            }
            (self.friends_section())
            (self.links_section())
            @if self.confirming {
                (Self::confirm())
            }
        };
        let busy = matches!(self.friends, Read::Waiting);
        page(shared, Page { busy, ..Page::titled(t.s("friends-title", "Friends and sharing")) }, body)
    }
}
