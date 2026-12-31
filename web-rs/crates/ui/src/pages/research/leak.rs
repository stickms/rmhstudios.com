//! /rmh-research/reports/feature-leak (`components/covid/CovidPage.tsx`): the report "Feature Leak". Its words are the
//! page's own and are fiction, as React's file says; no real person is named in it.

use leptos::prelude::*;

use super::reports::{contents, contents_act};
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};

/// The city blocks of the map: a fixed-seed generator in the same floating arithmetic as React's, so both draw one map.
fn blocks() -> impl IntoView {
    let mut seed = 20260417.0_f64;
    let mut rnd = move || {
        seed = (seed * 1_103_515_245.0 + 12345.0) % 2_147_483_648.0;
        seed / 2_147_483_648.0
    };
    let mut out = Vec::new();
    for col in -2..20 {
        for row in -2..12 {
            if rnd() < 0.2 {
                continue;
            }
            let wide = rnd() < 0.18;
            let w = if wide { 110.0 + rnd() * 80.0 } else { 34.0 + rnd() * 62.0 };
            let h = 24.0 + rnd() * 66.0;
            let x = f64::from(col) * 96.0 + rnd() * 22.0;
            let y = f64::from(row) * 78.0 + rnd() * 20.0;
            let o = 0.04 + rnd() * 0.2;
            out.push(view! { <rect x=x y=y width=w height=h opacity=o></rect> });
        }
    }
    out.collect_view()
}

fn map() -> impl IntoView {
    view! {
        <svg class="pp-leak-map" viewBox="0 0 1600 720" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
            <rect class="pp-leak-map-ground" width="1600" height="720"></rect>
            <path class="pp-leak-map-water" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760 L1600 760 L1600 -40 Z"></path>
            <path class="pp-leak-map-shore" d="M980 -40 C900 140 860 300 900 460 C930 590 1010 660 1060 760"></path>
            <g class="pp-leak-map-blocks" transform="rotate(-7 800 360)">{blocks()}</g>
            <line class="pp-leak-map-route" x1="416" y1="173" x2="1120" y2="533"></line>
            <circle class="pp-leak-map-pin" cx="416" cy="173" r="15"></circle>
            <circle class="pp-leak-map-pin" cx="1120" cy="533" r="15"></circle>
        </svg>
    }
}

fn em(before: &'static str, inner: &'static str, after: &'static str) -> AnyView {
    view! { {before}" "<em>{inner}</em>{after} }.into_any()
}

/// A numbered row with its number or year in the margin.
fn row(n: impl IntoView + 'static, children: impl IntoView + 'static) -> AnyView {
    view! { <li><span class="pp-row-n">{n}</span><div>{children}</div></li> }.into_any()
}

fn ordered(rows: Vec<AnyView>) -> AnyView {
    view! { <ol class="pp-rows pp-rows--numbered">{rows}</ol> }.into_any()
}

