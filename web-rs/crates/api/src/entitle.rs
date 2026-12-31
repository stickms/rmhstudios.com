//! What a member has paid for (`lib/entitlements`).

use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Reply;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Free,
    Starter,
    Pro,
    Enterprise,
}

impl Tier {
    fn of_plan(plan: &str) -> Tier {
        match plan {
            "starter" => Tier::Starter,
            "pro" => Tier::Pro,
            "enterprise" => Tier::Enterprise,
            _ => Tier::Free,
        }
    }

    /// Plan names are not the names readers see.
    fn label(self) -> &'static str {
        match self {
            Tier::Free => "Free",
            Tier::Starter => "Pro",
            Tier::Pro => "Max",
            Tier::Enterprise => "Enterprise",
        }
    }
}

/// `getUserTier`: the best of a member's subscriptions and gifts, kept for a minute under Node's key.
pub async fn tier(app: &App, member: &str) -> Result<Tier, Fail> {
    let load = async || {
        let subscriptions = r#"select plan, status from "Subscription" where "referenceId" = $1"#;
        let gifts = r#"select tier from gift_membership where "userId" = $1 and "expiresAt" > $2"#;
        let now = At::now();
        let (subscriptions, gifts) = futures_util::future::try_join(
            app.db.all("subscription.ofMember", subscriptions, &[&member]),
            app.db.all("giftMembership.ofMember", gifts, &[&member, &now]),
        )
        .await?;
        let mut best = Tier::Free;
        for row in &subscriptions {
            let (plan, status): (Option<&str>, Option<&str>) = (row.try_get(0)?, row.try_get(1)?);
            if matches!(status, Some("active" | "trialing")) {
                best = best.max(Tier::of_plan(plan.unwrap_or_default()));
            }
        }
        for row in &gifts {
            best = best.max(Tier::of_plan(row.try_get(0)?));
        }
        Ok(best)
    };
    app.cache.get(&format!("entitlements:tier:{member}"), Keep::ms(60_000), load).await.map(|tier| *tier)
}

/// A part of the site that a plan opens (`MemberFeature`).
#[derive(Clone, Copy, Debug)]
pub struct Feature {
    pub id: &'static str,
    pub least: Tier,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Upgrade {
    error: &'static str,
    feature: &'static str,
    required_tier: Tier,
    required_tier_label: &'static str,
    upgrade_href: String,
}

impl Feature {
    /// The 402 for a member whose plan does not have it.
    pub fn refusal(self) -> Result<Reply, Fail> {
        let body = Upgrade {
            error: "upgrade_required",
            feature: self.id,
            required_tier: self.least,
            required_tier_label: self.least.label(),
            upgrade_href: format!("/store?tab=membership&feature={}", self.id),
        };
        Ok(Reply::json(&body)?.status(http::StatusCode::PAYMENT_REQUIRED))
    }
}

pub const VOICE_MESSAGES: Feature = Feature { id: "voice-messages", least: Tier::Free };
pub const SPEEDRUN_SUBMIT: Feature = Feature { id: "speedrun-submit", least: Tier::Free };
pub const AD_FREE: Feature = Feature { id: "ad-free", least: Tier::Starter };
pub const CUSTOM_EMOJI: Feature = Feature { id: "custom-emoji", least: Tier::Starter };
pub const STICKER_PACKS: Feature = Feature { id: "sticker-packs", least: Tier::Starter };
pub const TRASH_EXTENDED: Feature = Feature { id: "trash-extended", least: Tier::Starter };
pub const TYPING_ANALYTICS: Feature = Feature { id: "typing-analytics", least: Tier::Starter };
pub const LADDER_AI_PREP: Feature = Feature { id: "ladder-ai-prep", least: Tier::Starter };
pub const API_ACCESS: Feature = Feature { id: "api-access", least: Tier::Starter };
pub const BULK_CONTENT: Feature = Feature { id: "bulk-content", least: Tier::Pro };
pub const PROFILE_BADGE: Feature = Feature { id: "profile-badge", least: Tier::Pro };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_plan() {
        let reply = BULK_CONTENT.refusal().unwrap();
        assert_eq!(reply.status, 402);
        let body = r#"{"error":"upgrade_required","feature":"bulk-content","requiredTier":"pro","requiredTierLabel":"Max","upgradeHref":"/store?tab=membership&feature=bulk-content"}"#;
        assert_eq!(reply.body, body);
    }
}
