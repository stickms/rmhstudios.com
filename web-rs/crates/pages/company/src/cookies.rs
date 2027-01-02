use leptos::prelude::*;

use super::legal::{LegalLayout, LegalSummaryBox, Summary};
use crate::i18n::use_t;

#[component]
pub fn CookiesPage() -> impl IntoView {
    let t = use_t("pages");
    view! {
        <LegalLayout title=t.s("cookie-policy-title", "Cookie Policy") updated_date="June 11, 2025">
            <LegalSummaryBox kind=Summary::Cookies />
            <h2>{t.s("cookie-what-heading", "1. What Are Cookies")}</h2>
            <p>
                {t
                    .s(
                        "cookie-what-body",
                        "Cookies are small text files placed on your device by websites you visit. They are widely used to make websites work, or to work more efficiently, as well as to provide information to site owners. Similar technologies — including local storage, session storage, and pixel tags — may be used for comparable purposes and are covered by this policy.",
                    )}
            </p>
            <h2>{t.s("cookie-how-heading", "2. How We Use Cookies")}</h2>
            <p>
                {t
                    .s(
                        "cookie-how-intro",
                        "RMHStudios uses cookies and similar technologies for the following purposes:",
                    )}
            </p>
            <ul>
                <li>
                    <strong>{t.s("cookie-essential-label", "Essential cookies")}</strong>
                    {t
                        .s(
                            "cookie-essential-desc",
                            " — Required for the Services to function. These include session tokens, authentication state, and security cookies. They cannot be disabled without impacting functionality.",
                        )}
                </li>
                <li>
                    <strong>{t.s("cookie-preference-label", "Preference cookies")}</strong>
                    {t
                        .s(
                            "cookie-preference-desc",
                            " — Used to remember choices you make, such as your selected theme or language preference, so you do not need to re-enter them on each visit.",
                        )}
                </li>
                <li>
                    <strong>{t.s("cookie-analytics-label", "Analytics cookies")}</strong>
                    {t
                        .s(
                            "cookie-analytics-desc",
                            " — Help us understand how visitors interact with the Services by collecting and reporting information anonymously. We use this data to improve performance and usability.",
                        )}
                </li>
                <li>
                    <strong>{t.s("cookie-performance-label", "Performance cookies")}</strong>
                    {t
                        .s(
                            "cookie-performance-desc",
                            " — Monitor site load times, error rates, and other technical metrics to maintain and improve infrastructure.",
                        )}
                </li>
                <li>
                    <strong>{t.s("cookie-advertising-label", "Advertising cookies")}</strong>
                    {t
                        .s(
                            "cookie-advertising-desc",
                            " — Set by Google AdSense on pages that display ads, to serve the ad, cap how often you see the same one, and detect invalid traffic. They are only set after you answer the cookie notice, are never set for members on a paid plan, and are never set on sign-in, settings, wallet, checkout or messages pages.",
                        )}
                </li>
            </ul>
            <h2>{t.s("cookie-third-party-heading", "3. Third-Party Cookies")}</h2>
            <p>
                {t
                    .s(
                        "cookie-third-party-body",
                        "Some pages on our Services may include content from or links to third-party services (for example, embedded video players or analytics providers). These third parties may set their own cookies, which are governed by their respective privacy and cookie policies. RMHStudios has no control over these cookies.",
                    )}
            </p>
            <p>
                {t
                    .s(
                        "cookie-advertising-body",
                        "Some pages carry advertising served by Google AdSense, which is how the free tier of the Services is paid for. Google acts as a third-party vendor and may use cookies and similar identifiers to serve and measure ads. If you choose “Essential only” in the cookie notice, we ask Google for non-personalised advertising: the ads you see are then based on the page you are reading rather than on a profile of you. Note that non-personalised advertising still uses a limited amount of storage for frequency capping and fraud detection.",
                    )}
            </p>
            <p>
                {t
                    .s(
                        "cookie-advertising-controls",
                        "You can change or withdraw your choice at any time under Settings → Privacy & data, review or change your Google ad settings at adssettings.google.com, and opt out of personalised advertising from participating vendors at aboutads.info/choices. Members on any paid plan are never shown ads and never have advertising cookies set.",
                    )}
            </p>
            <h2>{t.s("cookie-choices-heading", "4. Your Choices")}</h2>
            <p>
                {t
                    .s(
                        "cookie-choices-intro",
                        "Most web browsers allow you to control cookies through their settings. You can typically:",
                    )}
            </p>
            <ul>
                <li>{t.s("cookie-choice-delete", "Delete all cookies currently stored on your device.")}</li>
                <li>{t.s("cookie-choice-block", "Block cookies from being set in future.")}</li>
                <li>
                    {t.s("cookie-choice-first-party", "Allow only first-party cookies (blocking third-party cookies).")}
                </li>
                <li>
                    {t.s("cookie-choice-notify", "Configure browser settings to notify you when a cookie is placed.")}
                </li>
            </ul>
            <p>
                {t
                    .s(
                        "cookie-choices-note",
                        "Please note that disabling certain cookies may affect the functionality of the Services. Essential cookies cannot be disabled without impacting your ability to use core features.",
                    )}
            </p>
            <h2>{t.s("cookie-retention-heading", "5. Retention")}</h2>
            <p>
                {t
                    .s(
                        "cookie-retention-body",
                        "Session cookies expire when you close your browser. Persistent cookies remain on your device until they expire or you delete them. The specific duration of each cookie varies; preference and analytics cookies typically expire within 12 months.",
                    )}
            </p>
            <h2>{t.s("cookie-changes-heading", "6. Changes to This Policy")}</h2>
            <p>
                {t
                    .s(
                        "cookie-changes-body",
                        "We may update this Cookie Policy from time to time. We will post the updated version on this page with a revised “Last updated” date.",
                    )}
            </p>
            <h2>{t.s("cookie-contact-heading", "7. Contact")}</h2>
            <p>
                {t.s("cookie-contact-body", "If you have questions about how we use cookies, please contact us at")}
                {" "} <strong>{"privacy@rmhstudios.com"}</strong> {"."}
            </p>
        </LegalLayout>
    }
}