/// Evidence as a record: the term in the margin, its paragraphs in the text column.
fn evidence(items: Vec<(&'static str, Vec<AnyView>)>) -> impl IntoView {
    kit::facts(
        items
            .into_iter()
            .map(|(term, body)| {
                let body = body.into_iter().map(|p| view! { <p>{p}</p> }).collect_view();
                kit::Fact {
                    label: term.to_owned(),
                    value: view! { <div class="pp-leak-body">{body}</div> }.into_any(),
                    copy: None,
                    typed: false,
                }
            })
            .collect(),
    )
}

fn record(t: T) -> Vec<(&'static str, Vec<AnyView>)> {
    let p = |text: &'static str| text.into_any();
    vec![
        (t.s("lk-rec-1-term", "Exit interviews"), vec![p(t.s("lk-rec-1-body", "Nine of them, each one cordial, each one ending with “I’m not allowed to say where.” Transcripts retained; names withheld, because the people are not the story and never were."))]),
        (t.s("lk-rec-2-term", "The farewell cake"), vec![p(t.s("lk-rec-2-body", "Photographed for morale purposes on the Thursday in question. The photograph is timestamped, and it is the only exhibit in this file we are genuinely proud of."))]),
        (
            t.s("lk-rec-3-term", "Stylesheet diff"),
            vec![view! { {t.s("lk-rec-3-a", "Ours and theirs, compared line by line.")}" "<b>{t.s("lk-rec-3-b", "Forty-one per cent")}</b>" "{t.s("lk-rec-3-c", "of their custom-property names match ours, including the one we spelled wrong and never fixed, because fixing it would have broken four pages.")} }.into_any()],
        ),
        (
            t.s("lk-rec-4-term", "Deleted screenshots"),
            vec![view! { {t.s("lk-rec-4-a", "Four build screenshots, posted publicly in the autumn, showing our empty-state copy still in frame:")}" "<em>{t.s("lk-rec-4-b", "“Nothing here yet. That is not a bug, it is an invitation.”")}</em> }.into_any(), p(t.s("lk-rec-4-c", "All four have since been removed. We note this without further comment, in the way people say “without further comment” when they intend the comment to be obvious."))],
        ),
        (t.s("lk-rec-5-term", "The off-by-one"), vec![p(t.s("lk-rec-5-body", "Both character counters permit one grapheme more than they advertise, and both fail on the same emoji. A defect is not a good idea that two teams can independently have. It is a fingerprint."))]),
        (t.s("lk-rec-6-term", "No litigation"), vec![p(t.s("lk-rec-6-body", "We are a personal web platform with a coin economy and eighteen browser games. Litigation is not on the roadmap. A page was on the roadmap. This is the page."))]),
    ]
}

fn elsewhere(t: T) -> Vec<(&'static str, Vec<AnyView>)> {
    [
        (t.s("lk-else-1-term", "Checkmark mandates"), t.s("lk-else-1-body", "Verification was quietly reassigned from “who you are” to “whose card is on file”, and the public was told this was democratisation. Ours stays free, unpurchasable, and boring, which is the entire job description of verification.")),
        (t.s("lk-else-2-term", "Rate limits"), t.s("lk-else-2-body", "Users were instructed to stand six hundred posts apart for their own protection. The measure appeared overnight, had no author, and was withdrawn without explanation, the three reliable properties of a policy nobody modelled.")),
        (t.s("lk-else-3-term", "The API lockdown"), t.s("lk-else-3-body", "An ecosystem of clients, researchers, and hobby projects was shut in overnight at a price set to make a point. We shipped a scoped developer API instead: keys anyone can request, quotas printed on the page, no negotiation.")),
        (t.s("lk-else-4-term", "Algorithmic suppression"), t.s("lk-else-4-body", "Reach was throttled for posts pointing anywhere else, and the throttle was denied while it was running. Our feed ranks a link away from us exactly as it ranks a link toward us. That is not generosity. It is the floor.")),
        (t.s("lk-else-5-term", "The rebrand"), t.s("lk-else-5-body", "A bird with fifteen years of public recognition was retired in favour of a single letter that was already somebody else’s trademark, twice. Our name is four syllables and still says what the thing is.")),
        (t.s("lk-else-6-term", "Suppression of dissent"), t.s("lk-else-6-body", "The accounts cataloguing all of this were quote-posted into the ground by the account with the most followers on the platform. This page has no followers. It will simply continue to be here.")),
    ]
    .into_iter()
    .map(|(term, body)| (term, vec![body.into_any()]))
    .collect()
}

fn origin(t: T, label: &str) -> AnyView {
    let claims = [
        em(t.s("lk-case-1a", "The product possesses a design characteristic that is"), t.s("lk-case-1b", "not found in nature"), t.s("lk-case-1c", ", a three-degree card rake that no team has ever arrived at on its own.")),
        em(t.s("lk-case-2a", "Data shows that all seventeen affected features stem from"), t.s("lk-case-2b", "a single introduction into their codebase"), t.s("lk-case-2c", ". This runs contrary to previous copycat episodes, where there were multiple spillover events.")),
        view! { <em>{t.s("lk-case-3a", "San Francisco is home to the industry’s foremost engagement laboratory")}</em>{t.s("lk-case-3b", ", which has a history of conducting gain-of-function retention research at inadequate design-safety levels.")} }.into_any(),
        em(t.s("lk-case-4a", "Engineers at that laboratory were"), t.s("lk-case-4b", "shipping RMH-like symptoms in the autumn of last year"), t.s("lk-case-4c", ", months before any of it was announced.")),
        em(t.s("lk-case-5a", "By nearly all measures of design, if there were evidence of independent origin"), t.s("lk-case-5b", "it would have already surfaced"), t.s("lk-case-5c", ". But it hasn’t.")),
    ];
    let claims = claims
        .into_iter()
        .zip(["A", "B", "C", "D", "E"])
        .map(|(claim, n)| row(n, view! { <p class="pp-leak-fact">{claim}</p> }))
        .collect();
    let pins = [
        ("26%", "24%", t.s("lk-pin-ours", "RMH Studios, 4th floor")),
        ("70%", "74%", t.s("lk-pin-theirs", "The other platform, 11th floor")),
        ("48%", "49%", t.s("lk-pin-miles", "0.4 miles")),
    ];
    let departures = [
        (0, Some(11), t.s("lk-team-1", "Radial shell")),
        (140, Some(11), t.s("lk-team-2", "Card wheel")),
        (152, Some(11), t.s("lk-team-3", "Coin economy")),
        (171, Some(11), t.s("lk-team-4", "Sign-in")),
        (178, None, t.s("lk-team-5", "Composer")),
        (236, None, t.s("lk-team-6", "Community theming")),
        (274, None, t.s("lk-team-7", "Feed ranking")),
        (318, None, t.s("lk-team-8", "Games")),
        (365, None, t.s("lk-team-9", "Platform")),
    ];
    let departures = departures
        .into_iter()
        .enumerate()
        .map(|(i, (day, floor, team))| {
            let day = t.with("lk-nine-day", "Day {{n}}", &[("n", &day)]).into_owned();
            let floor = match floor {
                Some(n) => t.with("lk-nine-floor", "Floor {{n}}", &[("n", &n)]).into_owned(),
                None => t.s("lk-nine-undisclosed", "Floor not disclosed").to_owned(),
            };
            let line = [day, floor, t.s("lk-nine-withheld", "Name withheld").to_owned()].join(" · ");
            row(
                format!("E-0{}", i + 1),
                view! {
                    <p class="pp-leak-team">{team}</p>
                    <p class="pp-leak-typed">{line}" "<span class="pp-leak-redact" aria-hidden="true"></span></p>
                },
            )
        })
        .collect();
    let content = view! {
        <p class="pp-leak-note">{t.s("lk-label-exhibits", "Exhibits A to F")}</p>
        <p class="pp-leak-intro">{t.s("lk-origin-a", "The “Convergent Evolution” design review, cited repeatedly by their communications team and the trade press to discredit the leak theory, was commissioned by the platform under review to push the preferred narrative that the resemblance")}" "<em>{t.s("lk-origin-b", "arose naturally")}</em>{t.s("lk-origin-c", ".")}</p>
        {ordered(claims)}
        <figure class="pp-leak-plate">
            <div class="pp-leak-mat" dir="ltr">
                {map()}
                {pins
                    .iter()
                    .enumerate()
                    .map(|(i, (x, y, _))| view! {
                        <span class="pp-leak-chip" style=format!("left:{x};top:{y}") aria-hidden="true">{i + 1}</span>
                    })
                    .collect_view()}
            </div>
            <ol class="pp-leak-key">{pins.iter().map(|(_, _, label)| view! { <li>{*label}</li> }).collect_view()}</ol>
            <figcaption><b>{t.s("lk-exhibit-f", "Exhibit F")}</b>" "{t.s("lk-exhibit-f-cap", "Proximity of the two offices. The Office notes that this is walking distance, and that people walk.")}</figcaption>
        </figure>
        <div class="pp-leak-nine">
            <h3 class="pp-leak-h3">{t.s("lk-nine-h", "Nine departures")}</h3>
            <p>{t.s("lk-nine-note", "Names withheld, because the people are not the story and never were.")}</p>
            <p><b>"5"</b>" "{t.s("lk-nine-tally", "of the nine left inside the first six months, four of them for the same floor.")}</p>
            {ordered(departures)}
        </div>
    };
    kit::part(label, "origin", true, content)
}

fn chronology(t: T, label: &str) -> AnyView {
    let beats = [
        (t.s("lk-chron-1-day", "Day 0"), t.s("lk-chron-1-title", "Index case"), t.s("lk-chron-1-body", "A senior front-end engineer on the radial shell team accepts an offer from a company that, at the time, did not have a design system. We wished them well. We still do. We simply also kept a calendar.")),
        (t.s("lk-chron-2-day", "Day 1 – 89"), t.s("lk-chron-2-title", "Incubation"), t.s("lk-chron-2-body", "No outward symptoms. Two commits to a private repository named north-star-v2, a name chosen by somebody who has never had to explain a name to a court.")),
        (t.s("lk-chron-3-day", "Day 90"), t.s("lk-chron-3-title", "First symptoms"), t.s("lk-chron-3-body", "A rounded corner appears where a square corner had been for eleven years. Nobody on their design team claims it. Nobody on ours is surprised.")),
        (t.s("lk-chron-4-day", "Day 140"), t.s("lk-chron-4-title", "Community spread"), t.s("lk-chron-4-body", "Four more engineers depart inside six weeks, three of them to the same floor of the same building. Recruiters call this “the market”. We call it the market, on our floor, holding our floor plan.")),
        (t.s("lk-chron-5-day", "Day 210"), t.s("lk-chron-5-title", "Sustained transmission"), t.s("lk-chron-5-body", "The radial hub ships under a different name with a different easing curve. It has the same defect, a one-frame flash on first open that only occurs if you copied the animation instead of writing it.")),
        (t.s("lk-chron-6-day", "Day 400"), t.s("lk-chron-6-title", "Endemic"), t.s("lk-chron-6-body", "Their onboarding now teaches our gestures to people who have never heard of us. That is the clinical definition of endemic. It is also the commercial definition of losing.")),
    ];
    let beats = beats
        .into_iter()
        .map(|(day, title, body)| row(day, view! { <h3 class="pp-leak-h3">{title}</h3><p>{body}</p> }))
        .collect();
    let content = view! {
        <p class="pp-leak-note">{t.s("lk-label-dates", "Six dates")}</p>
        <p class="pp-leak-intro">{t.s("lk-chron-a", "This is not a complaint about a person. People are allowed to leave, and the ones who left were excellent, which is precisely why the transfer took so well. It is a complaint about")}" "<b>{t.s("lk-chron-b", "a timeline")}</b>{t.s("lk-chron-c", ".")}</p>
        {ordered(beats)}
    };
    kit::part(label, "chronology", true, content)
}

fn ledger(t: T, label: &str) -> AnyView {
    let rows = [
        (
            t.s("lk-led-1-feature", "Radial navigation hub"),
            t.s("lk-led-1-ours", "Mar 2024"),
            t.s("lk-led-1-theirs", "Nov 2024"),
            t.s("lk-led-1-gap", "8 months"),
        ),
        (
            t.s("lk-led-2-feature", "Card-wheel timeline"),
            t.s("lk-led-2-ours", "Jun 2024"),
            t.s("lk-led-2-theirs", "Feb 2025"),
            t.s("lk-led-2-gap", "8 months"),
        ),
        (
            t.s("lk-led-3-feature", "Coin economy with tipping"),
            t.s("lk-led-3-ours", "Sep 2023"),
            t.s("lk-led-3-theirs", "Aug 2025"),
            t.s("lk-led-3-gap", "23 months"),
        ),
        (
            t.s("lk-led-4-feature", "Long-form composer"),
            t.s("lk-led-4-ours", "Jan 2024"),
            t.s("lk-led-4-theirs", "Jun 2024"),
            t.s("lk-led-4-gap", "5 months"),
        ),
        (
            t.s("lk-led-5-feature", "Passkey-first sign-in"),
            t.s("lk-led-5-ours", "Feb 2025"),
            t.s("lk-led-5-theirs", "Oct 2025"),
            t.s("lk-led-5-gap", "8 months"),
        ),
        (
            t.s("lk-led-6-feature", "Per-community theming"),
            t.s("lk-led-6-ours", "Nov 2024"),
            t.s("lk-led-6-theirs", "Jul 2025"),
            t.s("lk-led-6-gap", "8 months"),
        ),
        (
            t.s("lk-led-7-feature", "Off-by-one in the character counter"),
            t.s("lk-led-7-ours", "Apr 2024"),
            t.s("lk-led-7-theirs", "Apr 2025"),
            t.s("lk-led-7-gap", "identical"),
        ),
    ];
    let count = rows.len();
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (feature, ours, theirs, gap))| {
            // The last row's interval is the finding.
            let gap = if i + 1 == count { view! { <b>{gap}</b> }.into_any() } else { gap.into_any() };
            vec![feature.into_any(), ours.into_any(), theirs.into_any(), gap]
        })
        .collect();
    let columns = [
        t.s("lk-th-feature", "Feature"),
        t.s("lk-th-ours", "RMH Studios"),
        t.s("lk-th-theirs", "The other platform"),
        t.s("lk-th-gap", "Interval"),
    ];
    let content = view! {
        <p class="pp-leak-note">{t.s("lk-label-rows", "Seven rows")}</p>
        <p class="pp-leak-intro">{t.s("lk-ledger-intro", "Ship dates, both platforms, in the order the Office received them. The full ledger runs to seventeen rows and is available to anyone who asks.")}</p>
        {kit::table(t.s("lk-ledger-cap", "The Office draws no conclusion from rows one through six. It draws its entire conclusion from row seven."), &columns, &[false; 4], rows)}
    };
    kit::part(label, "ledger", true, content)
}

