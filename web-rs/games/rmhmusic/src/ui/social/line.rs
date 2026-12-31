//! `social/DailyBoardLine.tsx`: once the scored Daily run is saved, where it stands on the board.

use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::parts::TEXT_BUTTON;
use super::share::{self, Share, Target};
use super::text::board_status_sentence;
use crate::engine::sprint::social::{BoardMe, Payload, Social, SocialBody};
use crate::ui::Msg as App;
use crate::ui::shell::t;

pub const SOCIAL: &str = "/api/rmhmusic/social";

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Show,
    #[serde(skip)]
    Saved(Answer),
    Share(share::Msg),
}

pub struct BoardLine {
    pub date: String,
    me: BoardMe,
    busy: bool,
    failed: bool,
    share: Option<Share>,
}

impl BoardLine {
    /// `initial` is the daily save's `board` field; `preview` the saved run's lines.
    pub fn new(date: String, initial: BoardMe, preview: Option<Payload>) -> Self {
        let share = preview.map(|preview| Share::new(Target::Daily { date: date.clone() }, preview));
        Self { date, me: initial, busy: false, failed: false, share }
    }

    pub fn dialog_open(&self) -> bool {
        self.share.as_ref().is_some_and(Share::is_open)
    }

    pub fn update(&mut self, msg: Msg, cx: &mut Cx<App>, wrap: fn(Msg) -> App, share: fn(share::Msg) -> App) {
        match msg {
            Msg::Show => {
                if self.busy {
                    return;
                }
                self.busy = true;
                self.failed = false;
                let body = SocialBody { board: Some(true), friends: None };
                cx.send("PUT", SOCIAL, Some(&body), move |answer| wrap(Msg::Saved(answer)));
            }
            Msg::Saved(answer) => {
                self.busy = false;
                match answer.found::<Social>() {
                    Some(social) => {
                        // A private line already says where the run places with the learner counted.
                        if social.board
                            && let BoardMe::Private { rank, total, score } = self.me
                        {
                            self.me = BoardMe::Ranked { rank, total, score };
                        }
                    }
                    None => self.failed = true,
                }
            }
            Msg::Share(msg) => {
                if let Some(dialog) = &mut self.share {
                    dialog.update(msg, cx, share);
                }
            }
        }
    }

    pub fn view(&self, today: &str, wrap: fn(Msg) -> App, share: fn(share::Msg) -> App) -> Html {
        let t = t();
        let is_today = self.date == today;
        let private = matches!(self.me, BoardMe::Private { .. });
        let hidden = matches!(self.me, BoardMe::Hidden { .. });
        html! {
            div class="space-y-1 arrive" data-key="board-line" {
                p role="status" class="text-base leading-6 text-app-text" {
                    (board_status_sentence(&self.me, !is_today, false))
                }
                @if private {
                    div class="space-y-1" {
                        button type="button" disabled[self.busy] aria-describedby="rmm-board-show" data-do=(act(&wrap(Msg::Show)))
                            class=(TEXT_BUTTON) {
                            (t.s("board-show-mine", "Show it on the board"))
                        }
                        p id="rmm-board-show" class="text-sm leading-5 text-app-text-muted" {
                            (t.s("board-show-mine-help", "Shows your name, picture and score on every Daily board. Turn it off any time."))
                            " "
                            a href="/settings/privacy" class="underline" { (t.s("board-show-mine-where", "Privacy settings")) }
                        }
                        @if self.failed {
                            p role="status" class="text-sm leading-5 text-app-danger" {
                                (t.s("board-switch-failed", "Couldn't save. Try again."))
                            }
                        }
                    }
                }
                div class="flex flex-wrap items-center gap-x-5 gap-y-2" {
                    a href=(if is_today { "/rmhmusic/daily" } else { "/rmhmusic/daily?day=yesterday" }) class=(TEXT_BUTTON) {
                        @if is_today {
                            (t.s("board-see-today", "See today's board"))
                        } @else {
                            (t.s("board-see-yesterday", "See yesterday's board"))
                        }
                    }
                    // A run a moderator took off the board is not shared either.
                    @if let Some(dialog) = &self.share && !hidden {
                        (dialog.view(None, share))
                    }
                }
            }
        }
    }
}
