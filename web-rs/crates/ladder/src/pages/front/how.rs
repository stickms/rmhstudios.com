//! How it works: the specimen and its seven observations (`HowItWorksPage.tsx`, `Specimen.tsx`, `how-data.ts`).

use leptos::prelude::*;
use site_ui::i18n::{T, use_t};

// The pipeline's own constants (`how-data.ts`, held to `verification.ts` and `scoring.ts` there).
const EVIDENCE: [u8; 7] = [40, 15, 10, 15, 10, 5, 5];
const WEIGHTS: [u8; 7] = [20, 30, 20, 15, 10, 20, 10];

fn step_names(t: T) -> [&'static str; 7] {
    [
        t.s("how.s1.title", "Read the boards at the source"),
        t.s("how.s2.title", "Keep only the first rungs"),
        t.s("how.s3.title", "Verify against the live page"),
        t.s("how.s4.title", "Rank what survives"),
        t.s("how.s5.title", "Recheck, and retire"),
        t.s("how.s6.title", "Tell you, sparingly"),
        t.s("how.s7.title", "A person reads the rest"),
    ]
}

fn table(caption: &'static str, first: &'static str, rows: Vec<(&'static str, u8)>) -> impl IntoView {
    let points = use_t("c-rmhladder").s("how.s3.colPoints", "Points");
    view! {
        <table class="lxh-table">
            <caption>{caption}</caption>
            <thead>
                <tr>
                    <th scope="col">{first}</th>
                    <th scope="col" class="lxh-num">{points}</th>
                </tr>
            </thead>
            <tbody>
                {rows
                    .into_iter()
                    .map(|(name, value)| {
                        view! {
                            <tr>
                                <th scope="row">{name}</th>
                                <td class="lxh-num">{value}</td>
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        </table>
    }
}

fn ticks(items: Vec<&'static str>) -> impl IntoView {
    view! {
        <ul class="lxh-ticks">{items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}</ul>
    }
}

fn bodies(t: T) -> [AnyView; 7] {
    let [us, title, company, located, apply, req, open] = [
        t.s("how.s3.feed", "The official feed returned it (a plain page that loads: 20)"),
        t.s("how.s3.title2", "The title matches"),
        t.s("how.s3.company", "The page names the company"),
        t.s("how.s3.us", "The location is confirmed in the US"),
        t.s("how.s3.apply", "An apply button or form is present"),
        t.s("how.s3.req", "A requisition ID is present"),
        t.s("how.s3.open", "No closed or “no longer accepting” language"),
    ];
    // In the order of the points they earn, as the React table writes them.
    let evidence = vec![(us, 40), (title, 15), (located, 15), (company, 10), (apply, 10), (req, 5), (open, 5)];
    let relevance = vec![
        (t.s("how.s4.us", "A US role (remote within the US: 15)"), WEIGHTS[0]),
        (t.s("how.s4.program", "Summer analyst (internship, new grad, analyst programme: 25)"), WEIGHTS[1]),
        (t.s("how.s4.target", "A target company"), WEIGHTS[2]),
        (t.s("how.s4.recent", "Posted within 7 days"), WEIGHTS[3]),
        (t.s("how.s4.deadline", "Deadline within 14 days"), WEIGHTS[4]),
        (t.s("how.s4.watch", "On your watchlist"), WEIGHTS[5]),
        (t.s("how.s4.city", "In one of your cities"), WEIGHTS[6]),
    ];
    [
        view! {
            <p>
                {t
                    .s(
                        "how.s1.p1",
                        "Each company on the ladder is tied to the system it hires through. Greenhouse, Lever, Ashby and SmartRecruiters publish job feeds; Workday career sites are read through the same endpoints their own pages call. Anything else gets a careful generic reader.",
                    )}
            </p>
            {ticks(vec![
                t.s("how.s1.li1", "Runs at 11:00 and 23:00 UTC, every day."),
                t.s(
                    "how.s1.li2",
                    "robots.txt is obeyed. A page that refuses readers is kept for a person to check, never scraped.",
                ),
                t.s(
                    "how.s1.li3",
                    "Each source is probed first, so a board that moved or broke is flagged for an admin, not silently emptied.",
                ),
            ])}
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s2.p1",
                        "A classifier reads the title and description for early-career signals — summer analyst, internship, new grad, rotational programme, class of 2027 — and phrases in the title count double. It answers yes, probable, no or unclear, and names the programme type.",
                    )}
            </p>
            <p>
                {t
                    .s(
                        "how.s2.p2",
                        "Seniority subtracts: a VP title loses 60 points, director and principal 50, senior 25, manager 20. A second classifier confirms the role is in the United States, or remote within it.",
                    )}
            </p>
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s3.p1",
                        "Every posting is fetched again and scored on evidence. The points add up to 100; the total decides what the ladder may say about it.",
                    )}
            </p>
            {table(t.s("how.s3.caption", "Evidence and its points"), t.s("how.s3.colEvidence", "Evidence"), evidence)}
            <p>
                {t
                    .s(
                        "how.s3.p2",
                        "85 or more is verified active; 60 to 84 is verified probable; anything lower goes to the review queue. Closed language marks it expired outright, and a failed fetch marks it a broken link.",
                    )}
            </p>
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s4.p1",
                        "Relevance is a score from 0 to 100. The base comes from the job; your boosts come from your settings, and a blocked keyword removes the job from your list entirely.",
                    )}
            </p>
            {table(t.s("how.s4.caption", "Relevance rules"), t.s("how.s4.colRule", "Rule"), relevance)}
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s5.p1",
                        "Listed postings are rechecked on every run. When a board stops showing one, or its page closes, it leaves the board; a posting that no board has shown for 30 days is retired even if its page lingers.",
                    )}
            </p>
            {ticks(vec![
                t.s("how.s5.li1", "Expired: the page says it is closed."),
                t.s("how.s5.li2", "Broken link: the page no longer loads."),
                t.s("how.s5.li3", "Duplicate: the same role listed twice."),
                t.s("how.s5.li4", "Not in the US: confirmed elsewhere."),
                t.s("how.s5.li5", "Needs a person: the evidence was too thin to say."),
            ])}
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s6.p1",
                        "An alert goes out only when a job is verified with at least 75 points, in the US, early-career (yes or probable), above your relevance threshold, free of your blocked keywords, and new to you. Quiet hours hold it until morning.",
                    )}
            </p>
        }
        .into_any(),
        view! {
            <p>
                {t
                    .s(
                        "how.s7.p1",
                        "Everything the evidence could not settle — a search page instead of a posting, a blocked board, a thin match — opens a review task. An admin resolves it, and the health page shows every source that has gone silent.",
                    )}
            </p>
        }
        .into_any(),
    ]
}

