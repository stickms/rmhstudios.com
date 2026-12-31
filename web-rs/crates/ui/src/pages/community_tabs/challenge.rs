//! The weekly challenge (`ChallengePanel.tsx`): its prompt, entering with a post, voting, the winner, and a
//! moderator's controls.

use leptos::prelude::*;
use serde::Deserialize;

use super::census::submit;
use super::{button, timed};
use crate::address::segment;
use crate::avatar::UserAvatar;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::EmptyState;
use crate::ui::button::Variant;
use crate::ui::composer_row::ComposerRow;
use crate::viewer::use_user;

use super::super::Answers;
use super::super::community::{Ctx, Person};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    title: String,
    prompt: String,
    submit_ends_at: String,
    vote_ends_at: String,
    phase: String,
    my_entry_id: Option<String>,
    my_vote_entry_id: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    post_id: String,
    author: Option<Person>,
    content: String,
    image_url: Option<String>,
    image_alt: Option<String>,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    vote_count: Option<usize>,
    mine: bool,
    is_winner: bool,
}

#[derive(Deserialize)]
struct Running {
    challenge: Option<Challenge>,
}

/// Why the reader may not post here yet (`PostingNotice` in `CommunityComposer.tsx`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Posting {
    ok: bool,
    reason: Option<String>,
    remaining_ms: Option<i64>,
    value: usize,
}

pub fn draw(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    let t = use_t("f-communities-plus");
    let running: Running = answers.found(3)?;
    let moderates = ctx.moderates();
    let Some(challenge) = running.challenge else {
        return Some(match moderates {
            true => create(t).into_any(),
            false => view! {
                <EmptyState
                    title=t.s("challenge-none", "No challenge right now").to_owned()
                    description=t
                        .s("challenge-none-desc", "When the mods post a prompt, you can enter and vote here.")
                        .to_owned()
                />
            }
            .into_any(),
        });
    };
    let submitting = challenge.phase == "submit";
    let phase = match challenge.phase.as_str() {
        "submit" => t.s("challenge-phase-submit", "Open for entries"),
        "vote" => t.s("challenge-phase-vote", "Voting"),
        _ => t.s("challenge-phase-closed", "Finished"),
    };
    let windows = timed(
        t.s("challenge-windows", "Entries until {{submit}} · voting until {{vote}}"),
        &[("submit", &challenge.submit_ends_at, "datetime"), ("vote", &challenge.vote_ends_at, "datetime")],
        None,
    );
    let may_enter = submitting && ctx.joined && challenge.my_entry_id.is_none() && use_user().is_some();
    let enter = may_enter.then(|| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(crate::ui::button::Size::Sm)
                data-act="fold"
                data-for="ct-enter"
                data-alt=t.s("challenge-enter-cancel", "Hide the composer")
                aria-expanded="false"
                aria-controls="ct-enter"
            >
                {t.s("challenge-enter", "Enter the challenge")}
            </button>
        }
    });
    let entered = (submitting && challenge.my_entry_id.is_some())
        .then(|| view! { <span class="ct-quiet">{t.s("challenge-entered", "You're entered — good luck!")}</span> });
    let cancel = (moderates && challenge.phase != "closed")
        .then(|| button(Variant::Default, "challenge-cancel", t.s("challenge-cancel", "Cancel challenge")));
    let composer = may_enter.then(|| composer(t, ctx, &challenge.id));
    let voting = challenge.phase == "vote" && ctx.joined;
    let closed = challenge.phase == "closed";
    let voted = challenge.my_vote_entry_id;
    let entries = match challenge.entries.is_empty() {
        true => view! { <EmptyState title=t.s("challenge-no-entries", "No entries yet").to_owned() /> }.into_any(),
        false => {
            let rows =
                challenge.entries.into_iter().map(|e| entry(t, e, voting, closed, voted.as_deref())).collect_view();
            view! { <ul class="ct-entries">{rows}</ul> }.into_any()
        }
    };
    Some(
        view! {
            <section class="ct-card" data-challenge=challenge.id>
                <div class="ct-between">
                    <h3 class="ct-title" dir="auto">{challenge.title}</h3>
                    <span class="ct-tag">{phase}</span>
                </div>
                <p class="ct-body" dir="auto">{challenge.prompt}</p>
                <p class="t-meta">{windows}</p>
                <div class="ct-acts">{enter} {entered} {cancel}</div>
            </section>
            {composer}
            {entries}
        }
        .into_any(),
    )
}

