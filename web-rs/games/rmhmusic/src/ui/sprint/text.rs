//! `sprint/sprint-text.ts`: every sentence the game says. While a prompt is asked its image is named only by its kind
//! and staff, never by its notes.

use std::borrow::Cow;
use std::fmt::Display;

use crate::engine::sprint::generate::Prompt;
use crate::engine::sprint::levels::{Kind, LevelId};
use crate::engine::sprint::machine::{Feedback, Stage, Why};
use crate::engine::sprint::miss::{Direction, Facts};
use crate::engine::sprint::saver::{DailyState, Overview};
use crate::engine::sprint::scoring::Summary;
use crate::engine::theory::clef::Clef;
use crate::ui::shell::t;
use crate::ui::social::intl;
use crate::ui::social::text::counted;

pub fn level_name(id: LevelId) -> &'static str {
    let t = t();
    match id {
        LevelId::Note => t.s("sprint-level-note", "One note"),
        LevelId::NoteBoth => t.s("sprint-level-more-notes", "More notes"),
        LevelId::Accidental => t.s("sprint-level-accidental", "Sharps and flats"),
        LevelId::Triad => t.s("sprint-level-triad", "Triads"),
        LevelId::Inversion => t.s("sprint-level-inversion", "Inverted triads"),
        LevelId::Bar => t.s("sprint-level-bar", "Four notes in a row"),
    }
}

/// A level's line under its name, for the learner's instrument (guitar reads treble only).
pub fn level_hint(id: LevelId, guitar: bool) -> &'static str {
    let t = t();
    match id {
        LevelId::Note => t.s("sprint-level-note-hint", "Naturals on the treble staff"),
        LevelId::NoteBoth if guitar => t.s("sprint-level-more-notes-hint-guitar", "Naturals down to the low E string"),
        LevelId::NoteBoth => t.s("sprint-level-note-both-hint", "Naturals on the treble and bass staves"),
        LevelId::Accidental => t.s("sprint-level-accidental-hint", "A sharp or a flat before the note"),
        LevelId::Triad => t.s("sprint-level-triad-hint", "Three notes together, root position"),
        LevelId::Inversion => {
            t.s("sprint-level-inversion-hint-bass", "Three notes together, the lowest one at the bottom")
        }
        LevelId::Bar => t.s("sprint-level-bar-hint", "Play them in order"),
    }
}

/// The sheet's accessible name: generic while asking, the notes once answered.
pub fn prompt_label(prompt: &Prompt, answered: bool, notes: &str) -> Cow<'static, str> {
    let t = t();
    let bass = prompt.clef == Clef::Bass;
    let pick = |a: (&'static str, &'static str), b: (&'static str, &'static str)| if bass { a } else { b };
    if !answered {
        let (key, english) = match prompt.kind {
            Kind::Bar => pick(
                ("sprint-ask-bar-bass", "A bar of four notes on the bass staff"),
                ("sprint-ask-bar-treble", "A bar of four notes on the treble staff"),
            ),
            Kind::Chord => pick(
                ("sprint-ask-chord-bass", "A chord on the bass staff"),
                ("sprint-ask-chord-treble", "A chord on the treble staff"),
            ),
            _ => pick(
                ("flash-card-ask-bass", "A note on the bass staff"),
                ("flash-card-ask-treble", "A note on the treble staff"),
            ),
        };
        return t.s(key, english).into();
    }
    let ((key, english), name) = match prompt.kind {
        Kind::Bar => (
            pick(
                ("sprint-label-bar-bass", "{{notes}} in order on the bass staff"),
                ("sprint-label-bar-treble", "{{notes}} in order on the treble staff"),
            ),
            "notes",
        ),
        Kind::Chord => (
            pick(
                ("sprint-label-chord-bass", "{{notes}} together on the bass staff"),
                ("sprint-label-chord-treble", "{{notes}} together on the treble staff"),
            ),
            "notes",
        ),
        _ => (
            pick(
                ("flash-card-named-bass", "{{note}} on the bass staff"),
                ("flash-card-named-treble", "{{note}} on the treble staff"),
            ),
            "note",
        ),
    };
    t.with(key, english, &[(name, &notes)])
}

