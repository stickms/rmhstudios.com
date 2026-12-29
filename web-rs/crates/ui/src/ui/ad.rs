//! A place for an advertisement (`components/ads/AdSlot.tsx`). It is hidden and empty in the server's HTML: whether this
//! reader may be shown one is in their browser, where `lib/ads/widget.ts` asks and fills it.

use std::sync::atomic::Ordering;

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::shell::cookie::ADS;
use crate::viewer::use_user;

/// None in a build that serves no ads. A member's plan is written on it; one that is not known counts as paid.
pub fn ad(placement: &'static str, class: &'static str) -> Option<impl IntoView> {
    let tier = use_user().map(|user| user.tier.unwrap_or_else(|| "unknown".into()));
    ADS.load(Ordering::Relaxed).then(|| {
        let label = ["ad-", placement].concat();
        let named = label.clone();
        view! {
            <div
                hidden=""
                data-slot="ad-slot"
                data-ad-placement=placement
                data-tier=tier
                role="complementary"
                aria-labelledby=named
                class=format!("overflow-hidden py-4 {class}")
            >
                <p id=label class="site-kicker mb-2 text-site-text-muted">
                    {use_t("common").s("ad-label", "Advertisement")}
                </p>
            </div>
        }
    })
}
