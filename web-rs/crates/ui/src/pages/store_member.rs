//! The Membership tab (`components/membership/`): the plan you are on (or the recommended one) huge in front, the four
//! plans beside it, and what they unlock under them.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::store::{context, purse};
use crate::address::Address;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Membership {
    tier: Option<String>,
}

const TIERS: [&str; 4] = ["free", "starter", "pro", "enterprise"];
const PRICES: [&str; 4] = ["$0", "$20", "$100", "Custom"];

fn rank(tier: &str) -> usize {
    TIERS.iter().position(|t| *t == tier).unwrap_or(0)
}

/// A plan's name, its billing period and what it holds (`planCopy`).
pub(super) fn plan(at: usize) -> (&'static str, &'static str, Vec<&'static str>) {
    let t = use_t("site");
    match at {
        0 => (
            t.s("plan-free-name", "Free"),
            t.s("plan-free-period", "/forever"),
            vec![
                t.s("plan-free-feature-1", "Community feed & profiles"),
                t.s("plan-free-feature-2", "Public Pages, Builds & Library"),
                t.s("plan-free-feature-3", "Standard support"),
            ],
        ),
        1 => (
            t.s("plan-starter-name", "Pro"),
            t.s("plan-starter-period", "/mo"),
            vec![
                t.s("plan-starter-feature-1", "Everything in Free"),
                t.s("plan-starter-feature-2", "All premium features"),
                t.s("plan-starter-feature-3", "RMH API access"),
                t.s("plan-starter-feature-4", "Priority support"),
            ],
        ),
        2 => (
            t.s("plan-pro-name", "Max"),
            t.s("plan-pro-period", "/mo"),
            vec![
                t.s("plan-pro-feature-1", "Everything in Pro"),
                t.s("plan-pro-feature-2", "Verified profile badge"),
                t.s("plan-pro-feature-3", "Early access to new tools"),
                t.s("plan-pro-feature-4", "Dedicated support"),
            ],
        ),
        _ => (
            t.s("plan-enterprise-name", "Enterprise"),
            "",
            vec![
                t.s("plan-enterprise-feature-1", "Everything in Max"),
                t.s("plan-enterprise-feature-2", "Seats for your team"),
                t.s("plan-enterprise-feature-3", "Custom contract & invoicing"),
                t.s("plan-enterprise-feature-4", "SLA & onboarding"),
            ],
        ),
    }
}

/// A gated feature's name and line (`featureCopy`).
fn feature(id: &str) -> Option<(&'static str, &'static str)> {
    let t = use_t("feed");
    Some(match id {
        "ad-free" => (
            t.s("feature-ad-free", "No ads"),
            t.s("feature-ad-free-blurb", "Free accounts are paid for by ads. A membership removes them everywhere — and the ad script is never even fetched, so nothing is loaded to be blocked."),
        ),
        "custom-emoji" => (
            t.s("feature-custom-emoji", "Custom emoji"),
            t.s("feature-custom-emoji-blurb", "Upload your own emoji and use them anywhere on the site — posts, comments, messages and reactions."),
        ),
        "sticker-packs" => (
            t.s("feature-sticker-packs", "Sticker & emoji packs"),
            t.s("feature-sticker-packs-blurb", "Build packs of your own stickers and emoji and publish them. Anyone can subscribe to your packs and use them — free accounts included."),
        ),
        "voice-messages" => (
            t.s("feature-voice-messages", "Longer voice messages"),
            t.s("feature-voice-messages-blurb", "Everyone gets voice messages. Members get longer ones at better quality — up to 10 minutes."),
        ),
        "bulk-content" => (
            t.s("feature-bulk-content", "Bulk content tools"),
            t.s("feature-bulk-content-blurb", "Clean up thousands of posts, follows or bookmarks in one pass, with a preview before anything happens."),
        ),
        "trash-extended" => (
            t.s("feature-trash-extended", "Longer recovery window"),
            t.s("feature-trash-extended-blurb", "Deleted posts are recoverable for 30 days on a free account, and 90 days with a membership."),
        ),
        "typing-analytics" => (
            t.s("feature-typing-analytics", "RMHType analytics"),
            t.s("feature-typing-analytics-blurb", "A per-key heatmap of your speed and accuracy, and practice runs generated from your own worst keys."),
        ),
        "ladder-ai-prep" => (
            t.s("feature-ladder-ai-prep", "Interview prep"),
            t.s("feature-ladder-ai-prep-blurb", "Turn any tracked application into a prep sheet: likely questions, your own stories matched to the posting."),
        ),
        "speedrun-submit" => (
            t.s("feature-speedrun-submit", "Speedrun leaderboards"),
            t.s("feature-speedrun-submit-blurb", "Submit verified runs to per-category leaderboards. Free for everyone."),
        ),
        "api-access" => (
            t.s("feature-api-access", "Developer API"),
            t.s("feature-api-access-blurb", "Programmatic access to the platform, with webhooks and image upload."),
        ),
        "profile-badge" => (
            t.s("feature-profile-badge", "Profile badge"),
            t.s("feature-profile-badge-blurb", "A badge on your profile and beside your name."),
        ),
        _ => return None,
    })
}