/// What to do with the prompt, saying whether the octave counts on this input (`exact`: MIDI).
pub fn ask_hint(prompt: &Prompt, exact: bool, too_few: u32) -> &'static str {
    let t = t();
    match prompt.kind {
        Kind::Chord if too_few > 0 => t.s("sprint-chord-too-few", "Play all the notes together."),
        Kind::Chord => t.s("sprint-chord-hint", "Play the notes together."),
        Kind::Bar if exact => t.s("sprint-bar-hint-exact", "Play the notes in order, at the written pitch."),
        Kind::Bar => t.s("sprint-bar-hint-any", "Play the notes in order, in any octave."),
        _ if exact => t.s("sprint-note-hint-exact", "Play the note at the written pitch."),
        _ => t.s("sprint-note-hint-any", "Play the note in any octave."),
    }
}

/// One prompt's feedback. `notes`: the right notes; `exact`: their names with the octave.
fn feedback_line(state: &Feedback, notes: &str, exact: &str) -> Cow<'static, str> {
    let t = t();
    if state.result.correct {
        let seconds = intl::seconds(state.result.ms.unwrap_or(0.0));
        return t.with("sprint-right", "Right, in {{seconds}} s.", &[("seconds", &seconds)]);
    }
    if state.octave_off {
        return t.with("sprint-wrong-octave", "Right letter, wrong octave: it was {{note}}.", &[("note", &exact)]);
    }
    t.with("sprint-wrong", "Not this time: it was {{notes}}.", &[("notes", &notes)])
}

/// What was played and what was written, then how far off it sits on the staff.
fn miss_sentences(facts: &Facts) -> Vec<String> {
    let t = t();
    let (played, wanted, steps, direction, octaves) = match facts {
        Facts::Chord { played, wanted } => {
            let (played, wanted) = (intl::note_list(played), intl::note_list(wanted));
            return vec![
                t.with(
                    "sprint-miss-chord",
                    "You played {{played}}; the chord is {{wanted}}.",
                    &[("played", &played), ("wanted", &wanted)],
                )
                .into_owned(),
            ];
        }
        Facts::Note { played, wanted, steps, direction, octaves, .. } => (played, wanted, *steps, *direction, *octaves),
    };
    let lead = t
        .with("flash-miss-played", "You played {{played}}, not {{note}}.", &[("played", played), ("note", wanted)])
        .into_owned();
    let above = direction == Direction::Above;
    let how = if direction == Direction::Level {
        t.s("flash-miss-level", "Right line or space, wrong accidental.").to_owned()
    } else if steps == 7 && octaves {
        if above {
            t.s("flash-miss-octave-above", "An octave above the right note.").to_owned()
        } else {
            t.s("flash-miss-octave-below", "An octave below the right note.").to_owned()
        }
    } else if steps == 1 {
        if above {
            t.s("flash-miss-above-one", "One step above the right note.").to_owned()
        } else {
            t.s("flash-miss-below-one", "One step below the right note.").to_owned()
        }
    } else {
        let vars: [(&str, &dyn Display); 1] = [("n", &steps)];
        let (key, one, other) = if above {
            ("flash-miss-above", "{{n}} step above the right note.", "{{n}} steps above the right note.")
        } else {
            ("flash-miss-below", "{{n}} step below the right note.", "{{n}} steps below the right note.")
        };
        counted(t, key, one, other, i64::from(steps), &vars)
    };
    vec![lead, how]
}

/// Everything the feedback says, one sentence per entry.
pub fn feedback_parts(state: &Feedback, notes: &str, exact: &str, facts: Option<&Facts>) -> Vec<String> {
    let t = t();
    if state.right.unwrap_or(state.result.correct) {
        return vec![if state.right == Some(true) && !state.result.correct {
            t.s("sprint-right-retry", "Right this time.").to_owned()
        } else {
            feedback_line(state, notes, exact).into_owned()
        }];
    }
    let mut parts = match facts {
        Some(facts) if !state.octave_off => miss_sentences(facts),
        _ => vec![feedback_line(state, notes, exact).into_owned()],
    };
    if state.right == Some(false) {
        parts.push(t.s("sprint-try-again", "Try it again.").to_owned());
    }
    parts
}