fn alert_slip(t: T) -> impl IntoView {
    let rows = [
        t.s("how.alert.c1", "Verified with at least 75 points"),
        t.s("how.alert.c2", "In the United States"),
        t.s("how.alert.c3", "Early-career, yes or probable"),
        t.s("how.alert.c4", "Above your relevance threshold"),
        t.s("how.alert.c5", "None of your blocked keywords"),
        t.s("how.alert.c6", "New to you"),
    ];
    view! {
        <div class="lxh-slip">
            <p class="lxh-slip__head">{t.s("how.alert.head", "An alert goes out when all six hold")}</p>
            <ol>
                {rows
                    .into_iter()
                    .map(|row| view! { <li><span aria-hidden="true">"✓"</span>{row}</li> })
                    .collect_view()}
            </ol>
            <p class="lxh-slip__foot">{t.s("how.alert.quiet", "Quiet hours hold it until morning.")}</p>
        </div>
    }
}

fn review_slip(t: T) -> impl IntoView {
    let rows = [
        (t.s("how.review.reason", "Reason"), t.s("how.review.reasonV", "A search page, not a posting")),
        (t.s("how.review.held", "Held back from"), t.s("how.review.heldV", "the public board, and from alerts")),
        (t.s("how.review.owner", "Resolved by"), t.s("how.review.ownerV", "an admin, who reads it")),
    ];
    view! {
        <div class="lxh-slip lxh-slip--review">
            <p class="lxh-slip__head">{t.s("how.review.head", "Review task")}</p>
            <dl>
                {rows
                    .into_iter()
                    .map(|(term, said)| view! { <div><dt>{term}</dt><dd>{said}</dd></div> })
                    .collect_view()}
            </dl>
        </div>
    }
}

