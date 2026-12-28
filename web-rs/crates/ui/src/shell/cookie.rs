//! The cookie notice as the server draws it (`components/site/CookieConsent.tsx`): in the page from the first paint,
//! hidden for a browser that already chose by `html.cookie-consented`. Its buttons are `browser/cookie.rs`.

use std::sync::atomic::{AtomicBool, Ordering};

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::Button;

/// Whether the build serves ads, which the notice then says. The server sets it from the bridge.
pub static ADS: AtomicBool = AtomicBool::new(false);

#[component]
pub fn CookieNotice() -> impl IntoView {
    let t = use_t("common");
    let text = if ADS.load(Ordering::Relaxed) {
        t.s(
            "cookie-consent-text-ads",
            "We use essential cookies to run the site, privacy-friendly analytics to improve it, and advertising cookies to fund it. Choosing “Essential only” keeps the ads but stops them being personalised.",
        )
    } else {
        t.s(
            "cookie-consent-text",
            "We use essential cookies to run the site and privacy-friendly analytics to improve it.",
        )
    };
    view! {
        <section
            aria-label=t.s("cookie-consent-label", "Cookie notice")
            data-floating="cookie"
            class="surface-overlay glass-opaque bottom-above-dock fixed inset-x-3 z-40 mx-auto max-w-2xl rounded-site p-5"
        >
            <div class="flex flex-col gap-3 sm:flex-row sm:items-center">
                {icon(Icon::Cookie, "hidden h-5 w-5 shrink-0 text-site-accent sm:block")}
                <p class="flex-1 text-sm text-site-text-muted">
                    {text} " "
                    <a
                        href="/cookies"
                        aria-label=t.s("cookie-consent-learn-aria", "Learn more about our cookie policy")
                        class="text-site-accent hover:underline"
                    >
                        {t.s("cookie-consent-learn", "Learn more")}
                    </a>
                </p>
                <div class="flex shrink-0 gap-2">
                    <Button act="essential" label=t.s("cookie-consent-essential", "Essential only") />
                    <Button act="all" label=t.s("cookie-consent-accept", "Accept all") />
                </div>
            </div>
        </section>
    }
}
