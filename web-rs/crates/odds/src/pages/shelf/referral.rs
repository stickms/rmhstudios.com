//! `/ref/$code` (`app/routes/ref.$code.tsx`): the code is kept in the browser and the visitor sent on; the claim is
//! the app's.

use leptos::prelude::*;
use site_ui::Page;
use site_ui::i18n::use_t;
use site_ui::pages::{Head, PAGE, drawn};
use site_ui::viewer::Viewer;

pub const PAGE_TITLE: &str = "Join RMH Studios";

pub const REFERRAL: Page = Page {
    path: "/ref/:code",
    route: "/ref/:code",
    title: PAGE_TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["odds_shelf_ref"],
    draw: |address, _| {
        let code = address.param("code").to_owned();
        let member = use_context::<StoredValue<Viewer>>().is_some_and(|viewer| viewer.with_value(|v| v.user.is_some()));
        let t = use_t("site");
        drawn(view! {
            <div class="grid min-h-dvh place-items-center bg-site-bg" data-odds-ref=code data-member=member.then_some("1")>
                <p role="status" class="t-meta text-site-text-muted">
                    {t.s("ref-redirecting", "Taking you to RMH Studios…")}
                </p>
            </div>
        })
        .map(|drawn| {
            drawn.with_head(Head {
                title: PAGE_TITLE.into(),
                description: DESCRIPTION.into(),
                path: address.path.to_string(),
                noindex: true,
                no_canonical: true,
                ..Head::default()
            })
        })
    },
    ..PAGE
};

const DESCRIPTION: &str = "You were invited to RMH Studios.";
