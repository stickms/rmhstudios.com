//! The frame of /terms, /privacy, /cookies and /copyright, and the plain-language box at the top of three of them.

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;

/// A legal document in the site's one reading column: its title, its date and its prose, styled by
/// `.legal-content__body` (components/lockdown/lockdown.css).
#[component]
pub fn LegalLayout(title: &'static str, updated_date: &'static str, children: Children) -> impl IntoView {
    let t = use_t("c-lockdown");
    view! {
        <PageLayout
            title=title
            description=t.with("last-updated", "Last updated: {{date}}", &[("date", &updated_date)])
        >
            <article class="legal-content__body">{children()}</article>
        </PageLayout>
    }
}

#[derive(Clone, Copy)]
pub enum Summary {
    Privacy,
    Terms,
    Cookies,
}

/// The document in plain words. Written by hand from the page it sits on: when that page changes, re-check this.
#[component]
pub fn LegalSummaryBox(kind: Summary) -> impl IntoView {
    let t = use_t("f-access");
    let lines = match kind {
        Summary::Privacy => vec![
            t.s("sum-privacy-1", "We collect what you give us (name, email, account details), how you use the site (pages, features, device identifiers) and technical data (IP address, browser, operating system, screen size)."),
            t.s("sum-privacy-2", "We use it to run and improve the site, handle early-access requests, keep things secure, meet legal duties, and send product updates only if you opted in."),
            t.s("sum-privacy-3", "We do not sell your personal data. We share it with service providers who help run the site, with authorities when the law requires it, and in a merger or sale."),
            t.s("sum-privacy-4", "Depending on where you live you can ask to access, correct, delete, restrict or move your data, or object to some uses. Write to privacy@rmhstudios.com."),
            t.s("sum-privacy-5", "The site is not for people under 18, and your data may be processed in other countries."),
        ],
        Summary::Terms => vec![
            t.s("sum-terms-1", "You must be at least 18 to use the site, and using it means you accept these terms."),
            t.s("sum-terms-2", "Do not break the law, try to get into systems you should not, send harmful content, reverse engineer the software, scrape it without written consent, or disrupt it."),
            t.s("sum-terms-3", "The content and software belong to RMHStudios or its licensors."),
            t.s("sum-terms-4", "Early-access and beta features come with no warranty and can change or end at any time."),
            t.s("sum-terms-5", "The site is provided as is, and our liability is limited as far as the law allows. We can change the terms, and continuing to use the site means you accept the new ones."),
        ],
        Summary::Cookies => vec![
            t.s("sum-cookies-1", "We use cookies and similar storage for essentials such as sign-in and security, for remembering choices like theme and language, for analytics and performance, and for advertising."),
            t.s("sum-cookies-2", "Ad cookies come from Google AdSense, only after you answer the cookie notice. They are never set for paid members, and never on sign-in, settings, wallet, checkout or messages pages."),
            t.s("sum-cookies-3", "You can change your choice any time under Settings, Privacy and data, and through your browser. Blocking essential cookies will break parts of the site."),
            t.s("sum-cookies-4", "Preference and analytics cookies typically expire within 12 months."),
        ],
    };
    view! {
        <aside
            class="not-prose mb-8 border-y border-site-border py-4"
            aria-label=t.s("sum-label", "Plain-language summary")
        >
            <p class="mb-3 flex items-center gap-2 text-sm font-semibold text-site-text">
                {icon(Icon::FileText, "h-4 w-4")} {t.s("sum-title", "In plain language")}
            </p>
            <ul class="mb-0 list-disc space-y-2 ps-5 text-sm text-site-text">
                {lines.into_iter().map(|line| view! { <li class="text-sm leading-normal">{line}</li> }).collect_view()}
            </ul>
            <p class="mt-3 mb-0 text-xs text-site-text-muted">
                {t.s("sum-disclaimer", "This is a summary, not the legal text. The full policy below is what applies.")}
            </p>
        </aside>
    }
}
