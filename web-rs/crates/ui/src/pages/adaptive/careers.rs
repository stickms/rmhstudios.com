//! /adaptive-intelligence/careers (`pages/CareersPage.tsx`, `careers.css`): the department drawn as one neuron, whose
//! six terminals open their text. `browser/adaptive.rs` opens them; without script every text is shown.

use leptos::prelude::*;

use super::frame::{CAREERS_EMAIL, frame};
use super::kit::{Band, Hero, SectionHead, ai_page, chevron, cta};
use super::{Arbor, data};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::link::Link;
use crate::pages::page::{Answers, Drawn, drawn};

/// The drawing's box, the soma's place in it and the height of the six terminals (`growArbor`'s arguments).
const VB: (f64, f64) = (800.0, 660.0);
const SOMA: (f64, f64, f64) = (104.0, 300.0, 36.0);
const HIRING: &str = "mailto:careers@rmhstudios.com?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence";

/// `encodeURIComponent`.
pub fn component(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                char::from(byte).to_string()
            }
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

struct Role {
    id: &'static str,
    title: &'static str,
    work: &'static str,
    bring: &'static str,
}

fn roles(t: T) -> [Role; 4] {
    [
        Role {
            id: "ledger",
            title: t.s("careers.role.ledger.title", "Founding engineer, Ledger and runtime"),
            work: t.s("careers.role.ledger.work", "Content-addressed storage, the hash-chained record of every run, and the engine that re-executes it and compares outputs."),
            bring: t.s("careers.role.ledger.bring", "Systems programming, storage that has survived production, and strong opinions about reproducible builds."),
        },
        Role {
            id: "numerics",
            title: t.s("careers.role.numerics.title", "Numerics and HPC engineer"),
            work: t.s("careers.role.numerics.work", "Integrators, event-driven schemes, parallel spike exchange and the memory layout that decides how big a network fits on a node."),
            bring: t.s("careers.role.numerics.bring", "You have profiled a simulator on a cluster and can explain why a run was slow in terms of bandwidth, not guesswork."),
        },
        Role {
            id: "modeller",
            title: t.s("careers.role.modeller.title", "Computational neuroscientist"),
            work: t.s("careers.role.modeller.work", "The reference models, the validation statistics and the benchmarks the Emulator is scored against."),
            bring: t.s("careers.role.modeller.bring", "Published network or single-cell models you would defend in review, and the habit of asking what a result would look like if it were wrong."),
        },
        Role {
            id: "neuromorphic",
            title: t.s("careers.role.neuromorphic.title", "Neuromorphic software engineer"),
            work: t.s("careers.role.neuromorphic.work", "Quantisation, partitioning and the toolchain that takes a validated network onto a chip and measures what changed."),
            bring: t.s("careers.role.neuromorphic.bring", "Experience with spiking hardware or its toolchains, and care about the difference between a measured number and a datasheet number."),
        },
    ]
}

