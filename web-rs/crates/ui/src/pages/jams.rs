//! /jams and /jams/:slug (`components/competitive/{JamsList,JamDetail,JamTheme*,JamSuggestions}.tsx`), in the
//! arena's layout. The team and feedback panels are `jam_team.rs`, a site admin's forms `jam_admin.rs`.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::arena::{head, onward, sign_in, vacant, viewer};
use super::jam_admin::{self, Editable, Group};
use super::jam_team::{self, Member};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct List {
    jams: Vec<Summary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    slug: String,
    title: String,
    description: String,
    starts_at: String,
    submit_ends_at: String,
    phase: String,
    #[serde(default)]
    theme_vote_open: bool,
}

fn phase_name(phase: &str) -> &'static str {
    let t = use_t("f-competitive");
    match phase {
        "upcoming" => t.s("jam-upcoming", "Upcoming"),
        "open" => t.s("jam-open", "Submissions open"),
        "rating" => t.s("jam-rating", "Rating"),
        _ => t.s("jam-done", "Results"),
    }
}

/// The day in UTC, which the browser makes the reader's own day and hour (`browser/arena.rs`).
fn when(iso: &str) -> impl IntoView + use<> {
    let day = Moment::read(iso).map(|at| at.day(Day::Medium)).unwrap_or_default();
    view! { <time data-local datetime=iso.to_owned()>{day}</time> }
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/jams".to_owned()]
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let user = viewer().user;
    let signed_in = user.is_some();
    let admin = user.is_some_and(|u| u.is_admin);
    let found: List = answers.found(0)?;
    let t = use_t("f-competitive");
    let title = use_t("site").s("jams-title", "Game jams");
    let none = found.jams.is_empty();
    // One jam: the stages under it, with the one it is at marked.
    let at = (found.jams.len() == 1).then(|| found.jams[0].phase.clone());
    let cards = found
        .jams
        .into_iter()
        .map(|j| {
            let to = ["/jams/", &segment(&j.slug)].concat();
            view! {
                <li>
                    <a class="ar-card ar-jam" data-phase=j.phase.clone() href=to>
                        <span class="ar-badge">{phase_name(&j.phase)}</span>
                        <strong class="ar-name" dir="auto">{j.title}</strong>
                        <span class="ar-text" dir="auto">{j.description}</span>
                        <span class="ar-meta">{when(&j.starts_at)}" → "{when(&j.submit_ends_at)}</span>
                        {j.theme_vote_open.then(|| view! {
                            <span class="ar-pot">{use_t("jam-themes").s("list-vote-open", "Theme vote open")}</span>
                        })}
                    </a>
                </li>
            }
        })
        .collect_view();
    drawn(view! {
        <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            {head(title.to_owned())}
            <div class="ar-live">
                {admin.then(jam_admin::create)}
                {none.then(|| vacant(
                    t.s("jam-vacant", "The jam clock is not running"),
                    t.s("jam-none-2", "No game jams yet. A jam has a secret theme, a deadline to ship a build, then ratings from the community."),
                    if signed_in {
                        onward("/create", t.s("jam-vacant-create", "Make a build in Create")).into_any()
                    } else {
                        sign_in("/jams").into_any()
                    },
                    clock(),
                ))}
                <ul class="ar-jams">{cards}</ul>
                {at.map(|phase| stages(Some(&phase)))}
            </div>
        </div>
    })
}

fn stages(current: Option<&str>) -> impl IntoView + use<> {
    let steps = ["upcoming", "open", "rating", "done"]
        .into_iter()
        .map(|phase| {
            let at = current == Some(phase);
            view! {
                <li aria-current=at.then_some("step")><span>{at.then(|| view! { <span aria-hidden="true">"● "</span> })}{phase_name(phase)}</span></li>
            }
        })
        .collect_view();
    view! { <ol class="ar-stages">{steps}</ol> }
}

/// A jam's clock before it is wound: the time to go, and the stages it will count down.
fn clock() -> impl IntoView {
    view! {
        <div class="ar-clock">
            <p class="ar-zero" dir="ltr" aria-hidden="true">"00:00:00"</p>
            {stages(None)}
        </div>
    }
}