fn entry(t: T, e: Entry, voting: bool, closed: bool, voted: Option<&str>) -> impl IntoView + use<> {
    let name = e
        .author
        .as_ref()
        .and_then(|a| a.name.clone().filter(|n| !n.is_empty()).or_else(|| a.handle.clone()))
        .unwrap_or_else(|| t.s("someone", "Someone").to_owned());
    let by = e.author.as_ref().and_then(|a| a.handle.clone().or_else(|| a.id.clone())).unwrap_or_default();
    let to = ["/u/", &segment(&by), "/post/", &segment(&e.post_id)].concat();
    let image = e.author.and_then(|a| a.image);
    let gif_alt = e
        .gif_alt
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| use_t("gif-descriptions").s("gif-fallback-alt", "GIF").to_owned());
    let picture = match (e.image_url.filter(|u| !u.is_empty()), e.gif_url.filter(|u| !u.is_empty())) {
        (Some(url), _) => Some((url, e.image_alt.unwrap_or_default())),
        (None, Some(url)) => Some((url, gif_alt)),
        _ => None,
    };
    let mine_vote = voted == Some(e.id.as_str());
    let vote = (voting && !e.mine).then(|| {
        let label = match mine_vote {
            true => t.s("challenge-your-vote", "Your vote"),
            false => t.s("challenge-vote", "Vote"),
        };
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(crate::ui::button::Size::Sm)
                data-act="vote"
                data-entry=e.id.clone()
                aria-pressed=mine_vote.to_string()
                disabled=voted.is_some()
            >
                {mine_vote.then(|| icon(Icon::Check, "h-4 w-4"))}
                {label}
            </button>
        }
    });
    let count = e.vote_count.filter(|_| closed).map(|n| {
        let votes = t.count("challenge-votes", "{{n}} vote", "{{n}} votes", n).replace("{{n}}", &n.to_string());
        view! { <span class="t-meta">{votes}</span> }
    });
    view! {
        <li class="ct-card">
            <div class="ct-row">
                <UserAvatar src=image size=28 fallback_name=name.clone() initials=true />
                <bdi class="ct-name">{name}</bdi>
                {e
                    .is_winner
                    .then(|| {
                        view! {
                            <span class="ct-tag">
                                {icon(Icon::Trophy, "h-3 w-3")}
                                {t.s("challenge-winner", "Winner")}
                            </span>
                        }
                    })}
            </div>
            {picture.map(|(src, alt)| view! { <img class="ct-shot" src=src alt=alt loading="lazy" /> })}
            {(!e.content.is_empty()).then(|| view! { <p class="ct-words" dir="auto">{e.content}</p> })}
            <div class="ct-between">
                <a class="underline" href=localized(&to)>{t.s("challenge-view-post", "View post")}</a>
                {vote}
                {count}
            </div>
        </li>
    }
}

/// The composer an entry is written in: the home feed's, sending this community and challenge along.
fn composer(t: T, ctx: &Ctx, challenge: &str) -> AnyView {
    let posting: Posting = ctx
        .extras
        .get("posting")
        .and_then(|posting| serde_json::from_value(posting.clone()).ok())
        .unwrap_or(Posting { ok: true, ..Posting::default() });
    let body = if posting.ok {
        let fields = serde_json::json!({ "communityId": ctx.id, "challengeId": challenge }).to_string();
        let image = use_user().and_then(|user| user.image);
        view! {
            <p class="t-meta">
                {t.s("challenge-enter-hint", "Your post is your entry. Attach any image or media and post it here.")}
            </p>
            <ComposerRow image=image fields=fields />
        }
        .into_any()
    } else {
        refused(t, posting)
    };
    view! {
        <section id="ct-enter" data-fold hidden>
            {body}
        </section>
    }
    .into_any()
}

fn refused(t: T, posting: Posting) -> AnyView {
    let wait = posting.remaining_ms.filter(|ms| *ms > 0).unwrap_or(0);
    let value = posting.value;
    let line = match posting.reason.as_deref() {
        Some("email") => t
            .s(
                "posting-email",
                "This community requires a verified email address before you can post. Verify your email in your account settings.",
            )
            .to_owned(),
        Some("account_age") => t
            .count(
                "posting-account-age",
                "This community requires accounts at least {{days}} day old. You can post in {{wait}}.",
                "This community requires accounts at least {{days}} days old. You can post in {{wait}}.",
                value,
            )
            .replace("{{days}}", &value.to_string()),
        _ => t
            .count(
                "posting-member-age",
                "New members can post after {{minutes}} minute in this community. You can post in {{wait}}.",
                "New members can post after {{minutes}} minutes in this community. You can post in {{wait}}.",
                value,
            )
            .replace("{{minutes}}", &value.to_string()),
    };
    // The browser says how long the wait is, in the reader's language.
    view! {
        <p class="ct-note" role="status" data-wait=wait.to_string() data-line=line.clone()>
            {line.replace("{{wait}}", "…")}
        </p>
    }
    .into_any()
}

fn create(t: T) -> impl IntoView {
    let title = t.s("challenge-title-ph", "Challenge title");
    let prompt = t.s("challenge-prompt-ph", "The prompt members respond to");
    view! {
        <form class="ct-card ct-form" data-form="challenge-create">
            <h3 class="t-heading">{t.s("challenge-create-title", "Start a challenge")}</h3>
            <input class="ct-input" name="title" maxlength="80" placeholder=title aria-label=title required />
            <textarea class="ct-input" name="prompt" maxlength="1000" rows="3" placeholder=prompt aria-label=prompt required></textarea>
            <div class="ct-pair">
                <label class="ct-label">
                    {t.s("challenge-submit-ends", "Submissions close")}
                    <input class="ct-input" type="datetime-local" name="submitEndsAt" data-hours="120" required />
                </label>
                <label class="ct-label">
                    {t.s("challenge-vote-ends", "Voting closes")}
                    <input class="ct-input" type="datetime-local" name="voteEndsAt" data-hours="168" required />
                </label>
            </div>
            <div class="ct-end">{submit(t.s("challenge-create", "Start challenge"), true)}</div>
        </form>
    }
}
