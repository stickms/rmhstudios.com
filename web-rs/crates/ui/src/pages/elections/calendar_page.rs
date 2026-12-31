//! /elections/calendar (`site/CalendarPage.tsx`): the closing chart, the hours under it, what to watch, every election
//! day of the year and the three acts. The chart is sent 1000 wide; `browser/elections.rs` sets it to the room it has,
//! adds the reader's own times and follows the clock.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Live, chrome, edition_head};
use crate::calc::elections::calendar::days;
use crate::calc::elections::night::{self, LEFT, RIGHT, SENT};
use crate::calc::elections::{Snapshot, states};
use crate::dates::Moment;
use crate::i18n::{T, use_t};

/// `GET /api/elections/calendar`.
#[derive(Deserialize)]
pub struct Days {
    days: Vec<Entry>,
    fec: String,
}

#[derive(Deserialize)]
struct Entry {
    date: String,
    states: Vec<String>,
    kinds: Vec<String>,
    official: bool,
}

const ROW: f64 = 14.0;
const TOP: f64 = 34.0;

fn ms(iso: &str) -> i64 {
    Moment::read(iso).map_or(0, Moment::ms)
}

/// Where a fraction of the chart's time falls at the width it is sent at.
fn x(f: f64) -> f64 {
    LEFT + f * (SENT - LEFT - RIGHT)
}

fn chart(t: T, live: &Live, snapshot: &Snapshot) -> AnyView {
    let lines = night::lines(&snapshot.poll_closings, &snapshot.races, ms);
    if lines.is_empty() {
        return ().into_any();
    }
    let (lo, hi) = night::scale(&lines);
    let of = |at: i64| (at as f64 - lo) / (hi - lo);
    let height = TOP + lines.len() as f64 * ROW + 10.0;

    let mut seen = None;
    let ticks = lines
        .iter()
        .filter(|line| seen.replace(line.at) != Some(line.at))
        .map(|line| {
            let f = of(line.at);
            view! {
                <g class="cl-tick">
                    <line x1=x(f) x2=x(f) y1=TOP - 8.0 y2=height - 6.0 data-f=f />
                    <text x=x(f) y=TOP - 14.0 text-anchor="middle" data-f=f>{line.hhmm.clone()}</text>
                </g>
            }
        })
        .collect_view();

    let word = |called: bool, party: Option<&str>| match party.filter(|_| called) {
        Some(party) => {
            let name = match party {
                "D" => "Democrats",
                "R" => "Republicans",
                _ => "Independents",
            };
            t.with("marey.called", "called, {{p}}", &[("p", &name)]).into_owned()
        }
        None => t.s("marey.open", "not called").to_owned(),
    };
    let rows = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let y = TOP + i as f64 * ROW + ROW / 2.0;
            let f = of(line.at);
            let state = states::name(&line.postal);
            let word = word(line.called, line.party);
            let label = t.with(
                "marey.row",
                "{{state}}: polls close {{time}} ET, {{word}}",
                &[("state", &state), ("time", &line.display), ("word", &word)],
            );
            let caption = t.with(
                "marey.cap",
                "{{state}}: polls close {{time}} ET ({{local}}), {{word}}",
                &[("state", &state), ("time", &line.hhmm), ("local", &line.display), ("word", &word)],
            );
            view! {
                <g
                    class="cl-line"
                    data-called=line.called.then_some("true")
                    role="button"
                    tabindex=if i == 0 { "0" } else { "-1" }
                    aria-label=label.into_owned()
                    data-el-state=line.postal.clone()
                    data-cap=caption.into_owned()
                >
                    <rect class="cl-hit" x="0" y=y - ROW / 2.0 width=SENT height=ROW />
                    <line class="cl-rule" x1=LEFT - 4.0 x2=SENT - RIGHT + 12.0 y1=y y2=y />
                    <text class="cl-code" x=LEFT - 8.0 y=y + 3.5 text-anchor="end">{line.postal.clone()}</text>
                    <circle class="cl-dot" cx=x(f) cy=y r="3.6" data-f=f />
                    {line
                        .party
                        .map(|p| {
                            view! { <text class="cl-letter" x=x(f) + 8.0 y=y + 3.5 data-p=p data-f=f>{p}</text> }
                        })}
                </g>
            }
        })
        .collect_view();
    let train = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let mark = if i == 0 { 'M' } else { 'L' };
            format!("{mark}{:.1} {:.1}", x(of(line.at)), TOP + i as f64 * ROW + ROW / 2.0)
        })
        .collect::<Vec<_>>()
        .join(" ");

    // The line is to the minute, and there while the moment is on the chart.
    let minute = live.now.div_euclid(60_000) * 60_000;
    let shown = (minute as f64) >= lo && (minute as f64) <= hi;
    let now_words = t.s("marey.now", "NOW {{time}}");
    let now_text = now_words.replace("{{time}}", &night::et_clock(minute));
    let at = of(minute);
    let hint = t.s(
        "marey.hint",
        "Each line is a state, each dot its last poll closing. Point at a line, or tab to it, for the state; Enter opens it.",
    );
    view! {
        <figure class="cl-marey">
            <div
                class="cl-marey__scroll"
                tabindex="0"
                role="region"
                aria-label=t.s("marey.region", "Poll closing chart, scrolls sideways on a small screen")
            >
                <svg
                    width=SENT
                    height=height
                    viewBox=format!("0 0 {SENT} {height}")
                    role="group"
                    aria-label=t.s("marey.aria", "When each state’s last polls close, Eastern time")
                >
                    {ticks}
                    {rows}
                    <path class="cl-train" d=train pathLength="1" fill="none" />
                    <g
                        class="cl-now"
                        aria-hidden="true"
                        display=(!shown).then_some("none")
                        data-lo=lo
                        data-hi=hi
                        data-words=now_words
                    >
                        <line x1=x(at) x2=x(at) y1=TOP - 8.0 y2=height - 6.0 data-f=at />
                        <text x=x(at) + 5.0 y=height - 12.0 data-f=at>{now_text}</text>
                    </g>
                </svg>
            </div>
            <figcaption class="cl-marey__cap" aria-live="off" data-hint=hint>{hint}</figcaption>
        </figure>
    }
    .into_any()
}

