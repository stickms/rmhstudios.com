//! The member's own pages of the ladder (settings, alerts, resume) and the staff's (companies, health, review), ported
//! from `app/routes/rmhladder/`. `browser/manage.rs` is what they do: a write, then this page asked for again.

use leptos::prelude::*;
use site_ui::address::Address;
use site_ui::pages::{Drawn, Head, PAGE, Page, drawn};
use site_ui::viewer::Viewer;

mod alerts;
mod companies;
mod health;
mod kit;
mod resume;
mod review;
mod settings;

/// Every one of them takes the same sheets (`scripts/web-rs/app-sheets.ts`).
const MEMBER: Page = Page {
    route: "/rmhladder/settings",
    description: "Your RMH Ladder account.",
    bare: true,
    script: true,
    parts: &["ladder_manage"],
    ..PAGE
};

pub static PAGES: &[Page] = &[
    Page {
        path: "/rmhladder/settings",
        title: "Settings | RMH Ladder | RMH Studios",
        member_asks: Some(|_| vec!["/api/rmhladder/settings".into()]),
        draw: settings::draw,
        ..MEMBER
    },
    Page {
        path: "/rmhladder/alerts",
        title: "Alerts | RMH Ladder | RMH Studios",
        member_asks: Some(|_| vec!["/api/rmhladder/alerts".into()]),
        draw: alerts::draw,
        ..MEMBER
    },
    Page {
        path: "/rmhladder/resume",
        title: "Resume | RMH Ladder | RMH Studios",
        member_asks: Some(|_| vec!["/api/rmhladder/resume".into()]),
        draw: resume::draw,
        ..MEMBER
    },
    Page {
        path: "/rmhladder/companies",
        title: "Companies | RMH Ladder | RMH Studios",
        member_asks: Some(companies::asks),
        draw: companies::draw,
        ..MEMBER
    },
    Page {
        path: "/rmhladder/health",
        title: "Health | RMH Ladder | RMH Studios",
        member_asks: Some(|_| vec!["/api/rmhladder/health".into()]),
        draw: health::draw,
        ..MEMBER
    },
    Page {
        path: "/rmhladder/review",
        title: "Review queue | RMH Ladder | RMH Studios",
        member_asks: Some(review::asks),
        draw: review::draw,
        ..MEMBER
    },
];

/// The reader, if there is one: none of these pages is drawn for a visitor, whom React sends to sign in.
fn signed_in(admin_only: bool) -> Option<()> {
    let viewer = use_context::<StoredValue<Viewer>>()?;
    viewer.with_value(|v| v.user.as_ref().is_some_and(|u| u.is_admin || !admin_only)).then_some(())
}

/// `noindexHead(..)` in the frame.
fn page(address: &Address, title: &str, body: impl IntoView + 'static) -> Option<Drawn> {
    let head = Head {
        title: [title, " | RMH Ladder | RMH Studios"].concat(),
        description: "Your RMH Ladder account.".into(),
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(crate::pages::shell::frame(body.into_any())).map(|d| d.with_head(head))
}