/// The specimen as it is drawn with no script: step 3, the gauge at 100.
fn specimen(t: T) -> impl IntoView {
    let evidence = [
        t.s("how.spec.feed", "Official feed returned it"),
        t.s("how.spec.title", "Title matches"),
        t.s("how.spec.company", "Page names the company"),
        t.s("how.spec.us", "Location confirmed in the US"),
        t.s("how.spec.apply", "Apply button present"),
        t.s("how.spec.req", "Requisition ID present"),
        t.s("how.spec.open", "No closed language"),
    ];
    let weights = [
        t.s("how.spec.w.us", "US role"),
        t.s("how.spec.w.program", "Summer analyst"),
        t.s("how.spec.w.target", "Target company"),
        t.s("how.spec.w.recent", "Posted within 7 days"),
        t.s("how.spec.w.deadline", "Deadline within 14 days"),
        t.s("how.spec.w.watch", "On your watchlist"),
        t.s("how.spec.w.city", "One of your cities"),
    ];
    let names = step_names(t);
    let stamps = [
        (t.s("how.stamp.expired", "Expired"), "rect", -4),
        (t.s("how.stamp.broken", "Broken link"), "round", 3),
        (t.s("how.stamp.duplicate", "Duplicate"), "oct", -2),
        (t.s("how.stamp.notUs", "Not in the US"), "ticket", 4),
        (t.s("how.stamp.person", "Needs a person"), "double", -3),
    ];
    let fields = [
        (t.s("how.spec.f.company", "Company"), t.s("how.spec.v.company", "Northfield Analytics"), ""),
        (t.s("how.spec.f.platform", "Read from"), t.s("how.spec.v.platform", "Greenhouse feed"), ""),
        (t.s("how.spec.f.req", "Requisition"), "R-27-0417", "lxh-mono"),
        (t.s("how.spec.f.where", "Location"), t.s("how.spec.v.where", "Chicago, IL"), ""),
    ];
    view! {
        <div class="lxh-record" data-step="3" data-specimen="">
            <div class="lxh-record__card">
                <p class="lxh-record__tag">
                    <span>{t.s("how.spec.tag", "Specimen")}</span>
                    <span>{t.s("how.spec.invented", "an invented posting")}</span>
                </p>
                <h2 class="lxh-record__role">{t.s("how.spec.role", "Data Analyst Intern, Summer 2027")}</h2>
                <dl class="lxh-fields">
                    {fields
                        .into_iter()
                        .map(|(term, said, class)| {
                            view! {
                                <div>
                                    <dt>{term}</dt>
                                    <dd class=(!class.is_empty()).then_some(class)>{said}</dd>
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
                <div class="lxh-gauge-head">
                    <p class="lxh-step" aria-live="polite">
                        <span class="lxh-step__n">"3/7"</span>
                        <span class="lxh-step__name">{names[2]}</span>
                    </p>
                    <p class="lxh-score" aria-hidden="false">
                        <b>"100"</b>
                        <span>"/100"</span>
                    </p>
                </div>
                <div class="lxh-panes" data-pane="gauge">
                    <div class="lxh-pane lxh-pane--gauge" aria-hidden="false">
                        <div
                            class="lxh-bar"
                            role="img"
                            aria-label=t.s("how.spec.gaugeLabel", "100 points of evidence, drawn in proportion")
                        >
                            {EVIDENCE
                                .into_iter()
                                .enumerate()
                                .map(|(i, points)| {
                                    view! {
                                        <span
                                            class="lxh-seg"
                                            data-mark="2"
                                            style=format!("flex-grow:{points};--i:{i}")
                                        ></span>
                                    }
                                })
                                .collect_view()}
                            <span class="lxh-tick lxh-tick--60"></span>
                            <span class="lxh-tick lxh-tick--85"></span>
                        </div>
                        <div class="lxh-scale" aria-hidden="true">
                            <span class="lxh-scale__60">"60"</span>
                            <span class="lxh-scale__85">"85"</span>
                            <span class="lxh-scale__100">"100"</span>
                        </div>
                        <p class="lxh-verdict">
                            <span data-on="">{t.s("how.spec.verified", "85 and over: verified")}</span>
                            <span>{t.s("how.spec.probable", "60 to 84: probable")}</span>
                            <span>{t.s("how.spec.person", "under 60: to a person")}</span>
                        </p>
                        <ul class="lxh-legend">
                            {evidence
                                .into_iter()
                                .zip(EVIDENCE)
                                .map(|(label, points)| {
                                    view! {
                                        <li data-mark="2">
                                            <i aria-hidden="true"></i>
                                            <span>{label}</span>
                                            <b>{points}</b>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </div>
                    <div class="lxh-pane lxh-pane--rank" aria-hidden="true">
                        <div
                            class="lxh-bar lxh-bar--weights"
                            role="img"
                            aria-label=t.s("how.spec.weightsLabel", "Relevance weights, drawn in proportion")
                        >
                            {WEIGHTS
                                .into_iter()
                                .enumerate()
                                .map(|(i, points)| {
                                    view! {
                                        <span
                                            class="lxh-seg"
                                            data-mark="2"
                                            style=format!("flex-grow:{points};--i:{i}")
                                        ></span>
                                    }
                                })
                                .collect_view()}
                        </div>
                        <ul class="lxh-legend">
                            {weights
                                .into_iter()
                                .zip(WEIGHTS)
                                .map(|(label, points)| {
                                    view! {
                                        <li data-mark="2">
                                            <i aria-hidden="true"></i>
                                            <span>{label}</span>
                                            <b>{format!("+{points}")}</b>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </div>
                    <div class="lxh-pane lxh-pane--stamps" aria-hidden="true">
                        <ul class="lxh-stamps">
                            {stamps
                                .into_iter()
                                .map(|(label, shape, turn)| {
                                    view! {
                                        <li data-shape=shape style=format!("--r:{turn}deg")>
                                            <span>{label}</span>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </div>
                    <div class="lxh-pane lxh-pane--alert" aria-hidden="true">
                        {review_slip(t)}
                    </div>
                </div>
            </div>
            <template data-slip="alert">{alert_slip(t)}</template>
            <template data-slip="review">{review_slip(t)}</template>
            <template data-names="">
                {names.into_iter().map(|name| view! { <span>{name}</span> }).collect_view()}
            </template>
        </div>
    }
}

pub(super) fn how() -> AnyView {
    let t = use_t("c-rmhladder");
    let ids = ["sources", "early-career", "verify", "rank", "recheck", "alerts", "review"];
    view! {
        <div class="lxp-report" data-ground="paper">
            <header class="lxh-head">
                <h1 class="lxh-title">{t.s("how.title", "The stair is built twice a day.")}</h1>
                <p class="lxh-lede">
                    {t
                        .s(
                            "how.lede",
                            "Seven steps between a company’s hiring system and your list. Each one is a rule you can read, with the numbers it uses.",
                        )}
                </p>
                <hr class="lxs-rule" aria-hidden="true" />
            </header>
            <div class="lxh-sheet">
                {specimen(t)}
                <ol class="lxh-obs" aria-label=t.s("how.stepsLabel", "The seven steps of the pipeline")>
                    {ids
                        .into_iter()
                        .zip(step_names(t))
                        .zip(bodies(t))
                        .enumerate()
                        .map(|(i, ((id, title), body))| {
                            view! {
                                <li id=id data-ob=i + 1 class="lxh-ob">
                                    <span class="lxh-ob__n" aria-hidden="true">{i + 1}</span>
                                    <div class="lxh-ob__main">
                                        <h2 class="lxh-ob__title">{title}</h2>
                                        <div class="lxh-ob__body">{body}</div>
                                    </div>
                                </li>
                            }
                        })
                        .collect_view()}
                </ol>
            </div>
            <footer class="lxh-foot">
                <h2 class="lxh-foot__title">{t.s("how.close.title", "See what survived today")}</h2>
                <p class="lxh-foot__line">
                    {t.s("how.close.line", "Every posting on the board has passed all seven steps on its last run.")}
                </p>
                <a href="/rmhladder/jobs" class="lxh-foot__link">
                    {t.s("cta.browse", "Browse verified jobs")}
                </a>
            </footer>
        </div>
    }
    .into_any()
}
