//! What a community has for a member beyond what a visitor reads (`CommunityColumn.tsx`, `CommunityPlusBody.tsx`): Join,
//! Members and More, a timeout or ban, the announcements' controls, the composer with its flairs, and the flair filter.
//! `browser/community.rs` works them.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::community::Ctx;
use crate::address::segment;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::composer_row::ComposerRow;
use crate::viewer::{User, use_user};

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub(super) struct Flair {
    pub id: String,
    pub name: String,
    pub color: String,
}

/// `FLAIR_CHIP_CLASSES` (`lib/communities/plus.ts`).
fn chip_class(color: &str) -> &'static str {
    match color {
        "success" => "bg-site-success/15 text-site-success border-site-success/30",
        "warning" => "bg-site-warning/15 text-site-warning border-site-warning/30",
        "danger" => "bg-site-danger/15 text-site-danger border-site-danger/30",
        "neutral" => "bg-site-surface text-site-text-muted border-site-border",
        _ => "bg-site-bg-subtle text-site-accent border-site-accent/30",
    }
}

const CHIP: &str =
    "inline-flex max-w-full items-center rounded-full border px-2 py-0.5 text-rem-70 font-semibold leading-none ";

fn chip(flair: &Flair) -> String {
    [CHIP, chip_class(&flair.color)].concat()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Posting {
    pub ok: bool,
    pub reason: String,
    pub value: f64,
    pub remaining_ms: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Member {
    role_tags: Vec<String>,
    followed_flair_ids: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Sister {
    slug: String,
    name: String,
    icon: Option<String>,
    mutual: bool,
}

/// What `/extras` says beyond the rules.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Plus {
    pub flairs: Vec<Flair>,
    pub flair_required: bool,
    pub posting: Option<Posting>,
    pub sisters: Vec<Sister>,
    pub public_mod_log: bool,
    pub require_image_alt: bool,
    pub delisted_reason: Option<String>,
    pub member: Option<Member>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    kind: String,
    ends_at: Option<String>,
}

/// What a member's page asks for besides (`Page::member_asks`): their standing, and an offer of ownership.
pub(super) fn member_asks(slug: &str) -> Vec<String> {
    let of = |rest: &str| ["/api/communities/", &segment(slug), rest].concat();
    vec![of("/my-standing"), of("/handover")]
}

/// The answer `back` places before the badges, or nothing: a refusal here is no notice, not React's page.
fn soft<T: serde::de::DeserializeOwned>(answers: &Answers, back: usize) -> Option<T> {
    let answer = answers.0.get(answers.0.len().checked_sub(back)?)?;
    if !(200..300).contains(&answer.status) {
        return None;
    }
    serde_json::from_slice(&answer.body).ok()
}

/// A timeout or a ban the reader is under.
pub(super) struct Under {
    pub banned: bool,
    ends: Option<Moment>,
}

pub(super) fn standing(answers: &Answers) -> Option<Under> {
    #[derive(Deserialize)]
    struct Said {
        standing: Option<Standing>,
    }
    use_user()?;
    let held = soft::<Said>(answers, 3)?.standing?;
    Some(Under { banned: held.kind == "ban", ends: held.ends_at.as_deref().and_then(Moment::read) })
}

pub(super) fn standing_line(under: Option<&Under>) -> Option<AnyView> {
    let under = under?;
    let t = use_t("community-bans");
    // The browser says the day in the reader's own zone (`data-until`).
    let text = match (under.banned, under.ends.is_some()) {
        (false, true) => t.s("notice-timeout-until", "You are timed out until {{date}}. You can read but not post."),
        (false, false) => {
            t.s("notice-timeout-open", "You are timed out until a moderator lifts it. You can read but not post.")
        }
        (true, true) => t.s("notice-ban-until", "You are banned from this community until {{date}}."),
        (true, false) => t.s("notice-ban-open", "You are banned from this community until a moderator lifts it."),
    };
    let until = under.ends.map(|at| at.ms().to_string());
    let shown = match under.ends {
        Some(at) => text.replace("{{date}}", &at.day(Day::Long)),
        None => text.to_owned(),
    };
    Some(
        view! {
            <p
                role="status"
                class="t-body border-b border-(--lq-rule) px-4 py-3 text-site-text"
                data-until=until
                data-words=text.to_owned()
                data-time=(!under.banned).then_some("")
            >
                {shown}
            </p>
        }
        .into_any(),
    )
}

/// The head's row of actions for a member: Join or Joined, Members, More and RSS.
pub(super) fn actions(ctx: &Ctx, banned: bool, user: &User) -> AnyView {
    let t = use_t("feed");
    let more = (ctx.joined || !ctx.is_private).then(|| {
        let label = t.s("community-more", "More for this community");
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="more"
                aria-haspopup="menu"
                aria-expanded="false"
                aria-label=label
                title=label
            >
                {icon(Icon::MoreHorizontal, "")}
            </button>
        }
    });
    let join = (!banned).then(|| {
        let variant = if ctx.joined { Variant::Default } else { Variant::Primary };
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant=if ctx.joined { "default" } else { "primary" }
                data-size="sm"
                class=variant.class(Size::Sm)
                data-act="join"
                aria-pressed=ctx.joined.to_string()
            >
                {if ctx.joined { t.s("joined", "Joined") } else { t.s("join", "Join") }}
            </button>
        }
    });
    let admin = user.is_admin.then(|| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="danger"
                data-size="sm"
                class=Variant::Danger.class(Size::Sm)
                data-act="moderate"
            >
                {icon(Icon::ShieldAlert, "")}
                {use_t("c-moderation").s("moderate-button", "Moderate")}
            </button>
        }
    });
    view! {
        {join}
        <button
            type="button"
            data-slot="button"
            data-variant="default"
            data-size="sm"
            class=Variant::Default.class(Size::Sm)
            data-act="members"
        >
            {t.s("members-button", "Members")}
        </button>
        {more}
        {admin}
    }
    .into_any()
}