/// The neuron: its axon, its tree and a numbered bulb at each of the six tips.
fn neuron(arbor: &Arbor) -> impl IntoView + use<> {
    let (x, y, r) = SOMA;
    let myelin = (0..5)
        .map(|k| {
            view! {
                <rect x=x - 7.0 y=y + r + 22.0 + f64::from(k) * 52.0 width="14" height="34" class="cr-myelin"></rect>
            }
        })
        .collect_view();
    let tree = arbor
        .paths
        .iter()
        .map(|p| {
            view! {
                <path
                    d=p.d.clone()
                    pathLength="1"
                    class=if p.twig { "cr-twig" } else { "cr-edge" }
                    style=format!("stroke-width:{};--d:{}", p.w, p.depth)
                ></path>
            }
        })
        .collect_view();
    let bulbs = arbor
        .tips
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            view! {
                <g class=if i == 0 { "cr-bulb is-on" } else { "cr-bulb" }>
                    {(i == 0).then(|| view! { <circle cx=x cy=y r="27" class="cr-ring"></circle> })}
                    <circle cx=x cy=y r="18" class="cr-dot"></circle>
                    <text x=x y=y + 5.5 text-anchor="middle" class="cr-n">
                        {i + 1}
                    </text>
                </g>
            }
        })
        .collect_view();
    view! {
        <svg viewBox=format!("0 0 {} {}", VB.0, VB.1) aria-hidden="true" focusable="false">
            <g class="cr-axon">
                <path d=format!("M{x} {}V{}", y + r - 4.0, VB.1 - 26.0) class="cr-axon-line"></path>
                {myelin}
                <path
                    d=format!("M{} {}L{x} {}L{} {}", x - 10.0, VB.1 - 30.0, VB.1 - 12.0, x + 10.0, VB.1 - 30.0)
                    class="cr-axon-end"
                ></path>
            </g>
            <g class="cr-tree">{tree}</g>
            <path d=arbor.soma.clone() class="cr-soma"></path>
            {bulbs}
        </svg>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data = data(answers)?;
    let t = use_t("c-rmhtech");
    let roles = roles(t);
    let hire_title = t.s("careers.hire.title", "How we hire");
    let work_title = t.s("careers.work.title", "How we work");
    let role_kind = t.s("careers.kind.role", "Role");
    let note_kind = t.s("careers.kind.note", "Note");
    let terms: Vec<(&str, &str, &str)> = roles
        .iter()
        .map(|r| (r.id, r.title, role_kind))
        .chain([("hire", hire_title, note_kind), ("work", work_title, note_kind)])
        .collect();
    let links = terms
        .iter()
        .zip(&data.arbor.tips)
        .enumerate()
        .map(|(i, (&(id, label, kind), &(_, y)))| {
            view! {
                <li style=format!("--ty:{}%", y / VB.1 * 100.0) class=(i == 0).then_some("is-on")>
                    <a href=format!("#cr-{id}") aria-current=(i == 0).then_some("true")>
                        <span class="cr-term-n" aria-hidden="true">
                            {i + 1}
                        </span>
                        <span class="cr-term-l">
                            <span class="cr-term-k">{kind}</span>
                            <span dir="auto">{label}</span>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let details = roles
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let apply = format!(
                "mailto:{CAREERS_EMAIL}?subject={}",
                component(&format!("Careers — Adaptive Intelligence — {}", r.title))
            );
            view! {
                <article id=format!("cr-{}", r.id) class="cr-detail" data-active=(i == 0).then_some("")>
                    <p class="cr-detail-kind">
                        <span class="cr-detail-n" aria-hidden="true">
                            {format!("{:02}", i + 1)}
                        </span>
                        {role_kind}
                    </p>
                    <h3>{r.title}</h3>
                    <dl>
                        <div>
                            <dt>{t.s("careers.role.work", "The work")}</dt>
                            <dd>{r.work}</dd>
                        </div>
                        <div>
                            <dt>{t.s("careers.role.bring", "You bring")}</dt>
                            <dd>{r.bring}</dd>
                        </div>
                    </dl>
                    <a class="ai-more cr-apply" href=apply>
                        {t.s("careers.role.apply", "Write to us about this role")}
                        {chevron()}
                    </a>
                </article>
            }
        })
        .collect_view();
    let steps = |lines: &[&'static str]| lines.iter().map(|line| view! { <li>{*line}</li> }).collect_view();
    let hire = steps(&[
        t.s("careers.hire.1", "Write to us with something you built and what you would do differently now."),
        t.s("careers.hire.2", "A conversation about it."),
        t.s("careers.hire.3", "A work sample on a real problem from our backlog, sized to take an afternoon."),
        t.s("careers.hire.4", "Meet the team, then a decision."),
    ]);
    let work = steps(&[
        t.s("careers.work.1", "We run our own simulations through the Ledger before we ask anyone else to."),
        t.s("careers.work.2", "Decisions are written down with their reasons, like everything else here."),
        t.s("careers.work.3", "Scientists and engineers sit on the same team and review each other’s work."),
    ]);
    let note = move |id: &'static str, n: &'static str, title: &'static str, list: AnyView| {
        view! {
            <article id=id class="cr-detail">
                <p class="cr-detail-kind">
                    <span class="cr-detail-n" aria-hidden="true">
                        {n}
                    </span>
                    {note_kind}
                </p>
                <h3>{title}</h3>
                {list}
            </article>
        }
    };
    let drawing = neuron(&data.arbor);
    let page = view! {
        <Band ground="paper" width="wide" class="cr-open" labelled_by="ai-h1">
            <Hero
                title=t.s("careers.hero.title", "Careers")
                lede=t.s(
                    "careers.hero.line",
                    "We are hiring founding engineers and scientists to build the simulator, the record and the validation behind a brain on a computer.",
                )
                actions=view! {
                    <a class="ai-btn" href=HIRING>
                        {t.s("were-hiring", "We're hiring")}
                    </a>
                    <a class="ai-more" href="#roles-h">
                        {t.s("careers.hero.roles", "See the roles")}
                        {chevron()}
                    </a>
                }
                    .into_any()
            />
        </Band>
        <Band ground="screen" width="wide" class="cr-band" labelled_by="roles-h">
            <SectionHead
                id="roles-h"
                title=t.s("careers.arbor.title", "One neuron.")
                turn=t.s("careers.arbor.turn", "Six terminals.")
                lede=t.s("careers.arbor.lede", "Four founding roles and two notes on how we hire and how we work.")
            />
            <div class="cr-stage">
                <div class="cr-arbor" data-active="ledger" data-rise="">
                    {drawing}
                    <ol class="cr-terms">{links}</ol>
                </div>
                <div class="cr-details" aria-live="polite">
                    {details}
                    {note("cr-hire", "05", hire_title, view! { <ol class="cr-steps">{hire}</ol> }.into_any())}
                    {note("cr-work", "06", work_title, view! { <ul class="cr-steps cr-steps--dots">{work}</ul> }.into_any())}
                </div>
            </div>
        </Band>
        <Band ground="sheet" width="base" class="cr-close" labelled_by="cr-close-h">
            {cta(
                "cr-close-h",
                t.s("careers.close.line", "Help build a brain you can check."),
                Some(t.s("hiring-note", "Hiring founding engineers.")),
                view! {
                    <a class="ai-btn cr-mail" href=HIRING dir="ltr">
                        {CAREERS_EMAIL}
                    </a>
                    <Link to="/adaptive-intelligence/method" class="ai-more">
                        {t.s("careers.close.method", "Read how we validate")}
                        {chevron()}
                    </Link>
                },
            )}
        </Band>
    };
    drawn(frame(&data, "careers", ai_page("careers", "cr", page)))
}
