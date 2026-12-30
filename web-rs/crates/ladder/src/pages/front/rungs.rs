//! The seven rungs, as a climbing topo (`RungsPage.tsx`, `RouteDrawing.tsx`).

use leptos::prelude::*;
use site_ui::i18n::{T, use_t};

/// Where each station stands, and the side its tag is on.
const STATIONS: [(i32, i32, i32); 7] =
    [(380, 1170, -1), (640, 1010, 1), (380, 850, -1), (640, 690, 1), (380, 530, -1), (640, 370, 1), (500, 190, 1)];

struct Pitch {
    id: &'static str,
    title: &'static str,
    text: &'static str,
    tool: &'static str,
    to: &'static str,
    stage: &'static str,
    station: &'static str,
}

fn pitches(t: T) -> [Pitch; 7] {
    [
        Pitch {
            id: "not-applied",
            title: t.s("rungs.notApplied.title", "Not applied — the foot of the stair"),
            text: t.s(
                "rungs.notApplied.text",
                "Save anything worth a second look. A saved job sits here with its deadline, so nothing closes while you were deciding.",
            ),
            tool: t.s("rungs.notApplied.tool", "The job board, and Add a job for roles found elsewhere (up to 300)."),
            to: "/rmhladder/jobs",
            stage: t.s("fx.cyl.notApplied", "Not applied"),
            station: t.s("rungs.station.notApplied", "Job board"),
        },
        Pitch {
            id: "planning",
            title: t.s("rungs.planning.title", "Planning — measure the flight"),
            text: t.s(
                "rungs.planning.text",
                "Decide which resume version goes, gather the answers the form will ask for, and find out who you know there.",
            ),
            tool: t.s(
                "rungs.planning.tool",
                "The answer bank and the application packet, in each hiring system’s field order.",
            ),
            to: "/rmhladder/settings",
            stage: t.s("fx.cyl.planning", "Planning"),
            station: t.s("rungs.station.planning", "Answer bank and packet"),
        },
        Pitch {
            id: "applied",
            title: t.s("rungs.applied.title", "Applied — the first landing"),
            text: t.s(
                "rungs.applied.text",
                "Record the date and the version you sent. From here the clock on a first response starts, and Insights counts it.",
            ),
            tool: t.s("rungs.applied.tool", "The pipeline editor: status, dates, notes and the resume version."),
            to: "/rmhladder/pipeline",
            stage: t.s("fx.cyl.applied", "Applied"),
            station: t.s("rungs.station.applied", "Pipeline editor"),
        },
        Pitch {
            id: "networking",
            title: t.s("rungs.networking.title", "Networking — the side stair"),
            text: t.s(
                "rungs.networking.text",
                "A referral moves an application more than another cover letter. Ask a member who works there, or offer one where you do.",
            ),
            tool: t.s(
                "rungs.networking.tool",
                "The referral board, and interview reports from members who sat the same loop.",
            ),
            to: "/rmhladder/referrals",
            stage: t.s("fx.cyl.networking", "Networking"),
            station: t.s("rungs.station.networking", "Referral board"),
        },
        Pitch {
            id: "interviewing",
            title: t.s("rungs.interviewing.title", "Interviewing — the long flight"),
            text: t.s(
                "rungs.interviewing.text",
                "Each interview gets a prep sheet built from the posting: the questions it is likely to bring, sorted by kind, and why each one comes up.",
            ),
            tool: t.s(
                "rungs.interviewing.tool",
                "Prep sheets on the application, and interview dates on your calendar feed.",
            ),
            to: "/rmhladder/pipeline",
            stage: t.s("fx.cyl.interviewing", "Interviewing"),
            station: t.s("rungs.station.interviewing", "Prep sheets"),
        },
        Pitch {
            id: "final-round",
            title: t.s("rungs.finalRound.title", "Final round — the gallery"),
            text: t.s(
                "rungs.finalRound.text",
                "Usually the hardest day and the shortest wait. Note who you met and what was promised about timing.",
            ),
            tool: t.s(
                "rungs.finalRound.tool",
                "Notes and dates on the application; Insights shows how long similar rounds took you.",
            ),
            to: "/rmhladder/insights",
            stage: t.s("fx.cyl.finalRound", "Final round"),
            station: t.s("rungs.station.finalRound", "Notes and dates"),
        },
        Pitch {
            id: "offer",
            title: t.s("rungs.offer.title", "Offer — the light at the top"),
            text: t.s(
                "rungs.offer.text",
                "Write every number down before you answer: base, bonus, sign-on, equity and its vesting, paid time off. Then compare them annualised.",
            ),
            tool: t.s("rungs.offer.tool", "Offer comparison, with the deadline to answer each one."),
            to: "/rmhladder/offers",
            stage: t.s("fx.cyl.offer", "Offer"),
            station: t.s("rungs.station.offer", "Offer comparison"),
        },
    ]
}