/// The offer of ownership, above everything, for the moderator it was made to.
pub(super) fn handover(answers: &Answers, ctx: &Ctx) -> Option<AnyView> {
    #[derive(Deserialize)]
    struct From {
        name: Option<String>,
        handle: Option<String>,
    }
    #[derive(Deserialize)]
    struct Offer {
        from: From,
    }
    #[derive(Deserialize)]
    struct Status {
        viewer: String,
        offer: Option<Offer>,
    }
    use_user()?;
    if ctx.role.as_deref() != Some("MOD") {
        return None;
    }
    let status: Status = soft(answers, 2)?;
    let offer = status.offer.filter(|_| status.viewer == "recipient")?;
    let t = use_t("community-handover");
    let from = offer.from.name.or_else(|| offer.from.handle.map(|h| ["@", &h].concat())).unwrap_or_default();
    let words = t.with("banner", "{{from}} offered you ownership of {{name}}", &[("from", &from), ("name", &ctx.name)]);
    let button = |act: &'static str, variant: Variant, label: &str, named: String| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant=if act == "accept" { "primary" } else { "default" }
                class=variant.class(Size::Default)
                data-act=act
                aria-label=named
            >
                {label.to_owned()}
            </button>
        }
    };
    let named = |key, english| t.with(key, english, &[("name", &ctx.name)]).into_owned();
    Some(
        view! {
            <div
                role="region"
                aria-label=t.s("banner-label", "Ownership offer")
                class="flex flex-wrap items-center justify-between gap-3 border-b border-(--lq-rule) px-3 py-3"
                data-handover=""
                data-say-accepted=named("accepted", "You now own {{name}}.")
                data-say-declined=t.s("declined", "Offer declined.")
                data-say-failed=t.s("error-generic", "Something went wrong. Try again.")
            >
                <p class="t-body">{words.into_owned()}</p>
                <div class="flex gap-2">
                    {button(
                        "accept",
                        Variant::Primary,
                        t.s("accept", "Accept"),
                        named("accept-named", "Accept ownership of {{name}}"),
                    )}
                    {button(
                        "decline",
                        Variant::Default,
                        t.s("decline", "Decline"),
                        named("decline-named", "Decline ownership of {{name}}"),
                    )}
                </div>
            </div>
        }
        .into_any(),
    )
}