/// The chart before there are closing times: the same grid with nothing on it, labelled as a specimen.
fn ghost(t: T) -> AnyView {
    const LINES: u32 = 6;
    let (lo, hi) = (17.7 * 60.0, 25.3 * 60.0);
    let of = |minutes: f64| (minutes - lo) / (hi - lo);
    let height = TOP + f64::from(LINES) * ROW * 2.0 + 10.0;
    let y = |i: u32| TOP + f64::from(i) * ROW * 2.0 + ROW;
    let at = |i: u32| of((18.0 + f64::from(i) * 7.0 / f64::from(LINES - 1)) * 60.0);
    let hours = (18_u32..=25)
        .map(|h| {
            let f = of(f64::from(h) * 60.0);
            view! {
                <g class="cl-tick">
                    <line x1=x(f) x2=x(f) y1=TOP - 8.0 y2=height - 6.0 data-f=f />
                    <text x=x(f) y=TOP - 14.0 text-anchor="middle" data-f=f>{night::clock24(h * 60)}</text>
                </g>
            }
        })
        .collect_view();
    let rows = (0..LINES)
        .map(|i| {
            view! {
                <g class="cl-line">
                    <line class="cl-rule" x1=LEFT - 4.0 x2=SENT - RIGHT + 12.0 y1=y(i) y2=y(i) />
                    <text class="cl-code" x=LEFT - 8.0 y=y(i) + 4.0 text-anchor="end">"--"</text>
                    <circle class="cl-dot" cx=x(at(i)) cy=y(i) r="3.6" data-f=at(i) />
                </g>
            }
        })
        .collect_view();
    let train = (0..LINES)
        .map(|i| format!("{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, x(at(i)), y(i)))
        .collect::<Vec<_>>()
        .join(" ");
    view! {
        <figure class="cl-marey cl-marey--ghost">
            <p class="cl-ghostlab">{t.s("marey.ghost", "How the closing chart will print")}</p>
            <div class="cl-marey__scroll" aria-hidden="true">
                <svg width=SENT height=height viewBox=format!("0 0 {SENT} {height}")>
                    {hours}
                    {rows}
                    <path class="cl-train" d=train fill="none" />
                </svg>
            </div>
        </figure>
    }
    .into_any()
}

fn closings(t: T, live: &Live, snapshot: &Snapshot) -> AnyView {
    let hours = night::hours(&snapshot.poll_closings);
    if hours.is_empty() {
        let none = t.s("closings.none", "Poll-closing times appear once the ballots are certified for this cycle.");
        return view! { <p class="el-eyebrow">{none}</p> }.into_any();
    }
    let closed = t.s("closings.closed", "closed");
    let rows = hours
        .into_iter()
        .map(|hour| {
            let past = ms(&hour.iso) <= live.now;
            let buttons = hour
                .states
                .into_iter()
                .map(|s| {
                    let title = states::name(&s).to_owned();
                    view! {
                        <button type="button" class="el-btn el-btn--sm el-btn--ghost" title=title data-el-state=s.clone()>
                            {s.clone()}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="el-closing" data-past=if past { "true" } else { "false" } data-el-closes=hour.iso>
                    <div class="el-closing__t">
                        <span>
                            {hour.display}
                            <br />
                            <small class="el-eyebrow" data-el-past=closed>{if past { closed } else { "ET" }}</small>
                        </span>
                    </div>
                    <div class="el-closing__states">{buttons}</div>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="el-closings" data-el-yours=t.s("closings.yours", "your time {{time}}")>
            {rows}
        </div>
    }
    .into_any()
}

fn watched(t: T, live: &Live, snapshot: &Snapshot) -> Option<AnyView> {
    let groups = night::watch(&snapshot.races, &snapshot.poll_closings);
    if groups.is_empty() {
        return None;
    }
    let title = t.s("watch.hours", "What to watch, hour by hour");
    let groups = groups
        .into_iter()
        .map(|group| {
            let past = !group.iso.is_empty() && ms(&group.iso) <= live.now;
            let timed = !group.display.is_empty();
            let heading = if timed { group.display } else { t.s("watch.tbd", "Time to be confirmed").to_owned() };
            let races = group
                .races
                .into_iter()
                .map(|race| {
                    let rating = match race.rating.as_deref() {
                        Some("tossup") => "Toss-up",
                        Some("lean-dem") => "Lean D",
                        Some("lean-rep") => "Lean R",
                        _ => "",
                    };
                    view! {
                        <li>
                            <button type="button" class="el-linkbtn" data-el-state=race.state.clone()>
                                {race.label.clone()}
                            </button>
                            " "
                            <span class="el-chip">{rating}</span>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <div class="el-box el-proj" style="margin:0">
                    <h3 class="el-drawer__title" style="font-size:22px">
                        {heading}
                        {timed.then(|| view! { <span class="el-eyebrow">" ET"</span> })}
                        " "
                        {past
                            .then(|| {
                                let closed = t.s("watch.closed", "Polls closed");
                                view! { <span class="el-chip el-chip--ink">{closed}</span> }
                            })}
                    </h3>
                    <ul class="el-desk__list" style="margin:0">{races}</ul>
                </div>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="el-watch" aria-label=title>
                <p class="el-eyebrow" style="margin:0 0 10px">{title}</p>
                <div class="el-watch__grid">{groups}</div>
            </section>
        }
        .into_any(),
    )
}

/// "Wed, Mar 4", as `en-US` writes it for every reader.
fn day_name(date: &str) -> String {
    const WEEK: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let number = |from: usize, to: usize| date.get(from..to).and_then(|n| n.parse::<i64>().ok()).unwrap_or(1);
    let (year, month, day) = (number(0, 4), number(5, 7).clamp(1, 12), number(8, 10));
    let weekday = (days(year, month, day) + 4).rem_euclid(7);
    format!("{}, {} {day}", WEEK[weekday as usize], MONTHS[month as usize - 1])
}

/// The year's primaries, runoffs and specials (`CalendarPanel.tsx`). None says the calendar did not answer.
fn panel(t: T, live: &Live, calendar: Option<Days>) -> AnyView {
    let Some(calendar) = calendar else {
        let error = t.s("days.error", "The calendar is unavailable right now.");
        return view! { <p class="el-eyebrow">{error}</p> }.into_any();
    };
    let current = live.cycle.param();
    let none = calendar.days.is_empty().then(|| {
        let year = live.cycle.year;
        let ghost = (0..3)
            .map(|_| {
                view! {
                    <li>
                        <b>"--- --, --"</b>
                        <i>{t.s("days.ghostKind", "PRIMARY")}</i>
                        <span>"-- -- -- --"</span>
                        <span>{t.s("days.noFeed", "No results feed yet")}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <p class="el-eyebrow">
                {t
                    .with(
                        "days.none",
                        "No primaries, runoffs or specials are listed for {{year}} yet. They appear here as the dates are published.",
                        &[("year", &year)],
                    )}
            </p>
            <p class="cl-ghostlab">{t.s("days.ghost", "How the days will list")}</p>
            <ul class="cl-days-ghost" aria-hidden="true">{ghost}</ul>
        }
    });
    let cards = calendar
        .days
        .into_iter()
        .map(|entry| {
            let open = entry.date == current;
            let name = day_name(&entry.date);
            let labelled = name.clone();
            let chips = entry
                .states
                .into_iter()
                .map(|s| {
                    let title = states::name(&s).to_owned();
                    view! { <span class="el-chip" title=title>{s}</span> }
                })
                .collect_view();
            view! {
                <article
                    class="el-race el-box"
                    aria-label=labelled
                    style=open.then_some("outline:4px solid var(--el-ink)")
                >
                    <header class="el-race__head">
                        <h3 class="el-race__label">{name}</h3>
                        <span class="el-chip el-chip--yellow">{entry.kinds.join(" · ")}</span>
                    </header>
                    <div class="el-pick-row" style="margin:12px 0 0">{chips}</div>
                    <footer class="el-race__foot">
                        <span>
                            {if entry.official {
                                t.s("days.official", "Official results available")
                            } else {
                                t.s("days.noFeed", "No results feed yet")
                            }}
                        </span>
                        <button
                            type="button"
                            class="el-btn el-btn--sm el-btn--pink"
                            disabled=!entry.official || open
                            data-el-cycle=entry.date
                        >
                            {if open { t.s("days.open", "Open now") } else { t.s("days.view", "View results") }}
                        </button>
                    </footer>
                </article>
            }
        })
        .collect_view();
    let source = if calendar.fec == "ok" {
        t.s("days.src", "Dates from the results feed and the Federal Election Commission.")
    } else {
        t.s("days.srcFeed", "Dates from the results feed (the FEC calendar is not answering right now).")
    };
    view! {
        <div>
            {none}
            <div class="el-cards">{cards}</div>
            <p class="el-eyebrow" style="margin-top:16px">{source}</p>
        </div>
    }
    .into_any()
}

pub fn body(live: &Live, snapshot: &Snapshot, calendar: Option<Days>) -> impl IntoView + use<> {
    let t = use_t("c-elections");
    let chart = if snapshot.poll_closings.is_empty() { ghost(t) } else { chart(t, live, snapshot) };
    let watch = live.board.has_data().then(|| watched(t, live, snapshot)).flatten();
    let back = (!live.cycle.general()).then(|| {
        let year = (live.cycle.year - live.cycle.year % 2).to_string();
        view! {
            <p>
                <button type="button" class="cl-back" data-el-cycle=year>
                    {t.s("days.back", "← Back to the general election")}
                </button>
            </p>
        }
    });
    let acts = [
        (
            "1",
            t.s("site.fx.acts.open.title", "The polls open"),
            t.s(
                "site.fx.acts.open.body",
                "Doors open at dawn in the east. The last polls, in Alaska and Hawaii, close more than seventeen hours later.",
            ),
        ),
        (
            "2",
            t.s("site.fx.acts.count.title", "The count"),
            t.s(
                "site.fx.acts.count.body",
                "Early returns come from the smallest counties, mail ballots come later. Expected vote in tells you how much is left.",
            ),
        ),
        (
            "3",
            t.s("site.fx.acts.called.title", "The call"),
            t.s(
                "site.fx.acts.called.body",
                "A race is called when the trailing candidate cannot catch up. Calls are projections; the state certifies the result.",
            ),
        ),
    ]
    .into_iter()
    .map(|(n, title, text)| {
        view! {
            <li>
                <b aria-hidden="true">{n}</b>
                <h3>{title}</h3>
                <p>{text}</p>
            </li>
        }
    })
    .collect_view();
    view! {
        <div class="pg" data-page="calendar">
            <div class="pg__in">
                {edition_head(live, chrome::label(t, "calendar"))}
                <header class="cl-head">
                    <h1>{t.s("polls.h1", "Poll closings")}</h1>
                    <p class="cl-lede">
                        {t.s("polls.lede", "Last polls in each state, Eastern time. Results follow within minutes.")}
                    </p>
                </header>
                <section id="polls" aria-labelledby="cl-h-chart">
                    <h2 id="cl-h-chart" class="cl-band">
                        {t.s("site.calendar.closings", "The closing bell, state by state")}
                    </h2>
                    <div class="contents" data-el-fresh="polls">
                        {chart}
                        {closings(t, live, snapshot)}
                        {watch.map(|watch| view! { <div class="cl-watch">{watch}</div> })}
                    </div>
                </section>
                <section id="days" aria-labelledby="cl-h-days">
                    <h2 id="cl-h-days" class="cl-band">{t.s("days.h2", "Every election day")}</h2>
                    <p class="cl-lede">
                        {t
                            .s(
                                "days.lede",
                                "Pick a primary, runoff or special election to see its results where a government feed covers it.",
                            )}
                    </p>
                    {back}
                    {panel(t, live, calendar)}
                </section>
                <section aria-labelledby="cl-h-acts">
                    <h2 id="cl-h-acts" class="cl-band">{t.s("acts.h2", "Election night in three acts")}</h2>
                    <ol class="cl-acts">{acts}</ol>
                </section>
            </div>
        </div>
    }
}
