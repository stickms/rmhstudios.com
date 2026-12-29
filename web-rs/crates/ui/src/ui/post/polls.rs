//! Ranked and quiz polls (`components/feed/RankedPoll.tsx`, `RankedResult.tsx`, `QuizPollView.tsx`) as they read
//! without a ballot: a member who could still vote is given React's page (`Post::can_draw`).

use leptos::prelude::*;

use super::model::{Count, Poll};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;

const NEAR_END_MS: i64 = 2 * 86_400_000;
const ROW: &str = "flex items-center justify-between gap-3 border-b border-site-border py-2";

/// `Math.round(count / total * 100)`.
fn share(count: u64, total: u64) -> u64 {
    if total > 0 { (count * 200 + total) / (total * 2) } else { 0 }
}

/// A round's options, most ballots first; a tie keeps the order of the options.
fn standing<'a>(poll: &'a Poll, tally: &std::collections::HashMap<String, u64>) -> Vec<(&'a str, u64)> {
    let mut rows: Vec<_> = poll.options.iter().filter_map(|o| Some((o.text.as_str(), *tally.get(&o.id)?))).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.1));
    rows
}

/// The end, `said` until the browser turns it into how far off it is, in the words of `relative`
/// (`browser/post_polls.rs`).
fn end(at: Moment, said: String, relative: Option<String>) -> impl IntoView {
    view! {
        " "
        "·"
        " "
        <time datetime=at.iso() data-when=relative>
            {said}
        </time>
    }
}

fn result(poll: &Poll, count: &Count) -> AnyView {
    let t = use_t("ranked-polls");
    let Some(winner) = count.winner_option_id.as_deref() else {
        let words = t.s("no-winner", "Nobody ranked an option, so there is no winner.");
        return view! { <p class="t-body text-site-text-muted">{words}</p> }.into_any();
    };
    let name_of = |id: &str| poll.options.iter().find(|o| o.id == id).map_or("", |o| o.text.as_str());
    let suffix = count.percent_only.then_some("%");
    let rounds = count.rounds.iter().enumerate().map(|(i, round)| {
        let n = i + 1;
        let said = match round.eliminated_option_id.as_deref() {
            Some(out) => t.with(
                "round-eliminated",
                "Round {{round}}: {{name}} eliminated",
                &[("round", &n), ("name", &name_of(out))],
            ),
            None => {
                t.with("round-decided", "Round {{round}}: {{name}} wins", &[("round", &n), ("name", &name_of(winner))])
            }
        }
        .into_owned();
        let tally = standing(poll, &round.tally)
            .into_iter()
            .enumerate()
            .map(|(j, (name, votes))| {
                view! { <span>{(j > 0).then_some(" · ")} {name.to_owned()} " " {votes} {suffix}</span> }
            })
            .collect_view();
        let exhausted = count.exhausted.filter(|left| *left > 0 && n == count.rounds.len()).map(|left| {
            let words = t.count(
                "exhausted",
                "{{count}} ballot no longer counted",
                "{{count}} ballots no longer counted",
                left as usize,
            );
            view! { <p class="t-meta mt-1">{words.into_owned()}</p> }
        });
        view! {
            <li class="border-b border-site-border py-2">
                <p class="t-body">{said}</p>
                <p class="t-meta">{tally}</p>
                {exhausted}
            </li>
        }
    });
    let won = t.with("winner-is", "Winner: {{name}}", &[("name", &name_of(winner))]).into_owned();
    view! {
        <div>
            <p class="t-heading">{won}</p>
            <ol class="mt-2">{rounds.collect_view()}</ol>
        </div>
    }
    .into_any()
}

pub fn ranked(poll: &Poll, now: Moment) -> AnyView {
    let t = use_t("ranked-polls");
    let life = use_t("poll-lifecycle");
    let closed = !poll.open(now);
    let count = poll.result.as_ref().filter(|_| closed);
    let options = count.is_none().then(|| {
        let rows = poll.options.iter().map(|option| {
            view! {
                <li class=[ROW, " last:border-b-0"].concat()>
                    <span class="t-body min-w-0 break-words">{option.text.clone()}</span>
                    <span class="t-meta shrink-0">{share(option.vote_count, poll.total_votes)} "%"</span>
                </li>
            }
        });
        view! { <ul>{rows.collect_view()}</ul> }
    });
    let note = if !closed {
        Some(t.s("first-preferences-note", "First preferences so far. The final result is counted when the poll ends."))
    } else {
        count.is_none().then(|| t.s("counting", "The final result is being counted."))
    };
    let ballots = t.count("ballot-count", "{{count}} ballot", "{{count}} ballots", poll.total_votes as usize);
    let when = poll.closes_at.as_deref().and_then(Moment::read).map(|at| {
        let date = at.day(Day::Short);
        let (said, relative) = if closed {
            (
                life.with("ended-on", "Ended on {{date}}", &[("date", &date)]).into_owned(),
                Some(life.s("ended-relative", "Ended {{when}}").to_owned()),
            )
        } else {
            (
                life.with("ends-on", "Ends on {{date}}", &[("date", &date)]).into_owned(),
                (at.ms() - now.ms() <= NEAR_END_MS).then(|| life.s("ends-relative", "Ends {{when}}").to_owned()),
            )
        };
        end(at, said, relative)
    });
    view! {
        <div class="mt-3 px-4 py-3">
            <p class="t-heading mb-2">{poll.question.clone()}</p>
            {closed.then(|| view! { <p class="t-label mb-2">{t.s("final-result", "Final result")}</p> })}
            {count.map(|count| result(poll, count))}
            {options}
            {note.map(|note| view! { <p class="t-meta mt-2">{note}</p> })}
            <p class="t-meta mt-2">{ballots.into_owned()} {when}</p>
        </div>
    }
    .into_any()
}