/// What stands between the announcements and the composer: out of discovery, the image rule, the public log and the
/// related communities.
pub(super) fn notes(plus: &Plus, ctx: &Ctx) -> AnyView {
    let delisted = plus.delisted_reason.as_ref().map(|reason| {
        let words = use_t("admin-communities")
            .with("out-of-discovery", "This community is out of discovery: {{reason}}", &[("reason", reason)])
            .into_owned();
        view! { <p class="t-meta border-b border-(--lq-rule) py-2" dir="auto">{words}</p> }
    });
    let alt = plus.require_image_alt.then(|| {
        let words = use_t("community-alt-text").s("page-line", "Images here need a description.");
        view! { <p class="t-meta border-b border-(--lq-rule) px-4 py-3">{words}</p> }
    });
    let log = plus.public_mod_log.then(|| {
        let t = use_t("community-modlog");
        view! {
            <section aria-label=t.s("public-label", "Moderation log") class="border-b border-(--lq-rule) px-4 py-3">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="modlog"
                    data-name=ctx.name.clone()
                >
                    {t.s("public-link", "Moderation log")}
                </button>
            </section>
        }
    });
    view! { {delisted} {alt} {log} {related(&plus.sisters)} }.into_any()
}

fn related(sisters: &[Sister]) -> Option<AnyView> {
    if sisters.is_empty() {
        return None;
    }
    let t = use_t("f-communities-plus");
    let title = t.s("related-title", "Related communities");
    let rows = sisters
        .iter()
        .map(|s| {
            let mark = s.icon.clone().filter(|i| !i.is_empty()).unwrap_or_else(|| "👥".to_owned());
            view! {
                <li>
                    <a
                        class="flex items-center gap-2 rounded-site px-3 py-1.5 text-sm text-site-text hover:bg-site-surface-hover pointer-coarse:min-h-11"
                        href=localized(&["/c/", &segment(&s.slug)].concat())
                    >
                        <span aria-hidden="true">{mark}</span>
                        <span class="font-medium" dir="auto">{s.name.clone()}</span>
                        {s
                            .mutual
                            .then(|| {
                                view! {
                                    <span class="text-rem-65 font-semibold text-site-accent">
                                        {t.s("related-mutual", "Mutual")}
                                    </span>
                                }
                            })}
                    </a>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <nav aria-label=title class="border-b border-(--lq-rule) px-4 py-3">
                <h3 class="site-section-label mb-2 flex items-center gap-1.5">{icon(Icon::Link2, "h-3.5 w-3.5")} {title}</h3>
                <ul class="flex flex-wrap gap-2">{rows}</ul>
            </nav>
        }
        .into_any(),
    )
}

/// Why they may not post yet (`PostingNotice`). The wait is said in minutes, hours or days.
fn posting_notice(posting: &Posting) -> AnyView {
    let t = use_t("f-communities-plus");
    let wait = wait_words(posting.remaining_ms.unwrap_or_default());
    let value = (posting.value as u64).to_string();
    let n = posting.value as usize;
    let words = match posting.reason.as_str() {
        "email" => t
            .s("posting-email", "This community requires a verified email address before you can post. Verify your email in your account settings.")
            .to_owned(),
        "account_age" => t
            .count(
                "posting-account-age",
                "This community requires accounts at least {{days}} day old. You can post in {{wait}}.",
                "This community requires accounts at least {{days}} days old. You can post in {{wait}}.",
                n,
            )
            .replace("{{days}}", &value)
            .replace("{{wait}}", &wait),
        _ => t
            .count(
                "posting-member-age",
                "New members can post after {{minutes}} minute in this community. You can post in {{wait}}.",
                "New members can post after {{minutes}} minutes in this community. You can post in {{wait}}.",
                n,
            )
            .replace("{{minutes}}", &value)
            .replace("{{wait}}", &wait),
    };
    view! {
        <div role="status" class="m-3 flex items-start gap-3 p-4 text-sm text-site-text">
            {icon(Icon::ShieldAlert, "mt-0.5 h-4 w-4 shrink-0 text-site-warning")}
            <p>{words}</p>
        </div>
    }
    .into_any()
}

/// `formatDurationLong`: the two largest of days, hours and minutes.
fn wait_words(ms: f64) -> String {
    if ms <= 0.0 {
        return String::new();
    }
    let minutes = (ms / 60_000.0).ceil() as u64;
    let parts = [(minutes / 1440, "day"), (minutes / 60 % 24, "hour"), (minutes % 60, "minute")];
    parts
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .take(2)
        .map(|(n, unit)| format!("{n} {unit}{}", if n == 1 { "" } else { "s" }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The composer for a member who may write, or why not, and their roles under it.
pub(super) fn composer(plus: &Plus, ctx: &Ctx, under: Option<&Under>, image: Option<String>) -> AnyView {
    let t = use_t("f-communities-plus");
    let writing = (ctx.joined && under.is_none()).then(|| {
        if let Some(posting) = plus.posting.as_ref().filter(|p| !p.ok) {
            return posting_notice(posting);
        }
        let flairs = (!plus.flairs.is_empty()).then(|| {
            let label = if plus.flair_required {
                t.s("flair-required", "Choose a flair for your post (required)")
            } else {
                t.s("flair-optional", "Add a flair (optional)")
            };
            let chips = plus
                .flairs
                .iter()
                .map(|f| {
                    view! {
                        <button
                            type="button"
                            class=[&chip(f), "cp-flair cursor-pointer pointer-coarse:min-h-11"].join(" ")
                            data-act="pick-flair"
                            data-id=f.id.clone()
                            aria-pressed="false"
                        >
                            <span class="truncate">{f.name.clone()}</span>
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="px-4 pt-3" role="group" aria-label=t.s("flair-picker", "Post flair")>
                    <p class="mb-1.5 text-xs text-site-text-muted">{label}</p>
                    <div class="flex flex-wrap gap-1.5">{chips}</div>
                </div>
            }
        });
        view! {
            <div
                data-community-compose=ctx.id.clone()
                data-need-alt=plus.require_image_alt.then_some("")
                data-say-held=t.s("post-held", "Your post is being held for review by the community moderators.")
            >
                {flairs}
                <ComposerRow image=image />
            </div>
        }
        .into_any()
    });
    let roles = plus.member.as_ref().filter(|m| !m.role_tags.is_empty()).map(|m| {
        let tags = m
            .role_tags
            .iter()
            .map(|r| view! { <span class="rounded-full border border-site-border px-2 py-px">{r.clone()}</span> })
            .collect_view();
        view! {
            <p class="flex flex-wrap items-center gap-1.5 pt-2 text-xs text-site-text-muted">
                {t.s("your-roles", "Your roles:")} {tags}
            </p>
        }
    });
    view! { {writing} {roles} }.into_any()
}

/// The flairs as a filter of the posts: each is a link, and the chosen one leads back.
pub(super) fn filter(plus: &Plus, ctx: &Ctx, chosen: Option<&str>) -> Option<AnyView> {
    if plus.flairs.is_empty() {
        return None;
    }
    let t: T = use_t("f-communities-plus");
    let base = localized(&["/c/", &segment(&ctx.slug)].concat());
    let chips = plus
        .flairs
        .iter()
        .map(|f| {
            let on = chosen == Some(f.id.as_str());
            let to = if on { base.clone() } else { [&base, "?flair=", &segment(&f.id)].concat() };
            view! {
                <a
                    class=[&chip(f), "cp-flair pointer-coarse:min-h-11"].join(" ")
                    href=to
                    aria-current=on.then_some("true")
                >
                    <span class="truncate">{f.name.clone()}</span>
                </a>
            }
        })
        .collect_view();
    let follow = chosen.zip(plus.member.as_ref()).map(|(id, member)| {
        let on = member.followed_flair_ids.iter().any(|f| f == id);
        let ids = serde_json::to_string(&member.followed_flair_ids).unwrap_or_default();
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="sm"
                class=Variant::Ghost.class(Size::Sm)
                data-act="follow-flair"
                data-id=id.to_owned()
                data-followed=ids
                data-say-on=t.s("flair-unfollow", "Following (tap to unfollow)")
                data-say-off=t.s("flair-follow", "Follow this flair")
            >
                {if on {
                    t.s("flair-unfollow", "Following (tap to unfollow)")
                } else {
                    t.s("flair-follow", "Follow this flair")
                }}
            </button>
        }
    });
    Some(
        view! {
            <div class="flex flex-wrap items-center gap-1.5 pb-3" role="group" aria-label=t.s("flair-filter", "Filter by flair")>
                <a
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=Variant::Default.class(Size::Sm)
                    href=base
                    aria-current=chosen.is_none().then_some("true")
                >
                    {t.s("flair-all", "All posts")}
                </a>
                {chips}
                {follow}
            </div>
        }
        .into_any(),
    )
}
