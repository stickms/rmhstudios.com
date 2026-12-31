//! Ranked and quiz polls (`components/feed/RankedPoll.tsx`, `RankedBallot.tsx`, `RankedResult.tsx`,
//! `QuizPollView.tsx`). `browser/post_extras.rs` is what votes on them.

use leptos::prelude::*;

use super::model::{Choice, Count, Poll};
use crate::calc::ballot::{BALLOT_OFF, BALLOT_ON, NAME_OFF, NAME_ON};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

const NEAR_END_MS: i64 = 2 * 86_400_000;
const ROW: &str = "flex items-center justify-between gap-3 border-b border-site-border py-2";
const GRIP: &str = "cursor-grab touch-none text-site-text-muted active:cursor-grabbing";
const SELECT: &str = "flex w-auto min-w-20 cursor-pointer appearance-none items-center justify-between gap-2 \
    transition-colors duration-(--m1) ease-[ease] h-9 px-3 py-1 pe-9 [&>span:first-child]:min-w-0 \
    [&>span:first-child]:truncate [&>span:first-child]:text-start rounded-site border border-site-border \
    bg-site-surface text-site-text text-base sm:text-sm";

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

/// The options of a ballot's row, ranked at `rank` (from 1) or not.
/// `at` is its place in the poll, which those left out stand in.
fn ballot_row(option: &Choice, at: usize, rank: Option<usize>, ranked: usize) -> AnyView {
    let t = use_t("ranked-polls");
    let ui = use_t("c-ui");
    let on = rank.is_some();
    let name = [" ", &option.text].concat();
    let up = ui.with("move-up", "Move up{{name}}", &[("name", &name)]).into_owned();
    let down = ui.with("move-down", "Move down{{name}}", &[("name", &name)]).into_owned();
    let of = t.with("rank-of", "Rank of {{name}}", &[("name", &option.text)]).into_owned();
    let shown = rank.map_or_else(|| t.s("not-ranked", "Not ranked").to_owned(), |rank| rank.to_string());
    let mover = |which: &'static str, words: String, drawn: Icon, off: bool| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="icon-sm"
                class=Variant::Ghost.class(Size::IconSm)
                data-move=which
                aria-label=words.clone()
                title=words
                disabled=off
            >
                {icon(drawn, "h-4 w-4")}
            </button>
        }
    };
    view! {
        <li
            class=if on { BALLOT_ON } else { BALLOT_OFF }
            data-option=option.id.clone()
            data-at=at.to_string()
            data-name=option.text.clone()
            data-rank=rank.map(|rank| rank.to_string())
        >
            <span data-grip data-gesture="" class=GRIP aria-hidden="true" hidden=!on>
                {icon(Icon::GripVertical, "h-4 w-4")}
            </span>
            <span class="t-meta w-4 shrink-0 text-right" data-number hidden=!on>{rank}</span>
            <span class=if on { NAME_ON } else { NAME_OFF } data-text>{option.text.clone()}</span>
            <span class="relative inline-block w-auto" data-slot="select-control">
                <button
                    type="button"
                    role="combobox"
                    aria-expanded="false"
                    aria-haspopup="listbox"
                    aria-autocomplete="none"
                    data-state="closed"
                    data-slot="select"
                    data-value=rank.unwrap_or(0).to_string()
                    aria-label=of
                    class=SELECT
                >
                    <span>{shown}</span>
                    {icon(
                        Icon::ChevronDown,
                        "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                    )}
                </button>
            </span>
            <span class="flex shrink-0 items-center" data-moves hidden=!on>
                {mover("up", up, Icon::ChevronUp, rank == Some(1))}
                {mover("down", down, Icon::ChevronDown, rank == Some(ranked))}
            </span>
        </li>
    }
    .into_any()
}

/// The ranking form. A `form`, so that a press inside it is never the card's.
fn ballot(poll: &Poll) -> AnyView {
    let t = use_t("ranked-polls");
    let mine: Vec<&Choice> =
        poll.my_ranking.iter().filter_map(|id| poll.options.iter().find(|o| o.id == *id)).collect();
    let at = |option: &Choice| poll.options.iter().position(|o| o.id == option.id).unwrap_or(0);
    let ranked = mine
        .iter()
        .enumerate()
        .map(|(i, option)| ballot_row(option, at(option), Some(i + 1), mine.len()))
        .collect_view();
    let rest = poll
        .options
        .iter()
        .filter(|o| !poll.my_ranking.contains(&o.id))
        .map(|option| ballot_row(option, at(option), None, mine.len()))
        .collect_view();
    view! {
        <form data-ballot>
            <p class="t-meta mb-2">
                {t.s("ballot-hint", "Order the options you like, best first. Leave out any you do not want.")}
            </p>
            <ol data-ranked class="flex flex-col gap-0">{ranked}</ol>
            <ul data-unranked class="mt-2">{rest}</ul>
            <p class="sr-only" role="status" aria-live="polite" data-announce></p>
            <div class="mt-3 flex items-center gap-2">
                <button
                    type="submit"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    disabled=mine.is_empty()
                >
                    {t.s("submit-ranking", "Submit ranking")}
                </button>
                {(!mine.is_empty())
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                class=Variant::Ghost.class(Size::Default)
                                data-ballot-cancel
                            >
                                {t.s("cancel", "Cancel")}
                            </button>
                        }
                    })}
            </div>
        </form>
    }
    .into_any()
}