/// What can be done about one plan; `lead` marks the one primary.
fn action(at: usize, tier: Option<&str>, lead: bool) -> AnyView {
    let t = use_t("site");
    let held = tier.map(rank);
    let paid = held.is_some_and(|h| h > 0);
    let variant = if lead { Variant::Primary } else { Variant::Default };
    let name = if lead { "primary" } else { "default" };
    let class = variant.class(Size::Default);
    let said = |text: &'static str| view! { <p class="store-state">{text}</p> }.into_any();
    let link = |href: &'static str, text: &'static str| {
        view! { <a data-slot="button" data-variant=name class=class href=href>{text}</a> }.into_any()
    };
    match held {
        Some(h) if h == at => said(t.s("your-current-plan", "Your current plan")),
        Some(h) if h > at => said(t.s("plan-included", "Included in your plan")),
        Some(_) if at == 0 => said(t.s("free-forever", "Free forever")),
        None if at == 0 => link("/login", t.s("plan-create-account", "Create an account")),
        _ if at == 3 => {
            link("mailto:team@rmhstudios.com?subject=Enterprise%20plan", t.s("contact-team", "Contact team"))
        }
        _ => view! {
            <button type="button" data-slot="button" data-variant=name class=class data-plan=TIERS[at]>
                {if paid { t.s("upgrade", "Upgrade") } else { t.s("subscribe", "Subscribe") }}
            </button>
        }
        .into_any(),
    }
}

pub(super) fn membership(address: &Address, answers: &Answers) -> Option<AnyView> {
    let (ctx, _) = context(answers)?;
    let found: Membership = answers.found(1)?;
    let t = use_t("site");
    let words = ctx.t;
    let tier = found.tier.as_deref();
    let held = tier.map_or(0, rank);
    // The recommended plan while the reader is below it; else the plan they have.
    let recommended = held < 2;
    let shown = if recommended { 2 } else { held };
    let (name, period, _) = plan(shown);
    let paid = tier.is_some() && held > 0;
    let portal = paid.then(|| {
        let (variant, class) = if recommended {
            ("default", Variant::Default.class(Size::Default))
        } else {
            ("primary", Variant::Primary.class(Size::Default))
        };
        view! {
            <button type="button" data-slot="button" data-variant=variant class=class data-portal="">
                {t.s("manage-billing", "Manage billing")}
            </button>
        }
    });
    let current = paid
        .then(|| t.with("membership-current-line", "You are on {{plan}}.", &[("plan", &plan(held).0)]).into_owned());
    let status = address.query("status").and_then(|s| match s {
        "success" => Some(t.s("membership-status-success", "Payment received. Your membership is being activated.")),
        "cancelled" => Some(t.s("status-cancelled", "Checkout cancelled. No charge was made.")),
        _ => None,
    });
    let plans = (0..4)
        .map(|at| {
            let (name, period, holds) = plan(at);
            let is = tier.is_some() && held == at;
            view! {
                <li class="store-plan" data-current=is.then_some("")>
                    <h2 class="store-plan__name">{name}</h2>
                    {if is {
                        Some(view! { <span class="store-state">{t.s("current-badge", "Current")}</span> })
                    } else {
                        (at == 2).then(|| view! { <span class="store-state">{t.s("most-popular", "Most popular")}</span> })
                    }}
                    <p class="store-plan__price">
                        {PRICES[at]} <span class="store-legend">{period}</span>
                    </p>
                    <ul class="store-plan__holds">
                        {holds.into_iter().map(|h| view! { <li>{h}</li> }).collect_view()}
                    </ul>
                    {action(at, tier, false)}
                </li>
            }
        })
        .collect_view();
    let wanted = address.query("feature");
    let mut features: Vec<&(String, String)> = ctx.built.features.iter().collect();
    // The one the reader was sent here for comes first.
    features.sort_by_key(|(id, _)| Some(id.as_str()) != wanted);
    let rows = features
        .into_iter()
        .filter_map(|(id, min)| {
            let (label, line) = feature(id)?;
            let badge = if tier.is_some() && held >= rank(min) {
                words.s("feature-included", "Included")
            } else if min == "free" {
                words.s("feature-free", "Free")
            } else {
                ["Free", "Pro", "Max", "Enterprise"][rank(min)]
            };
            Some(view! {
                <li aria-current=(Some(id.as_str()) == wanted).then_some("true")>
                    <span class="store-row__what">
                        <span class="store-row__title">{label}</span>
                        <span>{line}</span>
                    </span>
                    <span class="store-state">{badge}</span>
                </li>
            })
        })
        .collect_view();
    Some(
        view! {
            <div class="store-body" data-tab="membership" data-query="tab=membership">
                <div class="store-top">{purse(&ctx)}</div>
                {status
                    .map(|status| {
                        view! {
                            <p class="store-status" role="status">
                                <span>{status}</span>
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="default"
                                    class=Variant::Default.class(Size::Default)
                                    data-dismiss=""
                                >
                                    {t.s("status-dismiss", "Dismiss")}
                                </button>
                            </p>
                        }
                    })}
                <div class="store-floor" data-failed=t.s("membership-action-failed", "Could not reach billing. Try again.")>
                    <section class="store-front store-front--plan" aria-label=name>
                        {current.map(|line| view! { <p class="store-bundle__line">{line}</p> })}
                        <p class="store-plan__hero">{name}</p>
                        <p class="store-front__price">
                            {PRICES[shown]} <span class="store-legend">{period}</span>
                        </p>
                        <div class="store-actions">
                            {recommended.then(|| action(2, tier, true))} {portal}
                        </div>
                        <p class="store-legend">
                            {t.s("billing-footnote", "Billed monthly · cancel anytime · secure checkout by Stripe")}
                        </p>
                    </section>
                    <ul class="store-shelves store-plans">{plans}</ul>
                </div>
                <section class="store-looks" aria-labelledby="unlocks-title">
                    <h2 id="unlocks-title" class="t-heading">
                        {words.s("membership-features-title", "What a membership unlocks")}
                    </h2>
                    <p>
                        {words
                            .s("membership-features-lead", "Each feature is included from the plan named beside it. Packs made by members can be installed and used by anyone, free accounts included.")}
                    </p>
                    <ul class="store-sell">{rows}</ul>
                </section>
            </div>
        }
        .into_any(),
    )
}
