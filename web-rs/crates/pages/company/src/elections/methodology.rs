//! /elections/methodology (`site/MethodologyPage.tsx`): a chain of custody in five links, then what each figure means.
//! The figures in the words are the code's own constants: change them there and here together. The string is drawn
//! along as the reader scrolls (`browser/elections.rs`); as sent, and under Still, it is drawn whole.

use leptos::prelude::*;

use super::{Live, chrome, edition_head};
use crate::address::href;
use crate::i18n::use_t;

const STRING: &str = "M12 11 C12 28 3 40 12 72 S21 104 12 136 S3 168 12 200 S21 232 12 264 S3 296 12 328";

pub fn body(live: &Live) -> impl IntoView + use<> {
    let t = use_t("c-elections");
    let chain = [
        ("chain-feed", t.s("site.method.feed.title", "The results feed"), t.s("site.method.feed.body", "One free public results page per office per election day (President, Senate, House, Governors), the same data a national newsroom publishes. We read it, we do not scrape a page: the adapter turns each race into one shape (candidates, votes, share, expected vote in, rating, call) and nothing above it knows which feed it came from."), t.s("site.method.line.feed", "Taken from the free public feed, one page per office")),
        ("chain-server", t.s("site.method.server.title", "Our server"), t.s("site.method.server.body", "Every viewer shares one upstream request (single-flight). The copy is kept 20 seconds while votes are coming in and 5 minutes otherwise. If the feed fails mid-count we keep serving the last good snapshot rather than blanking the board; a 404 for an office means its ballots are not published yet, and the page says so."), t.s("site.method.line.server", "Held 20 seconds while counting, 5 minutes after")),
        ("chain-check", t.s("site.method.check.title", "The cross-check"), t.s("site.method.check.body", "Where a state election board publishes its own count (today North Carolina’s State Board of Elections), we set it beside the feed race by race. Within 1.5 points per candidate the two agree; past that the race card says they differ, so you know to wait."), t.s("site.method.line.check", "Counts agree within 1.5 points per candidate")),
        ("chain-events", t.s("site.method.events.title", "Events"), t.s("site.method.events.body", "Each new snapshot is compared with the last. What changed becomes an event: a call, a flip, a lead change, polls closing, a chamber clinched, a headline. Event ids are deterministic, so two servers that see the same change publish the same id and you never see it twice. They stream to the ticker, the newswire and the Briefing Room."), t.s("site.method.line.events", "The same change always gets the same id")),
        ("chain-screen", t.s("site.method.screen.title", "Your screen"), t.s("site.method.screen.body", "This site asks for a fresh snapshot every 20 seconds on election night and every 5 minutes otherwise, once, for every page you open: moving from the map to the races does not start a second poll. When an event arrives the board refreshes within 4 seconds instead of waiting for the next poll."), t.s("site.method.line.screen", "Asked every 20 seconds on the night, once for all pages")),
    ];
    let foot = t.s("site.method.tagFoot", "Five links, count to screen");
    let knots = chain
        .iter()
        .enumerate()
        .map(|(i, (id, title, ..))| {
            view! {
                <li>
                    <a href=format!("#{id}") data-knot="true" data-on="">
                        <span class="mt-knot" aria-hidden="true">{i + 1}</span>
                        <span class="mt-tag__lab">{*title}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let steps = chain
        .into_iter()
        .enumerate()
        .map(|(i, (id, title, text, line))| {
            let heading = format!("{id}-h");
            let labelled = heading.clone();
            view! {
                <li id=id class="mt-step" aria-labelledby=labelled>
                    <span class="mt-n" aria-hidden="true">{i + 1}</span>
                    <div class="mt-step__body">
                        <h2 id=heading>{title}</h2>
                        <p>{text}</p>
                        <p class="mt-stamp">
                            <span class="el-sr">{t.s("site.method.lineLabel", "Custody line")} ": "</span>
                            {line}
                        </p>
                    </div>
                </li>
            }
        })
        .collect_view();

    let defs = |number: &'static str, items: [(&'static str, &'static str); 3]| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, (term, text))| {
                view! {
                    <div>
                        <dt>
                            <span aria-hidden="true">{format!("{number}.{}", i + 1)}</span>
                            " "
                            {term}
                        </dt>
                        <dd>{text}</dd>
                    </div>
                }
            })
            .collect_view()
    };
    let swing = defs("7", [
        (t.s("site.method.swing.dt", "Swing from 2024"), t.s("site.method.swing.dd", "The free feed keeps only recent years, so the baseline is the 2024 vote: the state’s presidential margin for a Senate or governor race, the same district’s House margin for a House race. It says where that electorate stood, not that this is a rematch.")),
        (t.s("site.method.ratings.dt", "Ratings"), t.s("site.method.ratings.dd", "Solid, likely, lean or toss-up, as the feed publishes them before the night. Before any votes, a hemicycle with no current tally is drawn from the seats not up plus these ratings, and labelled “projected from race ratings”.")),
        (t.s("site.method.control.dt", "Control"), t.s("site.method.control.dd", "A party controls a body once its seats, held and won, reach the number needed (51 in the Senate, 218 in the House, 270 electoral votes). Where the feed gives no tally we count only races called so far and say so.")),
    ]);
    let grade = defs("8", [
        (t.s("site.method.grade.dt", "Your grade"), t.s("site.method.grade.dd", "Each race you paint for a party scores once it is called: right or wrong. Accuracy is right ÷ (right + wrong). Toss-ups and blanks are abstentions and never count against you. Your map lives in your browser and in the share link, never in our database.")),
        (t.s("site.method.league.dt", "League ranks"), t.s("site.method.league.dd", "Most correct calls first; ties break on fewest wrong. Equal scores share a rank. No coins are involved.")),
        (t.s("site.method.markets.dt", "Coin markets"), t.s("site.method.markets.dd", "Trading closes at noon Eastern on Election Day, before the first polls close. A market settles no earlier than noon the day after, and only when its outcome is mathematically decided; anything ambiguous stays open and is retried.")),
    ]);
    let limits = [
        t.s("site.method.limits.l1", "The feed is unofficial and can lag or differ from a state’s own tally. Your state election office is the authority."),
        t.s("site.method.limits.l2", "Primaries, runoffs and specials appear only where a government feed covers that day."),
        t.s("site.method.limits.l3", "The map gives every state an equal tile: it shows where races are, not how many people live there."),
        t.s("site.method.limits.l4", "Headlines on the wire are other outlets’ reporting, linked as published."),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, text)| {
        view! {
            <li>
                <span aria-hidden="true">{format!("10.{}", i + 1)}</span>
                <p>{text}</p>
            </li>
        }
    })
    .collect_view();

    let clause = |number: &'static str, title: &'static str| {
        view! {
            <h3 id=title_id(number)>
                <span class="mt-cl-n" aria-hidden="true">{number}</span>
                {title}
            </h3>
        }
    };
    let param = live.cycle.param();
    let csv = href("/api/elections/races.csv", &[("cycle", Some(&param))]);
    let public = href("/api/elections/public", &[("cycle", Some(&param))]);
    let now = t.s("site.method.tagNow", "Link {{n}} of 5");

    view! {
        <div class="pg" data-page="methodology">
            <div class="pg__in">
                {edition_head(live, t.s("site.nav.methodology", "Method"))}
                <header class="mt-head">
                    <h1>{t.s("site.method.title1", "How we")} " " <em>{t.s("site.method.title2", "count")}</em></h1>
                    <p class="mt-lede">{t.s("site.method.lede", "Five links from the count to your screen, then what every figure on this site means. RMH Elections reports other people’s counts; it never makes a call of its own.")}</p>
                </header>
                <div class="mt-chain">
                    <div class="mt-tag" data-el-chain=now data-foot=foot>
                        <span class="mt-tag__eyelet" aria-hidden="true"></span>
                        <nav class="mt-tag__chain" aria-label=t.s("site.method.tagNav", "Jump to a link in the chain")>
                            <svg class="mt-tag__string" viewBox="0 0 24 340" aria-hidden="true" focusable="false">
                                <path d=STRING class="mt-tag__guide" />
                                <path d=STRING class="mt-tag__twine" data-string="true" />
                            </svg>
                            <ol>{knots}</ol>
                        </nav>
                        <p class="mt-tag__now" data-now="true" aria-hidden="true">{foot}</p>
                    </div>
                    <ol id="mt-steps" class="mt-steps" aria-label=t.s("site.method.chain", "From the count to your screen")>{steps}</ol>
                </div>
                <section class="mt-form" aria-labelledby="mt-form-h">
                    <h2 id="mt-form-h" class="mt-form__title">{t.s("site.method.defs", "What the figures mean")}</h2>
                    <article id="calls" class="mt-clause" aria-labelledby="calls-h">
                        {clause("6", t.s("site.method.calls.title", "What a call means"))}
                        <div class="mt-clause__body">
                            <p>{t.s("site.method.calls.p1", "A call is a projection by the feed’s race-calling desk (the Associated Press) that one candidate will win once every ballot is counted. It is not a certification: states certify weeks later, and recounts and litigation happen after that. Where no desk calls a race, a final official count can settle it by rule, and the race card names which.")}</p>
                            <p>{t.s("site.method.calls.p2", "“Expected vote in” is the feed’s estimate of how much of the eventual total has been counted, not the share of precincts reporting. Mail ballots counted late can move a margin long after midnight, and in different directions in different states.")}</p>
                        </div>
                    </article>
                    <article id="swing" class="mt-clause" aria-labelledby="swing-h">
                        {clause("7", t.s("site.method.swing.title", "Swing, ratings and the chambers"))}
                        <dl class="mt-clause__body mt-defs">{swing}</dl>
                    </article>
                    <article id="predictor" class="mt-clause" aria-labelledby="predictor-h">
                        {clause("8", t.s("site.method.grade.title", "The predictor, leagues and markets"))}
                        <dl class="mt-clause__body mt-defs">{grade}</dl>
                    </article>
                    <article id="desk" class="mt-clause" aria-labelledby="desk-h">
                        {clause("9", t.s("site.method.desk.title", "The AI desk"))}
                        <div class="mt-clause__body">
                            <p>{t.s("site.method.desk.p1", "The desk summary is written by a language model that is handed only the facts we computed from the snapshot and told they are its sole source. Candidate names from the feed are fenced off as data. One summary is shared by every reader and regenerated only when a race is called or control changes, at most every 90 seconds. Beneath it, the bullet list is computed without any model at all.")}</p>
                        </div>
                    </article>
                    <article id="limits" class="mt-clause" aria-labelledby="limits-h">
                        {clause("10", t.s("site.method.limits.title", "Limits, plainly"))}
                        <ol class="mt-clause__body mt-defs mt-limits">{limits}</ol>
                    </article>
                </section>
                <section class="mt-take" aria-labelledby="el-dl-h">
                    <div>
                        <h2 id="el-dl-h">{t.s("site.method.dl.title", "Take the data")}</h2>
                        <p>{t.s("site.method.dl.body", "Every race as a spreadsheet, or the summary as JSON, for the election this page is showing.")}</p>
                    </div>
                    <p class="mt-take__links">
                        <a class="mt-btn mt-btn--solid" href=csv download="">{t.s("foot.csv", "Download every race as CSV")}</a>
                        <a class="mt-btn" href=public>{t.s("foot.json", "JSON summary")}</a>
                        {chrome::link(live.carried.as_deref(), None, "methodology", "mt-back", t.s("site.method.back", "Back to the live board"))}
                    </p>
                </section>
            </div>
        </div>
    }
}

/// The id a clause's article is labelled by.
fn title_id(number: &str) -> &'static str {
    match number {
        "6" => "calls-h",
        "7" => "swing-h",
        "8" => "predictor-h",
        "9" => "desk-h",
        _ => "limits-h",
    }
}