pub fn ranked(poll: &Poll, now: Moment) -> AnyView {
    let t = use_t("ranked-polls");
    let life = use_t("poll-lifecycle");
    let closed = !poll.open(now);
    let count = poll.result.as_ref().filter(|_| closed);
    let member = use_user().is_some();
    let voted = !poll.my_ranking.is_empty();
    let ballot_shown = !closed && member && !voted;
    let changer = (!closed && voted).then(|| {
        let ranking: Vec<String> = poll
            .my_ranking
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let text = poll.options.iter().find(|o| o.id == *id).map_or("", |o| o.text.as_str());
                [&(i + 1).to_string(), " ", text].concat()
            })
            .collect();
        let words = t.with("your-ranking", "Your ranking: {{ranking}}", &[("ranking", &ranking.join(", "))]);
        view! {
            <div class="mb-3 flex items-center justify-between gap-2" data-while-kept>
                <p class="t-body">{words.into_owned()}</p>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::Sm)
                    data-change
                >
                    {t.s("change", "Change")}
                </button>
            </div>
            <template data-again>{ballot(poll)}</template>
        }
    });
    let options = (count.is_none() && !ballot_shown).then(|| {
        let rows = poll.options.iter().map(|option| {
            view! {
                <li class=[ROW, " last:border-b-0"].concat()>
                    <span class="t-body min-w-0 break-words">{option.text.clone()}</span>
                    <span class="t-meta shrink-0">{share(option.vote_count, poll.total_votes)} "%"</span>
                </li>
            }
        });
        view! { <ul data-while-kept>{rows.collect_view()}</ul> }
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
        <div class="mt-3 px-4 py-3" data-poll=(!closed && member).then_some("ranked")>
            <p class="t-heading mb-2">{poll.question.clone()}</p>
            {closed.then(|| view! { <p class="t-label mb-2">{t.s("final-result", "Final result")}</p> })}
            {count.map(|count| result(poll, count))}
            {ballot_shown.then(|| ballot(poll))}
            {changer}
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
    let member = use_user().is_some();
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
                    disabled=!member
                    data-vote-option=member.then(|| option.id.clone())
                    class="t-body flex min-h-11 w-full items-center border-b border-site-border py-2 text-left transition-colors hover:bg-site-bg-subtle disabled:opacity-60"
                >
                    {option.text.clone()}
                </button>
            }
        });
        view! {
            <div class="border-t border-site-border">
                {rows.collect_view()}
                <p class="t-meta mt-2">
                    {if member {
                        t.s("quiz-final-note", "One answer, and it is final.")
                    } else {
                        t.s("quiz-sign-in", "Sign in to answer.")
                    }}
                </p>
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
        <div class="mt-3" data-poll=(member && !closed && !answered && !author).then_some("quiz")>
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