/// A switchback: it leaves each station straight up and arrives at the next straight up.
fn segment(i: usize) -> String {
    let ((ax, ay, _), (bx, by, _)) = (STATIONS[i], STATIONS[i + 1]);
    let dy = by - ay;
    // Every step is 160 high, so half of it is whole.
    format!("M{ax} {ay}C{ax} {} {bx} {} {bx} {by}", ay + dy / 2, by - dy / 2)
}

fn drawing(t: T, names: &[&'static str; 7], tools: &[&'static str; 7]) -> impl IntoView + use<> {
    let (names, tools) = (*names, *tools);
    let (start_x, start_y, _) = STATIONS[0];
    let here = t.s("rungs.here", "You are here");
    let off = t.s("rungs.off.title", "Off the ladder");
    view! {
        <svg
            class="lxr-drawing"
            viewBox="0 0 1000 1300"
            preserveAspectRatio="xMidYMid meet"
            role="img"
            aria-label=t
                .s("rungs.drawingLabel", "A topo of the seven rungs: one rope climbing through seven numbered stations")
        >
            <path class="lxr-ground" d=format!("M{} 1262H{}", start_x - 190, start_x + 190)></path>
            <path class="lxr-ground-tick" d=format!("M{start_x} 1262V{}", start_y + 30)></path>
            {(0..6)
                .map(|i| {
                    view! {
                        <g data-rope="">
                            <path class="lxr-rope-case" d=segment(i)></path>
                            <path class="lxr-rope" d=segment(i)></path>
                        </g>
                    }
                })
                .collect_view()}
            <path class="lxr-descent" d="M350 900C290 925 200 930 150 940"></path>
            <path class="lxr-descent-end" d="M150 926V954"></path>
            <rect class="lxr-plate" x="20" y="962" width="244" height="150"></rect>
            <text class="lxr-off-head" x="34" y="1000">{off}</text>
            <text class="lxr-offtxt" x="34" y="1052">{t.s("rungs.off.rejected", "Rejected")}</text>
            <text class="lxr-offtxt" x="34" y="1092">{t.s("rungs.off.withdrawn", "Withdrawn")}</text>
            {STATIONS
                .into_iter()
                .enumerate()
                .map(|(i, (x, y, side))| {
                    let tag = if side < 0 { x - 52 - 290 } else { x + 52 };
                    view! {
                        <g class="lxr-station" data-state=if i == 0 { "here" } else { "ahead" }>
                            <circle class="lxr-st-ring" cx=x cy=y r="44"></circle>
                            <circle class="lxr-st-disc" cx=x cy=y r="34"></circle>
                            <text class="lxr-st-n" x=x y=y + 15 text-anchor="middle">{i + 1}</text>
                            <rect class="lxr-tag" x=tag y=y - 34 width="290" height="68"></rect>
                            <text class="lxr-tag-name" x=tag + 16 y=y - 6>{names[i]}</text>
                            <text class="lxr-tag-tool" x=tag + 16 y=y + 24>{tools[i]}</text>
                        </g>
                    }
                })
                .collect_view()}
            <g transform=format!("translate({start_x} {start_y})") class="lxr-marker">
                <path class="lxr-diamond" d="M0 -24L24 0L0 24L-24 0Z"></path>
                <rect class="lxr-here-bg" x="-62" y="-80" width="124" height="38"></rect>
                <text class="lxr-here" x="0" y="-54" text-anchor="middle">{here}</text>
            </g>
            <g class="lxr-key" transform="translate(640 1062)">
                <rect class="lxr-key-box" width="340" height="190"></rect>
                <text class="lxr-key-head" x="18" y="34">{t.s("rungs.key.title", "Key")}</text>
                <path class="lxr-key-case" d="M18 62H78"></path>
                <path class="lxr-key-ahead" d="M18 62H78"></path>
                <text class="lxr-key-t" x="96" y="68">{t.s("rungs.key.ahead", "Still to climb")}</text>
                <path class="lxr-key-case" d="M18 96H78"></path>
                <path class="lxr-key-done" d="M18 96H78"></path>
                <text class="lxr-key-t" x="96" y="102">{t.s("rungs.key.done", "Climbed")}</text>
                <path class="lxr-key-dash" d="M18 130H78"></path>
                <text class="lxr-key-t" x="96" y="136">{t.s("rungs.key.off", "Off the ladder")}</text>
                <path class="lxr-key-diamond" d="M48 148L60 160L48 172L36 160Z"></path>
                <text class="lxr-key-t" x="96" y="168">{t.s("rungs.key.here", "You are here")}</text>
            </g>
        </svg>
    }
}

