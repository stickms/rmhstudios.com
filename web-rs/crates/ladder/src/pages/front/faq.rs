//! The questions, as an exam paper (`FaqPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::{T, use_t};

/// Sentences in an answer: after a full stop, question or exclamation mark, white space and then a capital, a digit or
/// a quote begins the next one.
fn marks_of(answer: &str) -> usize {
    let mut marks = 0;
    let mut ended = false;
    let mut spaced = false;
    let mut said = false;
    for c in answer.chars() {
        if c.is_whitespace() {
            spaced = ended;
            continue;
        }
        if !said || (spaced && (c.is_ascii_uppercase() || c.is_ascii_digit() || "“\"‘'".contains(c))) {
            marks += 1;
            said = true;
        }
        ended = matches!(c, '.' | '!' | '?');
        spaced = false;
    }
    marks
}

/// Question and answer, by id, in the order of the three papers.
fn items(t: T) -> [[(&'static str, &'static str, &'static str); 4]; 3] {
    // The second and third papers have three questions; their fourth place is empty.
    const NONE: (&str, &str, &str) = ("", "", "");
    [
        [
            (
                "source",
                t.s("faq.source.q", "Where do the jobs come from?"),
                t.s(
                    "faq.source.a",
                    "From the companies themselves: their Greenhouse, Lever, Ashby, SmartRecruiters or Workday boards, read twice a day. Nothing is copied from aggregators or other job sites, so a listing is never a repost of a repost.",
                ),
            ),
            (
                "verified",
                t.s("faq.verified.q", "What does “verified” mean here?"),
                t.s(
                    "faq.verified.a",
                    "That the posting’s own page was fetched on the last run and earned at least 85 of 100 points of evidence: the official feed returned it, the title and company match, the location is in the US, and an apply button and requisition ID are present. 60 to 84 is shown as probable.",
                ),
            ),
            (
                "us",
                t.s("faq.us.q", "Why only roles in the United States?"),
                t.s(
                    "faq.us.a",
                    "Because verification depends on reading locations reliably, and the classifier is built and tested for US cities, states and remote-in-US wording. A role confirmed elsewhere is marked non-US and left off.",
                ),
            ),
            (
                "disappeared",
                t.s("faq.disappeared.q", "A job I saved disappeared from the board. Why?"),
                t.s(
                    "faq.disappeared.a",
                    "Its page closed, stopped loading, or no board showed it for 30 days. It stays in your pipeline with everything you wrote, marked so you know it is no longer open.",
                ),
            ),
        ],
        [
            (
                "apply",
                t.s("faq.apply.q", "Does RMH Ladder apply for me?"),
                t.s(
                    "faq.apply.a",
                    "No, and it never will. It prepares an application packet in the order the hiring system asks for fields, so you can paste rather than retype, and it sends you to the company’s own form.",
                ),
            ),
            (
                "resume",
                t.s("faq.resume.q", "What happens to my resume?"),
                t.s(
                    "faq.resume.a",
                    "The file and its extracted text are stored encrypted. Your contact details are removed before any model reads it, a review only runs when you ask, and matching uses the profile only after you have confirmed what was extracted. Deleting a resume deletes every version.",
                ),
            ),
            (
                "own",
                t.s("faq.own.q", "Can I track a job I found somewhere else?"),
                t.s(
                    "faq.own.a",
                    "Yes. Add it to your pipeline with its link, location, pay and deadline; up to 300 of your own. Only you can see them, and they are never added to the public board.",
                ),
            ),
            NONE,
        ],
        [
            (
                "alerts",
                t.s("faq.alerts.q", "How often will you message me?"),
                t.s(
                    "faq.alerts.a",
                    "Only for a new, verified job above your relevance threshold that matches none of your blocked keywords, and never twice for the same job. Quiet hours hold alerts until they end.",
                ),
            ),
            (
                "calendar",
                t.s("faq.calendar.q", "Can deadlines and interviews go in my calendar?"),
                t.s(
                    "faq.calendar.a",
                    "Yes. Turn on the calendar setting and application deadlines, follow-ups and interview dates join your RMH Studios calendar feed.",
                ),
            ),
            (
                "data",
                t.s("faq.data.q", "Can I take my data with me, or delete it?"),
                t.s(
                    "faq.data.a",
                    "Your account export includes your ladder data — pipeline, own jobs, offers and answers — and deleting your account erases it.",
                ),
            ),
            NONE,
        ],
    ]
}

pub(super) fn faq() -> AnyView {
    let t = use_t("c-rmhladder");
    let titles = [t.s("fx.bay.board", "The board"), t.s("fx.bay.desk", "Your desk"), t.s("fx.bay.data", "Your data")];
    let mut number = 0;
    let papers: Vec<_> = items(t)
        .into_iter()
        .map(|paper| {
            paper
                .into_iter()
                .filter(|(id, _, _)| !id.is_empty())
                .map(|(id, q, a)| {
                    number += 1;
                    (id, q, a, number, marks_of(a))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let total: usize = papers.iter().flatten().map(|q| q.4).sum();
    let count = papers.iter().map(Vec::len).sum::<usize>();
    let tally = t.s("faq.tally", "{{done}} of {{total}} read");
    let read = t.s("faq.slip.read", "{{done}} of {{total}} questions read");
    let slip: Vec<_> = papers.iter().map(Vec::len).collect();
    view! {
        <div class="lxp-exam" data-ground="paper" data-exam="">
            <div class="lxq-layout">
                <div class="lxq-sheet">
                    <header class="lxq-cover">
                        <h1 class="lxq-title">{t.s("faq.title", "Asked on the stair.")}</h1>
                        <p class="lxq-lede">
                            {t
                                .s(
                                    "faq.lede",
                                    "Short answers about the board, the evidence, your data, and the things the ladder will never do.",
                                )}
                        </p>
                        <hr class="lxs-rule" aria-hidden="true" />
                        <dl class="lxq-front">
                            <div>
                                <dt>{t.s("faq.front.time", "Time allowed")}</dt>
                                <dd>{t.s("faq.front.timeV", "2 minutes")}</dd>
                            </div>
                            <div>
                                <dt>{t.s("faq.front.marks", "Total marks")}</dt>
                                <dd>{total}</dd>
                            </div>
                            <div>
                                <dt>{t.s("faq.front.papers", "Papers")}</dt>
                                <dd>"3"</dd>
                            </div>
                        </dl>
                        <p class="lxq-instr">
                            {t.s("faq.front.instr", "Answers are short. Each says what it costs you.")} " "
                            {t.s("faq.front.marksNote", "The marks in brackets are the sentences in the answer.")}
                        </p>
                    </header>
                    {papers
                        .into_iter()
                        .enumerate()
                        .map(|(i, questions)| {
                            let no = i + 1;
                            let in_paper = questions.len();
                            let first = questions.first().map_or(1, |q| q.3);
                            view! {
                                <section
                                    id=format!("paper-{no}")
                                    class="lxq-paper"
                                    aria-labelledby=format!("paper-{no}-t")
                                >
                                    <h2 id=format!("paper-{no}-t") class="lxq-paper__title">
                                        <span>{t.with("faq.paper", "Paper {{n}}", &[("n", &no)]).into_owned()}</span>
                                        {titles[i]}
                                    </h2>
                                    <ol class="lxq-list" start=first>
                                        {questions
                                            .into_iter()
                                            .map(|(id, q, a, n, marks)| {
                                                view! {
                                                    <li class="lxq-item" value=n>
                                                        <details id=id class="lxq-q">
                                                            <summary class="lxq-q__sum">
                                                                <span class="lxq-q__n" aria-hidden="true">{n}</span>
                                                                <span class="lxq-q__text">{q}</span>
                                                                <span class="lxq-q__marks">
                                                                    <span class="sr-only">
                                                                        {t
                                                                            .count("faq.marksSr", "{{count}} marks", "{{count}} marks", marks)
                                                                            .into_owned()}
                                                                    </span>
                                                                    <span aria-hidden="true">{format!("[{marks}]")}</span>
                                                                </span>
                                                                <span class="lxq-q__toggle">
                                                                    <span class="lxq-q__show">{t.s("faq.show", "Show answer")}</span>
                                                                    <span class="lxq-q__hide">{t.s("faq.hide", "Hide answer")}</span>
                                                                </span>
                                                            </summary>
                                                            <div class="lxq-a">
                                                                <p class="lxq-a__label">{t.s("faq.answer", "Answer")}</p>
                                                                <p class="lxq-a__text">{a}</p>
                                                                <p class="lxq-a__mark" aria-hidden="true">
                                                                    <svg
                                                                        class="lxq-tick"
                                                                        viewBox="0 0 20 16"
                                                                        aria-hidden="true"
                                                                        focusable="false"
                                                                    >
                                                                        <path d="M2 9l5 5L18 2"></path>
                                                                    </svg>
                                                                    {format!(" [{marks}]")}
                                                                </p>
                                                            </div>
                                                        </details>
                                                    </li>
                                                }
                                            })
                                            .collect_view()}
                                    </ol>
                                    <p class="lxq-paper__foot">
                                        <span class="lxq-tally" aria-live="polite" data-tpl=tally data-total=in_paper>
                                            {tally
                                                .replace("{{done}}", "0")
                                                .replace("{{total}}", &in_paper.to_string())}
                                        </span>
                                        {if no < 3 {
                                            view! {
                                                <a href=format!("#paper-{}", no + 1) class="lxq-turn">
                                                    {t.s("faq.turnOver", "Turn over")} " "
                                                    <span aria-hidden="true">"→"</span>
                                                </a>
                                            }
                                                .into_any()
                                        } else {
                                            view! {
                                                <span class="lxq-end">{t.s("faq.end", "End of questions")}</span>
                                            }
                                                .into_any()
                                        }}
                                    </p>
                                </section>
                            }
                        })
                        .collect_view()}
                    <footer class="lxq-close">
                        <h2 class="lxq-close__title">{t.s("faq.close.title", "Still on the landing?")}</h2>
                        <p>{t.s("faq.close.line", "Read how every posting is checked, step by step, with the numbers.")}</p>
                        <div class="lxq-close__actions">
                            <a href="/rmhladder/how-it-works" class="lxq-btn" data-primary="">
                                {t.s("faq.close.how", "How it works")}
                            </a>
                            <a href="/rmhladder/jobs" class="lxq-btn">{t.s("cta.browse", "Browse verified jobs")}</a>
                            <a href="/rmhladder/pipeline" class="lxq-btn">
                                {t.s("cta.pipeline", "Open your pipeline")}
                            </a>
                        </div>
                    </footer>
                </div>
                <aside class="lxq-slip" aria-label=t.s("faq.slip.label", "Papers and marks")>
                    <p class="lxq-slip__head">{t.s("faq.slip.head", "Mark scheme")}</p>
                    <ol>
                        {slip
                            .into_iter()
                            .enumerate()
                            .map(|(i, in_paper)| {
                                view! {
                                    <li>
                                        <a href=format!("#paper-{}", i + 1)>
                                            <span class="lxq-slip__no">{i + 1}</span>
                                            <span class="lxq-slip__name">{titles[i]}</span>
                                            <span class="lxq-slip__n" data-total=in_paper>{format!("0/{in_paper}")}</span>
                                        </a>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ol>
                    <p class="lxq-slip__foot" data-tpl=read data-total=count>
                        {read.replace("{{done}}", "0").replace("{{total}}", &count.to_string())}
                    </p>
                </aside>
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::marks_of;

    #[test]
    fn a_mark_is_a_sentence() {
        assert_eq!(marks_of("Yes. Add it to your pipeline; up to 300 of your own. only you."), 2);
        assert_eq!(marks_of("No, and it never will. It prepares a packet."), 2);
        assert_eq!(marks_of("Probable. 60 to 84 is shown."), 2);
        assert_eq!(marks_of("One sentence, e.g. this"), 1);
    }
}
