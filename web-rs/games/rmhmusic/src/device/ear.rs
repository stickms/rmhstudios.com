//! `audio/ear-playback.ts`: the ear lessons' decisions about sound, for their screens. The playing itself is
//! `Command::Play`; `Event::Heard` says every note of the question has started (ignore one for an earlier id), and
//! `Event::Refused` that nothing will be.

use super::SoundStatus;

/// A tap on the sound row that is waiting for the browser to wake sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Waking {
    #[default]
    Idle,
    Waking,
    Failed,
}

/// What the sound row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Ready,
    Asleep,
    Waking,
    Failed,
    Loading,
    None,
}

pub fn sound_row(status: SoundStatus, waking: Waking) -> Row {
    match status {
        SoundStatus::Ready => Row::Ready,
        SoundStatus::None => Row::None,
        SoundStatus::Loading => Row::Loading,
        SoundStatus::Asleep => match waking {
            Waking::Idle => Row::Asleep,
            Waking::Waking => Row::Waking,
            Waking::Failed => Row::Failed,
        },
    }
}

/// What a tap on "Hear it again" does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hear {
    /// A dialog is open: sound stops, nothing starts.
    Stop,
    Ignore,
    None,
    Replay,
    /// Samples are on the way: the screen plays when they are there.
    Wait,
    Wake,
}

pub fn hear_action(status: SoundStatus, waiting: bool, paused: bool) -> Hear {
    match status {
        _ if paused => Hear::Stop,
        _ if waiting => Hear::Ignore,
        SoundStatus::None => Hear::None,
        SoundStatus::Ready => Hear::Replay,
        SoundStatus::Loading => Hear::Wait,
        SoundStatus::Asleep => Hear::Wake,
    }
}

/// Whether question `index` plays by itself now. `sent_for` remembers which it has played for, and is forgotten when
/// the conditions lapse, so that a question cut off plays again.
pub fn auto_play(sent_for: &mut Option<usize>, unheard: bool, paused: bool, status: SoundStatus, index: usize) -> bool {
    if !unheard || paused || status != SoundStatus::Ready {
        *sent_for = None;
        return false;
    }
    sent_for.replace(index) != Some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_and_the_tap() {
        assert_eq!(sound_row(SoundStatus::Asleep, Waking::Failed), Row::Failed);
        assert_eq!(sound_row(SoundStatus::Ready, Waking::Waking), Row::Ready);
        assert_eq!(hear_action(SoundStatus::Ready, false, true), Hear::Stop);
        assert_eq!(hear_action(SoundStatus::Ready, true, false), Hear::Ignore);
        assert_eq!(hear_action(SoundStatus::Ready, false, false), Hear::Replay);
        assert_eq!(hear_action(SoundStatus::Asleep, false, false), Hear::Wake);
    }

    #[test]
    fn a_question_plays_once_by_itself() {
        let mut sent = None;
        assert!(auto_play(&mut sent, true, false, SoundStatus::Ready, 0));
        assert!(!auto_play(&mut sent, true, false, SoundStatus::Ready, 0));
        assert!(!auto_play(&mut sent, true, true, SoundStatus::Ready, 0));
        assert!(auto_play(&mut sent, true, false, SoundStatus::Ready, 0));
        assert!(auto_play(&mut sent, true, false, SoundStatus::Ready, 1));
    }
}