pub(super) fn rungs() -> AnyView {
    let t = use_t("c-rmhladder");
    let pitches = pitches(t);
    let names = std::array::from_fn::<_, 7, _>(|i| pitches[i].stage);
    let stations = std::array::from_fn::<_, 7, _>(|i| pitches[i].station);
    let off = [
        (
            t.s("rungs.off.rejected", "Rejected"),
            t.s(
                "rungs.off.rejectedText",
                "Mark it, with the rung it fell from. A rejection after a final round says something different from silence after applying.",
            ),
            t.s(
                "fx.flip.rejectedBack",
                "Insights learns: which rung most of your applications fall from, by programme and source.",
            ),
        ),
        (
            t.s("rungs.off.withdrawn", "Withdrawn"),
            t.s(
                "rungs.off.withdrawnText",
                "You stepped off on purpose: another offer, a better fit, a bad loop. Your outcomes count withdrawals apart from rejections.",
            ),
            t.s(
                "fx.flip.withdrawnBack",
                "Insights learns: that this one was your choice, so it never counts against your response rate.",
            ),
        ),
    ];
    view! {
        <div class="lxp-topo" data-ground="paper" data-topo="">
            <aside class="lxr-panel" aria-label=t.s("rungs.panelLabel", "Route drawing")>
                <hr class="lxs-rule" aria-hidden="true" />
                {drawing(t, &names, &stations)}
                <div class="lxr-strip" aria-hidden="true">
                    <p class="lxr-strip__n">"1"</p>
                    <div class="lxr-strip__body">
                        <p class="lxr-strip__name">{names[0]}</p>
                        <ol class="lxr-strip__dots">
                            {names
                                .into_iter()
                                .enumerate()
                                .map(|(i, name)| {
                                    view! { <li data-state=if i == 0 { "here" } else { "ahead" } data-name=name></li> }
                                })
                                .collect_view()}
                        </ol>
                    </div>
                </div>
                <p class="lxr-credit">{t.s("rungs.credit", "Rock face: Rock051, Lennart Demes, ambientCG, CC0")}</p>
            </aside>
            <div class="lxr-notes">
                <header class="lxr-head">
                    <h1 class="lxr-title">{t.s("rungs.title", "Seven rungs, climbed one at a time.")}</h1>
                    <p class="lxr-lede">
                        {t
                            .s(
                                "rungs.lede",
                                "Your pipeline is a ladder, not a list. Every application stands on one rung, moves up one at a time, and can step off. This is what each rung asks of you, and what the desk gives you there.",
                            )}
                    </p>
                    <hr class="lxs-rule" aria-hidden="true" />
                </header>
                <ol class="lxr-pitches" aria-label=t.s("rungs.stepsLabel", "The seven rungs of the pipeline")>
                    {pitches
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| {
                            view! {
                                <li id=p.id data-pitch=i class="lxr-pitch" data-active=(i == 0).then_some("")>
                                    <span class="lxr-pitch__n" aria-hidden="true">
                                        {i + 1}
                                        <span class="lxr-pitch__here">{t.s("rungs.here", "You are here")}</span>
                                    </span>
                                    <div class="lxr-pitch__body">
                                        <h2 class="lxr-pitch__title">{p.title}</h2>
                                        <p class="lxr-pitch__text">{p.text}</p>
                                        <p class="lxr-pitch__tool">
                                            <span class="lxr-pitch__carry">{t.s("rungs.carry", "You carry")}</span>
                                            <a href=p.to class="lxr-link" data-tool="">{p.tool}</a>
                                        </p>
                                    </div>
                                </li>
                            }
                        })
                        .collect_view()}
                </ol>
                <aside class="lxr-aside">
                    <h2 class="lxr-aside__title">
                        {t.s("fx.note.title", "One rung at a time, and back down if you must")}
                    </h2>
                    <p>
                        {t
                            .s(
                                "fx.note.text",
                                "You can move an application down as well as up: a mis-click, a role reopened, a second round after a final. The ladder keeps the dates of every move.",
                            )}
                    </p>
                </aside>
                <section class="lxr-off" aria-labelledby="lxr-off-title">
                    <h2 id="lxr-off-title" class="lxr-off__title">{t.s("rungs.off.title", "Off the ladder")}</h2>
                    <p class="lxr-off__line">
                        {t.s("rungs.off.line", "Two ways off, both worth recording: they are what Insights learns from.")}
                    </p>
                    <dl class="lxr-off__list">
                        {off
                            .into_iter()
                            .map(|(term, text, learns)| {
                                view! {
                                    <div>
                                        <dt>{term}</dt>
                                        <dd>{text} <span class="lxr-off__learns">{learns}</span></dd>
                                    </div>
                                }
                            })
                            .collect_view()}
                    </dl>
                </section>
                <footer class="lxr-close">
                    <h2 class="lxr-close__title">{t.s("rungs.close.title", "Put your first foot on the stair")}</h2>
                    <p>{t.s("rungs.close.line", "Save a job from the board and it lands on the first rung.")}</p>
                    <div class="lxr-close__actions">
                        <a href="/rmhladder/jobs" class="lxr-btn" data-primary="">
                            {t.s("cta.browse", "Browse verified jobs")}
                        </a>
                        <a href="/rmhladder/pipeline" class="lxr-btn">{t.s("cta.pipeline", "Open your pipeline")}</a>
                    </div>
                </footer>
            </div>
        </div>
    }
    .into_any()
}