#[derive(Deserialize)]
struct Found {
    jam: Jam,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Jam {
    title: String,
    description: String,
    theme: Option<String>,
    starts_at: String,
    submit_ends_at: String,
    rating_ends_at: String,
    phase: String,
    #[serde(default)]
    theme_voting: bool,
    entries: Vec<Entry>,
    my_entry_id: Option<String>,
    team_entry_id: Option<String>,
    /// The viewer's own team, when they submitted an entry.
    #[serde(default)]
    my_team: Option<Vec<Member>>,
    #[serde(default)]
    my_ratings: HashMap<String, Scores>,
    #[serde(default)]
    my_feedback: HashMap<String, Feedback>,
    #[serde(default)]
    my_builds: Vec<Build>,
    #[serde(default)]
    results: bool,
}

#[derive(Deserialize)]
struct Build {
    id: String,
    title: String,
}

#[derive(Deserialize)]
struct Scores {
    fun: i64,
    creativity: i64,
    theme: i64,
    polish: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Feedback {
    body: String,
    anonymous: bool,
    helpful: bool,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
    handle: Option<String>,
}

impl Person {
    fn label(&self) -> Option<String> {
        let name = self.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
        name.map(str::to_owned).or_else(|| self.handle.as_ref().map(|h| ["@", h].concat()))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    build: EntryBuild,
    user: Person,
    #[serde(default)]
    team: Vec<Person>,
    viewer_team_state: Option<String>,
    #[serde(default)]
    rateable: bool,
    averages: Option<HashMap<String, f64>>,
    #[serde(default)]
    rating_count: i64,
    #[serde(default)]
    score: f64,
    feedback_count: Option<i64>,
}

#[derive(Deserialize)]
struct EntryBuild {
    slug: String,
    title: String,
}

#[derive(Deserialize)]
struct Vote {
    view: VoteView,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoteView {
    enabled: bool,
    phase: String,
    opens_at: Option<String>,
    closes_at: String,
    candidates: Vec<Candidate>,
    #[serde(default)]
    mine: Vec<String>,
    winner_id: Option<String>,
}

#[derive(Deserialize)]
struct Candidate {
    id: String,
    text: String,
    votes: Option<i64>,
}

#[derive(Deserialize)]
struct Suggestions {
    view: SuggestionsView,
}

#[derive(Deserialize)]
struct SuggestionsView {
    open: bool,
    limit: usize,
    mine: Vec<Suggestion>,
    /// Every member's, for a site admin.
    all: Option<Vec<Grouped>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grouped {
    text: String,
    count: i64,
    suggesters: Vec<Suggester>,
    on_shortlist: bool,
}

#[derive(Deserialize)]
struct Suggester {
    name: String,
}

#[derive(Deserialize)]
struct Suggestion {
    id: String,
    text: String,
    #[serde(default)]
    shortlisted: bool,
}

/// The most themes a member may mark (`MAX_THEME_MARKS`).
const MARKS: usize = 3;

fn base(address: &Address) -> String {
    ["/api/jams/", &segment(address.param("slug"))].concat()
}

/// The theme vote and suggestions answer 404 for a jam without one, which is read as nothing.
pub(super) fn one_asks(address: &Address) -> Vec<String> {
    vec![base(address), [&base(address), "/theme-vote"].concat()]
}

pub(super) fn one_member_asks(address: &Address) -> Vec<String> {
    vec![[&base(address), "/suggestions"].concat()]
}

pub(super) fn one(address: &Address, answers: &Answers) -> Option<Drawn> {
    let viewer = viewer();
    let admin = viewer.user.as_ref().is_some_and(|u| u.is_admin);
    let signed_in = viewer.user.is_some();
    let t = use_t("f-competitive");
    let slug = address.param("slug").to_owned();
    let jam = match answers.said::<Found>(0)? {
        Said::Found(found) => found.jam,
        Said::Missing => {
            return drawn(view! {
                <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
                    {head(use_t("site").s("jams-title", "Game jams").to_owned())}
                    <p class="ar-empty" data-slot="empty-state">{t.s("jam-missing", "This jam does not exist.")}</p>
                </div>
            })
            .map(|d| d.with_status(404));
        }
    };
    let head_of = Head {
        title: [&jam.title, " | Game Jams"].concat(),
        description: if jam.description.is_empty() {
            "A community game jam on RMH Studios, with a theme, a deadline and ratings.".to_owned()
        } else {
            jam.description.clone()
        },
        path: ["/jams/", &segment(&slug)].concat(),
        ..Head::default()
    };

    let upcoming = jam.phase == "upcoming";
    let vote = if jam.theme_voting { vote_section(answers, signed_in, upcoming) } else { None };
    let suggest = if jam.theme_voting && upcoming { suggest_section(answers, signed_in)? } else { None };
    let submit = (jam.phase == "open" && signed_in && jam.team_entry_id.is_none()).then(|| enter_section(&jam));
    let tools = (admin && jam.phase != "done").then(|| admin_tools(&jam, answers));
    let me = viewer.user.as_ref().map(|u| u.id.clone());
    let entries = (!upcoming).then(|| entries_section(&jam, signed_in));
    let theme = jam.theme.clone().unwrap_or_else(|| t.s("jam-theme-hidden", "Revealed when the jam starts").to_owned());
    let until = use_t("f-competitive").s("jam-rating-until", "rating until {{when}}");
    let (before, after) = until.split_once("{{when}}").unwrap_or((until, ""));
    drawn(view! {
        <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            {head(jam.title.clone())}
            <div class="ar-live" data-slug=slug data-signed=signed_in.then_some("") data-me=me>
                <section class="ar-panel ar-theme">
                    <span class="ar-badge">{phase_name(&jam.phase)}</span>
                    <p class="ar-text" dir="auto">{jam.description.clone()}</p>
                    <p class="ar-note">{t.s("jam-theme", "Theme")}</p>
                    <p class="ar-big" dir="auto">{theme}</p>
                    <p class="ar-meta">
                        {when(&jam.starts_at)}" → "{when(&jam.submit_ends_at)}" · "
                        {before.to_owned()}{when(&jam.rating_ends_at)}{after.to_owned()}
                    </p>
                </section>
                {tools}
                <div class="ar-split ar-split--even">
                    {vote}
                    {suggest}
                    {submit}
                </div>
                {entries}
            </div>
        </div>
    })
    .map(|d| d.with_head(head_of))
}

fn vote_section(answers: &Answers, signed_in: bool, upcoming: bool) -> Option<AnyView> {
    let view = answers.found::<Vote>(1)?.view;
    if !view.enabled || view.candidates.is_empty() {
        return None;
    }
    let t = use_t("jam-themes");
    if !upcoming {
        if view.phase != "closed" {
            return None;
        }
        let rows = view
            .candidates
            .into_iter()
            .map(|c| {
                let chosen = Some(&c.id) == view.winner_id.as_ref();
                let votes = t.with("results-votes", "Votes: {{n}}", &[("n", &c.votes.unwrap_or(0))]).into_owned();
                view! {
                    <li class="ar-row" data-me=chosen.then_some("")>
                        <span class="ar-who" dir="auto">{c.text}</span>
                        {chosen.then(|| view! { <strong>{t.s("results-chosen", "Chosen")}</strong> })}
                        <span class="ar-note">{votes}</span>
                    </li>
                }
            })
            .collect_view();
        return Some(
            view! {
                <section class="ar-panel">
                    <h2 class="ar-h">{t.s("results-title", "The theme vote")}</h2>
                    <ul>{rows}</ul>
                </section>
            }
            .into_any(),
        );
    }
    let open = view.phase == "open";
    let (key, english, at) = match (view.phase.as_str(), view.opens_at.as_deref()) {
        ("before", Some(opens)) => ("vote-opens", "Theme voting opens {{time}}", opens),
        _ => ("vote-closes", "Voting closes when the jam starts, {{time}}", view.closes_at.as_str()),
    };
    let line = t.s(key, english);
    let (before, after) = line.split_once("{{time}}").unwrap_or((line, ""));
    let full = view.mine.len() >= MARKS;
    let rows = view
        .candidates
        .iter()
        .map(|c| {
            let checked = view.mine.contains(&c.id);
            let off = !open || !signed_in || (full && !checked);
            view! {
                <li class="ar-row">
                    <label class="ar-check">
                        <input type="checkbox" name="mark" value=c.id.clone() checked=checked disabled=off />
                        <span dir="auto">{c.text.clone()}</span>
                    </label>
                </li>
            }
        })
        .collect_view();
    let max = t.with("vote-max", "You can mark up to {{max}}", &[("max", &MARKS)]).into_owned();
    Some(
        view! {
            <section class="ar-panel" aria-labelledby="ar-vote">
                <h2 id="ar-vote" class="ar-h">{t.s("vote-title", "Vote for the theme")}</h2>
                <p class="ar-note">{before.to_owned()}{when(at)}{after.to_owned()}</p>
                <form data-form="vote" data-open=open.then_some("") data-max=MARKS.to_string()>
                    <ul>{rows}</ul>
                    <p class="ar-note">{max}</p>
                    {if !signed_in {
                        view! { <p><a class="ar-back" href="/login">{t.s("vote-sign-in", "Sign in to vote")}</a></p> }.into_any()
                    } else {
                        open.then(|| view! {
                            <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                                class=Variant::Primary.class(Size::Default) disabled>
                                <span data-slot="button-label" class="contents">{t.s("vote-save", "Save votes")}</span>
                            </button>
                        }).into_any()
                    }}
                </form>
            </section>
        }
        .into_any(),
    )
}

/// The outer None hands the page to React: a member whose suggestions did not come.
fn suggest_section(answers: &Answers, signed_in: bool) -> Option<Option<AnyView>> {
    let t = use_t("jam-suggestions");
    let title = t.s("title", "Suggest a theme");
    if !signed_in {
        return Some(Some(
            view! {
                <section class="ar-panel">
                    <h2 class="ar-h">{title}</h2>
                    <p><a class="ar-back" href="/login">{t.s("sign-in", "Sign in to suggest a theme")}</a></p>
                </section>
            }
            .into_any(),
        ));
    }
    let view = answers.found::<Suggestions>(2)?.view;
    if !view.open && view.mine.is_empty() {
        return Some(None);
    }
    let full = view.mine.len() >= view.limit;
    let hint = if view.open {
        t.with(
            "hint",
            "Only you and the jam admins see your suggestions. You can suggest up to {{max}}.",
            &[("max", &view.limit)],
        )
        .into_owned()
    } else {
        t.s("closed", "Suggestions for this jam are closed.").to_owned()
    };
    let open = view.open;
    let rows = view
        .mine
        .into_iter()
        .map(|s| {
            view! {
                <li class="ar-row" data-id=s.id>
                    <span class="ar-who" dir="auto">{s.text}</span>
                    {s.shortlisted.then(|| view! { <span class="ar-note">{t.s("on-shortlist", "On the shortlist")}</span> })}
                    {open.then(|| view! {
                        <button type="button" class="ar-x" data-act="withdraw"
                            aria-label=t.s("withdraw", "Withdraw suggestion")>"×"</button>
                    })}
                </li>
            }
        })
        .collect_view();
    let limit = t
        .with(
            "limit-reached",
            "You have suggested {{max}} themes. Withdraw one to suggest another.",
            &[("max", &view.limit)],
        )
        .into_owned();
    Some(Some(
        view! {
            <section class="ar-panel" aria-labelledby="ar-suggest">
                <h2 id="ar-suggest" class="ar-h">{title}</h2>
                <p class="ar-note">{hint}</p>
                <ul>{rows}</ul>
                {open.then(|| view! {
                    <form class="ar-form" data-form="suggest" novalidate>
                        <input data-slot="input" class="ar-field ar-field--grow" name="text" dir="auto" maxlength="120"
                            disabled=full aria-label=t.s("field", "Your theme suggestion")
                            placeholder=t.s("placeholder", "A theme idea") />
                        <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                            class=Variant::Primary.class(Size::Default) disabled=full>
                            <span data-slot="button-label" class="contents">{t.s("suggest", "Suggest")}</span>
                        </button>
                    </form>
                })}
                {(open && full).then(|| view! { <p class="ar-note">{limit}</p> })}
            </section>
        }
        .into_any(),
    ))
}

/// Edit, the shortlist and delete, each in what its phase still allows.
fn admin_tools(jam: &Jam, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("jam-editing");
    let vote = jam.theme_voting.then(|| answers.found::<Vote>(1)).flatten().map(|v| v.view);
    let upcoming = jam.phase == "upcoming";
    let vote_open = vote.as_ref().is_some_and(|v| v.phase != "before");
    let rules = crate::calc::jam::rules(&jam.phase, jam.theme_voting, vote_open);
    let editable = Editable {
        title: jam.title.clone(),
        description: jam.description.clone(),
        theme: jam.theme.clone(),
        starts_at: jam.starts_at.clone(),
        submit_ends_at: jam.submit_ends_at.clone(),
        rating_ends_at: jam.rating_ends_at.clone(),
        voting: jam.theme_voting,
        vote_opens_at: vote.as_ref().and_then(|v| v.opens_at.clone()),
    };
    // The shortlist is offered when what it holds is known.
    let shortlist = (upcoming && jam.theme_voting).then_some(vote).flatten().map(|vote| {
        let all = answers.found::<Suggestions>(2).and_then(|s| s.view.all).unwrap_or_default();
        let groups = all
            .into_iter()
            .map(|g| Group {
                text: g.text,
                count: g.count,
                who: g.suggesters.into_iter().map(|s| s.name).collect::<Vec<_>>().join(", "),
                listed: g.on_shortlist,
            })
            .collect();
        (vote.candidates.into_iter().map(|c| c.text).collect::<Vec<_>>(), groups)
    });
    let act = |variant: Variant, act: &'static str, label: &'static str| {
        view! {
            <button type="button" data-slot="button" data-variant=variant.name() data-size=Size::Sm.name()
                class=variant.class(Size::Sm) data-act=act>
                <span data-slot="button-label" class="contents">{label}</span>
            </button>
        }
    };
    view! {
        <p class="ar-acts">
            {act(Variant::Default, "edit-jam", t.s("open-edit", "Edit jam"))}
            {shortlist.is_some().then(|| act(Variant::Default, "edit-shortlist", t.s("open-shortlist", "Edit shortlist")))}
            {upcoming.then(|| act(Variant::Danger, "delete-jam", use_t("jam-suggestions").s("delete-jam", "Delete jam")))}
        </p>
        {jam_admin::edit(editable, rules)}
        {shortlist.map(|(candidates, groups)| jam_admin::shortlist(candidates, groups))}
    }
}

fn enter_section(jam: &Jam) -> impl IntoView + use<> {
    let t = use_t("f-competitive");
    let label = t.s("field-jam-build", "Build to submit");
    let send = if jam.my_entry_id.is_some() { t.s("jam-swap", "Swap entry") } else { t.s("jam-enter", "Enter") };
    let none = jam.my_builds.is_empty();
    let options =
        jam.my_builds.iter().map(|b| view! { <option value=b.id.clone()>{b.title.clone()}</option> }).collect_view();
    view! {
        <section class="ar-panel">
            <h2 class="ar-h">{t.s("jam-submit", "Submit a build")}</h2>
            {if none {
                view! {
                    <p class="ar-note">
                        {t.s("jam-no-builds", "Publish a public User Build during the jam, then come back to enter it.")}" "
                        <a class="ar-back" href="/create/builds">{t.s("jam-builds-link", "Your builds")}</a>
                    </p>
                }
                .into_any()
            } else {
                view! {
                    <form class="ar-form" data-form="enter" novalidate>
                        <select data-slot="select" class="ar-field ar-field--grow" name="buildId" aria-label=label>
                            <option value="">{t.s("jam-pick-build", "Choose a build")}</option>
                            {options}
                        </select>
                        <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                            class=Variant::Primary.class(Size::Default) disabled>
                            <span data-slot="button-label" class="contents">{send}</span>
                        </button>
                    </form>
                }
                .into_any()
            }}
        </section>
    }
}

fn category(id: &str) -> &'static str {
    let t = use_t("f-competitive");
    match id {
        "fun" => t.s("cat-fun", "Fun"),
        "creativity" => t.s("cat-creativity", "Creativity"),
        "theme" => t.s("cat-theme", "Theme"),
        _ => t.s("cat-polish", "Polish"),
    }
}

fn rate_form(entry: &Entry, scores: Option<&Scores>, mine: Option<&Feedback>) -> impl IntoView + use<> {
    let t = use_t("f-competitive");
    let f = use_t("jam-feedback");
    let selects = [
        ("fun", scores.map(|s| s.fun)),
        ("creativity", scores.map(|s| s.creativity)),
        ("theme", scores.map(|s| s.theme)),
        ("polish", scores.map(|s| s.polish)),
    ]
    .into_iter()
    .map(|(id, chosen)| {
        view! {
            <label class="ar-label">
                <span>{category(id)}</span>
                <select data-slot="select" class="ar-field" name=id>
                    <option value="">"–"</option>
                    {(1..=5).map(|n| view! { <option value=n.to_string() selected=chosen == Some(n)>{n}</option> }).collect_view()}
                </select>
            </label>
        }
    })
    .collect_view();
    let body = mine.map(|m| m.body.clone()).unwrap_or_default();
    let ready = scores.is_some() && (body.trim().is_empty() || body.trim().chars().count() >= 20);
    view! {
        <form class="ar-rate" data-form="rate" data-entry=entry.id.clone() novalidate>
            <div class="ar-scores">{selects}</div>
            <label class="ar-label">
                <span>{f.s("field-label", "Feedback for the team (optional)")}</span>
                <textarea data-slot="textarea" class="ar-field" name="feedback" rows="3" maxlength="1000"
                    placeholder=f.s("field-placeholder", "What worked, what broke")>{body}</textarea>
            </label>
            <p class="ar-note" data-short hidden>
                {f.with("field-too-short", "At least {{min}} characters, or leave it empty.", &[("min", &20)]).into_owned()}
            </p>
            <label class="ar-check">
                <input type="checkbox" role="switch" name="anonymous" checked=mine.is_some_and(|m| m.anonymous) />
                {f.s("field-anonymous", "Leave my name off")}
            </label>
            <button type="submit" data-slot="button" data-variant="primary" data-size="default"
                class=Variant::Primary.class(Size::Default) disabled=!ready>
                <span data-slot="button-label" class="contents">{t.s("jam-rate", "Save rating")}</span>
            </button>
        </form>
    }
}

fn entries_section(jam: &Jam, signed_in: bool) -> impl IntoView + use<> {
    let t = use_t("f-competitive");
    let title = if jam.results { t.s("jam-results", "Results") } else { t.s("jam-entries", "Entries") };
    let credit = use_t("jam-teams").s("credit", "by {{names}}");
    let none = jam.entries.is_empty();
    let rows = jam
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let names: Vec<String> = std::iter::once(&e.user).chain(&e.team).filter_map(Person::label).collect();
            let mut line = credit.replace("{{names}}", &names.join(", "));
            if jam.results {
                let count = t.count("jam-ratings", "{{n}} rating", "{{n}} ratings", e.rating_count.max(0) as usize);
                line += " · ";
                line += &count.replace("{{n}}", &e.rating_count.to_string());
            }
            let averages = e.averages.as_ref().filter(|_| jam.results).map(|a| {
                ["fun", "creativity", "theme", "polish"]
                    .iter()
                    .map(|c| format!("{} {:.1}", category(c), a.get(*c).copied().unwrap_or_default()))
                    .collect::<Vec<_>>()
                    .join(" · ")
            });
            let team = signed_in
                .then_some(e.viewer_team_state.as_deref())
                .flatten()
                .and_then(|state| jam_team::panel(&e.id, state, jam.phase == "open", jam.my_team.as_deref()));
            let written = e.feedback_count.map(|count| jam_team::feedback_button(&e.id, count));
            let helpful = jam.my_feedback.get(&e.id).is_some_and(|m| m.helpful);
            view! {
                <li class="ar-entry">
                    <span class="ar-place">{jam.results.then(|| (i + 1).to_string())}</span>
                    <div class="ar-entry-body">
                        <p class="ar-bar">
                            <a class="ar-name" dir="auto" href=["/builds/", &segment(&e.build.slug)].concat()>
                                {e.build.title.clone()}
                            </a>
                            {jam.results.then(|| view! { <span class="ar-score">{format!("{:.2}", e.score)}</span> })}
                        </p>
                        <p class="ar-note">{line}</p>
                        {averages.map(|a| view! { <p class="ar-note">{a}</p> })}
                        {(e.rateable && signed_in)
                            .then(|| rate_form(e, jam.my_ratings.get(&e.id), jam.my_feedback.get(&e.id)))}
                        {written}
                        {helpful.then(|| view! {
                            <p class="ar-note">{use_t("jam-feedback").s("team-found-helpful", "The team found this helpful")}</p>
                        })}
                        {team}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="ar-panel ar-entries">
            <h2 class="ar-h">{title}</h2>
            {none.then(|| view! { <p class="ar-empty" data-slot="empty-state">{t.s("jam-no-entries", "No entries yet.")}</p> })}
            <ol>{rows}</ol>
        </section>
    }
}
