//! `EarSoundRow.tsx` and the screen's half of hearing a question: the row that says whether it can be heard, a tap that
//! wakes sound, and a new question playing by itself.

use kit::{Cx, Html, html};

use super::parts::msg;
use super::{Ctx, Msg};
use crate::device::ear::{self, Row, Waking};
use crate::device::{Command, SoundStatus};
use crate::ui::Msg as App;
use crate::ui::shell::t;

#[derive(Default)]
pub struct Listening {
    waking: Waking,
    sent_for: Option<usize>,
    /// What is sounding now, so that it can be stopped.
    playing: Option<u32>,
    next_id: u32,
}

impl Listening {
    /// An id for a new sound; the one before it stops.
    pub fn new_id(&mut self, cx: &mut Cx<App>) -> u32 {
        self.stop(cx);
        self.next_id += 1;
        self.playing = Some(self.next_id);
        self.next_id
    }

    pub fn stop(&mut self, cx: &mut Cx<App>) {
        if let Some(id) = self.playing.take() {
            Command::Cancel(id).send(cx);
        }
    }

    pub fn is_playing(&self, id: u32) -> bool {
        self.playing == Some(id)
    }

    /// A tap on the row: whether to play now.
    pub fn tap(&mut self, c: &mut Ctx) -> bool {
        match ear::hear_action(c.shared.devices.sound, self.waking == Waking::Waking, c.paused) {
            ear::Hear::Stop => self.stop(c.cx),
            ear::Hear::Replay => return true,
            ear::Hear::Wake => {
                self.waking = Waking::Waking;
                Command::Wake.send(c.cx);
            }
            ear::Hear::Ignore | ear::Hear::Wait | ear::Hear::None => {}
        }
        false
    }

    /// Sound has changed: whether a tap that waited for it plays now.
    pub fn sound(&mut self, status: SoundStatus) -> bool {
        let waited = self.waking == Waking::Waking;
        if status == SoundStatus::Ready {
            self.waking = Waking::Idle;
            return waited;
        }
        if waited && status == SoundStatus::Asleep {
            self.waking = Waking::Failed;
        }
        false
    }

    /// Whether question `index` plays by itself now.
    pub fn auto(&mut self, index: usize, unheard: bool, paused: bool, status: SoundStatus) -> bool {
        ear::auto_play(&mut self.sent_for, unheard, paused, status, index)
    }

    pub fn problem(&self, status: SoundStatus) -> &'static str {
        let t = t();
        match ear::sound_row(status, self.waking) {
            Row::Asleep => t.s("ear-sound-asleep", "Sound isn't playing. Tap to turn it on."),
            Row::Waking => t.s("ear-sound-waking", "Turning sound on…"),
            Row::Loading => t.s("ear-sound-loading", "Loading sound…"),
            Row::Failed => t.s("ear-sound-failed", "Sound still isn't playing. Tap to try again."),
            Row::None => t.s("ear-sound-none", "This browser can't play sound."),
            Row::Ready => "",
        }
    }

    pub fn row(&self, status: SoundStatus, in_session: bool) -> Html {
        let row = ear::sound_row(status, self.waking);
        let hidden = if in_session { "" } else { " invisible" };
        if matches!(row, Row::None | Row::Loading) {
            let class = format!("px-2 text-sm leading-5 text-app-text-muted{hidden}");
            return html! { p class=(class) { (self.problem(status)) } };
        }
        let class = format!(
            "inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover disabled:opacity-50 w-full justify-center text-center leading-5{hidden}"
        );
        html! {
            button type="button" data-do=(msg(Msg::Hear)) aria-busy=[(row == Row::Waking).then_some("true")] class=(class)
                inert[!in_session] {
                @if row == Row::Ready { (t().s("ear-hear-again", "Hear it again")) } @else { (self.problem(status)) }
            }
        }
    }
}
