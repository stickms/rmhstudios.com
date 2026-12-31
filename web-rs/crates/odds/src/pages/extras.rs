//! The pages with a look of their own: /design, /black-lives-matter, /sohumbum and the Sohum tracker. /offline stays
//! React's (the service worker keeps that document for when nothing else loads), and so does /kaikaidebtcounter.

mod blm;
mod bum;
mod design;
pub(crate) mod fmt;
mod tracker;

use site_ui::Page;
use site_ui::icons::{Icon, markup};
use site_ui::pages::PAGE;

/// lucide's `size={n}`.
fn sized(icon: Icon, n: u8) -> String {
    markup(icon, "").replacen(r#"width="24" height="24""#, &format!(r#"width="{n}" height="{n}""#), 1)
}

pub static PAGES: &[Page] = &[
    Page {
        path: "/design",
        route: "/design",
        title: design::TITLE,
        description: design::DESCRIPTION,
        script: true,
        bare: true,
        parts: &["odds_reveal"],
        draw: design::draw,
        ..PAGE
    },
    Page {
        path: "/black-lives-matter",
        route: "/black-lives-matter",
        title: blm::TITLE,
        description: blm::DESCRIPTION,
        script: true,
        bare: true,
        parts: &["odds_reveal"],
        data: Some("black-lives-matter"),
        draw: blm::draw,
        ..PAGE
    },
    Page {
        path: "/sohumbum",
        route: "/sohumbum",
        title: bum::TITLE,
        description: bum::DESCRIPTION,
        script: true,
        bare: true,
        parts: &["odds_bum"],
        draw: bum::draw,
        ..PAGE
    },
    Page {
        path: "/sohumtracker",
        route: "/sohumtracker",
        title: tracker::TITLE,
        description: tracker::DESCRIPTION,
        script: true,
        bare: true,
        parts: &["odds_tracker"],
        asks: Some(|_| vec!["/api/sohumtracker/view".into()]),
        member_asks: Some(|_| vec!["/api/sohumtracker/alert".into()]),
        draw: tracker::draw,
        ..PAGE
    },
    Page {
        path: "/sohumtracker/:date",
        route: "/sohumtracker",
        title: tracker::TITLE,
        description: tracker::DESCRIPTION,
        bare: true,
        asks: Some(tracker::day_asks),
        draw: tracker::day,
        ..PAGE
    },
    Page {
        path: "/sohumtracker/week/:week",
        route: "/sohumtracker",
        title: tracker::TITLE,
        description: tracker::DESCRIPTION,
        bare: true,
        asks: Some(tracker::week_asks),
        draw: tracker::week,
        ..PAGE
    },
    Page {
        path: "/sohumtracker/month/:month",
        route: "/sohumtracker",
        title: tracker::TITLE,
        description: tracker::DESCRIPTION,
        bare: true,
        asks: Some(tracker::month_asks),
        draw: tracker::month,
        ..PAGE
    },
];