fn cover_up(t: T, label: &str) -> AnyView {
    let content = view! {
        <p class="pp-leak-note">{t.s("lk-label-review", "One review")}</p>
        <div class="pp-prose">
            <figure>
                <blockquote>{t.s("lk-cover-quote", "“The resemblance is best understood as convergent evolution. Two teams solved the same problem and arrived independently at the same shape.”")}</blockquote>
                <figcaption>{t.s("lk-cover-cap", "An independent design review, commissioned by the platform under review, published in a journal the platform advertises in, written by three authors whose acknowledgements thank the platform.")}</figcaption>
            </figure>
            <p>
                <b>{t.s("lk-cover-a", "Convergent evolution does not copy the comment.")}</b>" "{t.s("lk-cover-b", "Line 41 of their stylesheet, as shipped, reads")}" "<code>"/* TODO: ask design why 3deg */"</code>
                {t.s("lk-cover-c", ". We know why. We wrote the question, we wrote the TODO, and we never answered it either, but at least when we ask design, design is down the hall.")}
            </p>
        </div>
    };
    kit::part(label, "coverup", false, content)
}

fn finding(t: T, label: &str) -> AnyView {
    let fact = |label: &'static str, value: &'static str, typed| kit::Fact {
        label: label.to_owned(),
        value: value.into_any(),
        copy: None,
        typed,
    };
    let content = view! {
        <h3 class="pp-leak-h3">{t.s("lk-finding-h", "A lab-adjacent incident remains the most likely origin")}</h3>
        <div class="pp-prose">
            <p>{t.s("lk-finding-p1a", "On the balance of the evidence, the Office concludes that the departure of nine people who knew where everything was is the most probable origin of the product now shipping as X.")}" "<b>{t.s("lk-finding-p1b", "A natural origin cannot be excluded.")}</b>" "{t.s("lk-finding-p1c", "It has simply never been observed.")}</p>
            <p>{t.s("lk-finding-p2", "The Office recommends no action. The features are out, the gestures are taught, and the only remedy available to a platform in our position is to keep shipping things worth taking.")}</p>
        </div>
        <div class="pp-actline">
            {kit::act("/".to_owned(), t.s("lk-act-copied", "See what they copied"), false)}
            {kit::act("/design".to_owned(), t.s("lk-act-design", "Read the design language"), false)}
        </div>
        {kit::facts(vec![
            fact(t.s("lk-meta-issued", "Issued"), t.s("lk-issued-date", "30 July 2026"), false),
            fact(t.s("lk-meta-case", "Case no."), "RMH-OPI-2026-0417", true),
            fact(t.s("lk-meta-class", "Classification"), t.s("lk-meta-class-v", "Unrestricted"), false),
            fact(t.s("lk-meta-peer", "Peer review"), t.s("lk-meta-peer-v", "None sought"), false),
        ])}
    };
    kit::part(label, "finding", false, content)
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = words();
    let parts = [
        ("origin", t.s("lk-part-origin", "The Origin")),
        ("chronology", t.s("lk-part-chronology", "Chronology")),
        ("ledger", t.s("lk-part-ledger", "The Ledger")),
        ("coverup", t.s("lk-part-coverup", "The Cover-Up")),
        ("record", t.s("lk-part-record", "The Record")),
        ("finding", t.s("lk-part-finding", "Findings")),
    ];
    let figures = [
        ("01", t.s("lk-fig-1", "index case, one departing engineer, one Thursday afternoon")),
        ("17", t.s("lk-fig-2", "RMH features that surfaced on a rival platform within nine months")),
        ("09", t.s("lk-fig-3", "staff who left for a company that had never heard of us")),
        ("00", t.s("lk-fig-4", "citations, credits, or thank-you notes received to date")),
    ];
    let figures: Vec<AnyView> = figures
        .into_iter()
        .map(|(figure, label)| row(view! { <bdi dir="ltr">{figure}</bdi> }, view! { <p>{label}</p> }))
        .collect();
    let placard = kit::record(kit::Record {
        kind: t.s("pp-report-kind", "Report").to_owned(),
        title: t.s("lk-title", "Feature Leak").to_owned(),
        lines: vec![view! { {t.s("lk-lede-a", "The true origins of")}" "<em>{t.s("lk-lede-b", "X")}</em> }.into_any()],
        typed: Some(
            t.s("lk-typed", "Case RMH-OPI-2026-0417 · Office of Platform Integrity · Issued 30 July 2026").into_any(),
        ),
        actions: Some(contents_act()),
        ..kit::Record::default()
    });
    let exhibits = view! {
        <p class="pp-leak-note">{t.s("lk-label-exhibits-six", "Six exhibits")}</p>
        {evidence(record(t))}
    };
    let out_of_remit = view! {
        <p class="pp-leak-note">{t.s("lk-label-remit", "Out of remit")}</p>
        <p class="pp-leak-intro">{t.s("lk-else-intro", "The Office’s remit is the leak. But a finding of this kind is traditionally an opportunity, and we are told it would be strange not to take it.")}</p>
        {evidence(elsewhere(t))}
    };
    drawn(frame(
        Sheet::new("leak"),
        kit::body((
            placard,
            contents(&parts),
            kit::part(
                t.s("lk-figures-aria", "Key figures"),
                "figures",
                true,
                view! { <ul class="pp-rows pp-rows--numbered">{figures}</ul> },
            ),
            origin(t, parts[0].1),
            chronology(t, parts[1].1),
            ledger(t, parts[2].1),
            cover_up(t, parts[3].1),
            kit::part(parts[4].1, "record", true, exhibits),
            kit::part(t.s("lk-part-else", "And Everything Else"), "else", true, out_of_remit),
            finding(t, parts[5].1),
        )),
    ))
}