pub fn quiz(poll: &Poll, now: Moment) -> AnyView {
    let t = use_t("quiz-polls");
    let closed = !poll.open(now);
    let answered = !poll.my_votes.is_empty();
    let correct = poll.correct_option_id.as_deref();
    // The answer is known without voting or an end only to the author.
    let author = correct.is_some() && !answered && !closed;
    let options = if answered || closed || author {
        let rows = poll.options.iter().map(|option| {
            let right = correct == Some(option.id.as_str());
            let mine = poll.my_votes.contains(&option.id);
            view! {
                <li class=ROW>
                    <span class="t-body flex flex-wrap items-baseline gap-x-2">
                        <span class=right.then_some("font-semibold")>{option.text.clone()}</span>
                        {right
                            .then(|| {
                                view! { <span class="t-label text-site-success">{t.s("quiz-correct", "Correct")}</span> }
                            })}
                        {(mine && !right)
                            .then(|| {
                                view! {
                                    <span class="t-label text-site-danger">{t.s("quiz-your-answer", "Your answer")}</span>
                                }
                            })}
                    </span>
                    <span class="t-meta shrink-0">{share(option.vote_count, poll.total_votes)} "%"</span>
                </li>
            }
        });
        view! { <ul class="border-t border-site-border">{rows.collect_view()}</ul> }.into_any()
    } else {
        let rows = poll.options.iter().map(|option| {
            view! {
                <button
                    type="button"
                    disabled=true
                    class="t-body flex min-h-11 w-full items-center border-b border-site-border py-2 text-left transition-colors hover:bg-site-bg-subtle disabled:opacity-60"
                >
                    {option.text.clone()}
                </button>
            }
        });
        view! {
            <div class="border-t border-site-border">
                {rows.collect_view()} <p class="t-meta mt-2">{t.s("quiz-sign-in", "Sign in to answer.")}</p>
            </div>
        }
        .into_any()
    };
    let verdict = correct.filter(|_| answered).map(|correct| {
        let words = if poll.my_votes.iter().any(|vote| vote == correct) {
            t.s("quiz-result-correct", "Correct.").to_owned()
        } else {
            let answer = poll.options.iter().find(|o| o.id == correct).map_or("", |o| o.text.as_str());
            t.with("quiz-result-wrong", "Not quite. The answer is {{answer}}.", &[("answer", &answer)]).into_owned()
        };
        view! { <p class="t-body mt-2 font-semibold">{words}</p> }
    });
    let why = poll.explanation.clone().filter(|why| !why.is_empty() && (answered || closed || author));
    let cast: u64 = poll.options.iter().map(|o| o.vote_count).sum();
    let got = correct.filter(|_| author && cast > 0).map(|correct| {
        let right = poll.options.iter().find(|o| o.id == correct).map_or(0, |o| o.vote_count);
        let percent = share(right, cast);
        let words = t.with("quiz-share-correct", "{{percent}}% answered correctly", &[("percent", &percent)]);
        view! { <p class="t-meta mt-2">{words.into_owned()}</p> }
    });
    let votes = t.count("quiz-vote-count", "{{count}} vote", "{{count}} votes", poll.total_votes as usize);
    let when = poll.closes_at.as_deref().and_then(Moment::read).map(|at| {
        let (said, relative) = if closed {
            (t.s("quiz-ended", "Ended"), t.s("quiz-ended-relative", "Ended {{when}}"))
        } else {
            (t.s("quiz-open", "Open"), t.s("quiz-ends-relative", "Ends {{when}}"))
        };
        end(at, said.to_owned(), Some(relative.to_owned()))
    });
    view! {
        <div class="mt-3">
            <p class="t-label">{t.s("quiz-marker", "Quiz")}</p>
            <p class="t-heading mb-2">{poll.question.clone()}</p>
            {options}
            <div role="status" aria-live="polite">{verdict}</div>
            {why.map(|why| view! { <p class="t-body mt-2">{why}</p> })}
            {got}
            <p class="t-meta mt-2">{votes.into_owned()} {when}</p>
        </div>
    }
    .into_any()
}