/// The result in one sentence.
pub fn result_sentence(s: &Summary) -> String {
    let t = t();
    if s.played == 0 {
        return t.s("sprint-result-empty", "No prompts were played, so this run has no score.").to_owned();
    }
    let skipped = s.skipped > 0;
    let count = i64::from(s.played);
    let Some(avg) = s.avg_ms else {
        return if skipped {
            t.count(
                "sprint-result-none-skipped",
                "You scored 0: the one prompt played was not right. Chords were skipped for the microphone.",
                "You scored 0: none of the {{count}} prompts played was right. Chords were skipped for the microphone.",
                count,
            )
        } else {
            t.count(
                "sprint-result-none",
                "You scored 0: the one prompt was not right.",
                "You scored 0: none of the {{count}} prompts was right.",
                count,
            )
        }
        .into_owned();
    };
    let seconds = intl::seconds(avg as f64);
    let score = s.score as i64;
    let vars: [(&str, &dyn Display); 3] = [("score", &score), ("correct", &s.correct), ("seconds", &seconds)];
    if skipped {
        counted(
            t,
            "sprint-result-some-skipped",
            "You scored {{score}}: the one prompt played was right, in {{seconds}} s. Chords were skipped for the microphone.",
            "You scored {{score}}: {{correct}} of {{count}} prompts played were right, in {{seconds}} s on average. Chords were skipped for the microphone.",
            count,
            &vars,
        )
    } else {
        counted(
            t,
            "sprint-result-some",
            "You scored {{score}}: the one prompt was right, in {{seconds}} s.",
            "You scored {{score}}: {{correct}} of {{count}} prompts were right, in {{seconds}} s on average.",
            count,
            &vars,
        )
    }
}

/// Whether the result was kept, in plain words ('' for a run that is not over).
pub fn save_sentence(stage: &Stage) -> &'static str {
    let t = t();
    match stage {
        Stage::Saving { .. } => t.s("sprint-saving", "Saving…"),
        Stage::Saved { .. } => t.s("sprint-saved", "Saved."),
        Stage::Failed { .. } => t.s("sprint-save-failed", "Couldn't save this result."),
        Stage::SignedOut { .. } => t.s("sprint-signed-out", "Not saved: sign in again to keep your results."),
        Stage::Complete { why, .. } => match why {
            Why::Practice => t.s("sprint-practice", "Practice: today's score is your first run."),
            Why::Learning => t.s(
                "sprint-learning-done",
                "Learning run: your first tries are scored, but no best is kept. What you practised is remembered.",
            ),
            Why::Empty => t.s("sprint-not-saved-empty", "Not saved: there was nothing to score."),
            Why::AlreadyScored => t.s(
                "sprint-already-scored",
                "Not saved: today's challenge already has a score from another tab or device.",
            ),
            Why::Unsaved => t.s("sprint-not-saved", "Not saved: results are not kept yet."),
        },
        _ => "",
    }
}

/// A level's stored best, for its picker row ('' until the bests are read).
pub fn best_sentence(overview: Option<&Overview>, level: LevelId) -> Cow<'static, str> {
    let t = t();
    let Some(overview) = overview else { return "".into() };
    let Some(best) = overview.bests.iter().find(|b| b.level == level) else {
        return t.s("sprint-best-none", "Not played yet.").into();
    };
    let score = best.best_score as i64;
    match best.best_avg_ms {
        None => t.with("sprint-best-score", "Best score {{score}}.", &[("score", &score)]),
        Some(ms) => {
            let seconds = intl::seconds(ms);
            t.with(
                "sprint-best",
                "Best score {{score}}, fastest average {{seconds}} s.",
                &[("score", &score), ("seconds", &seconds)],
            )
        }
    }
}

/// Where today's challenge stands, and the run of days played ('' when nothing to say).
pub fn daily_state_sentence(overview: &Overview) -> Cow<'static, str> {
    let t = t();
    let n = i64::from(overview.streak);
    match overview.daily {
        DailyState::Scored => t.count(
            "sprint-daily-scored",
            "Today's score is in; runs today are practice. {{count}} day in a row.",
            "Today's score is in; runs today are practice. {{count}} days in a row.",
            n,
        ),
        DailyState::Started => t
            .s(
                "sprint-daily-started",
                "You started today's challenge and left before the end; runs today are practice.",
            )
            .into(),
        DailyState::Open if n == 0 => "".into(),
        DailyState::Open => t.count(
            "sprint-daily-streak",
            "You have played the challenge {{count}} day in a row.",
            "You have played the challenge {{count}} days in a row.",
            n,
        ),
    }
}
