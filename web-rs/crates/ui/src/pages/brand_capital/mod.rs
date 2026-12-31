//! RMH Capital: its own frame and look, on the sheets its React routes link (`Page::bare`).
//!
//! Its pages are one kind of thing, a long sideways sheet of fixed words and drawings, so they are not written out as
//! components: `markup.rs` holds what `components/rmh-capital/` prints, cut where pages share it, with each word looked
//! up at its key (`words.rs`). This file puts a page together and says what its head says. The behaviour is in
//! `browser/brand_capital/`.

#[rustfmt::skip]
mod markup;
#[rustfmt::skip]
mod words;

use leptos::prelude::*;

use crate::address::Address;
use crate::calc::capital::sentences;
use crate::calc::html::esc;
use crate::i18n::{T, use_t};
use crate::pages::page::{Answers, Drawn, Head, Kept, PAGE, Page as Route, drawn};

/// A stretch of a page.
enum P {
    /// Markup as it is.
    H(&'static str),
    W(&'static Word),
    /// An article's paragraph, a span a sentence, so that a phone's page can end between two of them.
    S(&'static Word),
}

struct Word {
    key: &'static str,
    en: &'static str,
    /// 0 is all of it. A name the page sets apart word by word: 1 the first, 2 all after it, 3 the last, 4 the second.
    part: u8,
    /// What `{{name}}` in it stands for.
    vars: &'static [(&'static str, &'static [P])],
}

/// A page: the stretches it is made of, in order.
type Page = &'static [&'static [P]];

/// The word in the page's language, not yet escaped.
fn said(t: T, word: &Word) -> String {
    let mut text = t.s(word.key, word.en).to_owned();
    for (name, value) in word.vars {
        let value: String = value
            .iter()
            .map(|part| match part {
                P::H(plain) => (*plain).to_owned(),
                P::W(word) | P::S(word) => said(t, word),
            })
            .collect();
        text = text.replace(&["{{", name, "}}"].concat(), &value);
    }
    match word.part {
        1 => text.split_once(' ').map_or(text.clone(), |(first, _)| first.to_owned()),
        2 => text.split_once(' ').map_or(String::new(), |(_, rest)| rest.to_owned()),
        3 => text.rsplit(' ').next().unwrap_or_default().to_owned(),
        4 => text.split(' ').nth(1).unwrap_or_default().to_owned(),
        _ => text,
    }
}

fn printed(t: T, page: Page) -> String {
    let mut html = String::new();
    for part in page.iter().flat_map(|chunk| chunk.iter()) {
        match part {
            P::H(markup) => html.push_str(markup),
            P::W(word) => html.push_str(&esc(&said(t, word))),
            P::S(word) => {
                let text = said(t, word);
                let parts = sentences(&text);
                if parts.len() < 2 {
                    html.push_str(&esc(&text));
                } else {
                    for sentence in parts {
                        html.extend(["<span class=\"rc-art-s\">", &esc(sentence), "</span>"]);
                    }
                }
            }
        }
    }
    html
}

/// Which option a form starts on, for an address that names one.
#[derive(Clone, Copy)]
struct Chosen {
    otherwise: &'static str,
    wanted: &'static str,
}

/// The words the script says, by the name it knows each by: put on the page in its language.
const SCRIPT_WORDS: &[(&str, &str, &str)] = &[
    ("count", "ax-chrome-rail-count", "{{n}} / {{total}}"),
    ("slider", "ax-chrome-slider-text", "{{readout}}, {{n}} of {{m}}"),
    ("thousand", "ax-deals-unit-thousand", "thousand"),
    ("million", "tomb-unit-million", "million"),
    ("billion", "tomb-unit-billion", "billion"),
    ("trillion", "amount-unit-trillion", "trillion"),
    ("usd", "ax-chrome-usd", "${{amount}}"),
    ("usd-unit", "ax-chrome-usd-unit", "${{amount}} {{unit}}"),
    ("range", "ax-deals-range-r5", "{{a}} to {{b}}"),
    ("bain", "ax-deals-who-bain-r4", "Bain Capital"),
    ("write", "ax-contact-write", "Write to us"),
    ("message", "ax-contact-message-r5", "Your message"),
    ("page", "ax-article-page-r5", "Page {{n}}"),
    ("err-name", "ax-contact-err-name", "Enter your full name."),
    ("err-email", "ax-contact-err-email", "Enter your email address."),
    ("err-email-invalid", "ax-contact-err-email-invalid", "Enter an email address like name@example.com."),
    ("err-message", "ax-contact-err-message", "Tell us how we can help."),
    ("err-business", "ax-apply-err-business", "Choose a business."),
    ("err-school", "ax-apply-err-school", "Enter your school."),
    ("err-employer", "ax-apply-err-employer", "Enter your current employer."),
    ("err-role", "ax-apply-err-role", "Enter the role you are seeking."),
    ("err-why", "ax-apply-err-why", "Tell us why this business."),
    ("sent", "ax-contact-sent", "Thank you. Your message is on its way, and the right team will be in touch shortly."),
    ("apply-sent", "ax-apply-sent", "Thank you. We will reply by email within three weeks."),
    ("alt-la", "ax-contact-plate-la", "Downtown Los Angeles at dusk, seen across the city"),
    ("alt-chicago", "ax-contact-plate-chicago", "The Chicago skyline at sunset above the rooftops"),
    ("alt-ny", "ax-contact-plate-ny-v2", "The Manhattan skyline at dusk"),
    ("alt-london", "ax-contact-plate-london-v2", "Office towers in the City of London"),
    ("alt-zurich", "ax-contact-plate-zurich", "The old town of Zurich along the Limmat river"),
    ("alt-telaviv", "ax-contact-plate-telaviv", "Towers on the Tel Aviv waterfront, seen from the sea"),
    ("alt-riyadh", "ax-contact-plate-riyadh", "The Kingdom Centre tower in Riyadh at dusk"),
    ("alt-dubai", "ax-contact-plate-dubai", "The Dubai skyline across the water at night"),
    ("alt-sg", "ax-contact-plate-sg-v2", "Singapore's business district across Marina Bay at night"),
    ("alt-hk", "ax-contact-plate-hk", "The towers of Central, Hong Kong, across Victoria Harbour at night"),
    ("alt-shanghai", "ax-contact-plate-shanghai", "The Lujiazui skyline in Shanghai across the Huangpu River"),
    ("alt-tokyo", "ax-contact-plate-tokyo", "Office towers in Marunouchi, Tokyo, over a line of pines"),
];

fn script_words(t: T) -> String {
    let mut out = String::from("<template data-rc-words=\"\"");
    for (name, key, english) in SCRIPT_WORDS {
        out.extend([" data-", name, "=\"", &esc(t.s(key, english)), "\""]);
    }
    let found = ("ax-insights-found-r3", "{{count}} article", "{{count}} articles");
    for (name, count) in [("found-one", 1), ("found", 2)] {
        // The count itself is filled in by the script, which knows it.
        let said = t.count(found.0, found.1, found.2, count);
        out.extend([" data-", name, "=\"", &esc(&said.replace(if count == 1 { "1" } else { "2" }, "{{count}}")), "\""]);
    }
    out.push_str("></template>");
    // Written as references, which the browser reads as braces: no placeholder stands in the page's own text.
    out.replace('{', "&#123;")
}

#[component]
fn Capital(page: Page, chosen: Option<Chosen>) -> impl IntoView {
    let t = use_t("c-rmh-capital");
    let mut html = printed(t, page);
    if let Some(Chosen { otherwise, wanted }) = chosen {
        let option =
            |value: &str, on: bool| ["<option value=\"", value, if on { "\" selected=\"\">" } else { "\">" }].concat();
        html = html.replace(&option(otherwise, true), &option(otherwise, false));
        html = html.replace(&option(wanted, false), &option(wanted, true));
    }
    html.push_str(&script_words(t));
    view! { <div class="rmhc-root" inner_html=html></div> }
}

fn whole(page: Page) -> Option<Drawn> {
    drawn(view! { <Capital page=page chosen=None /> })
}

macro_rules! fixed {
    ($name:ident, $markup:ident, $path:literal, $route:literal, $title:literal, $description:literal) => {
        pub const $name: Route = Route {
            path: $path,
            route: $route,
            title: $title,
            description: $description,
            kept: Kept::Shortly,
            script: true,
            bare: true,
            draw: |_, _| whole(markup::$markup),
            ..PAGE
        };
    };
}

fixed!(
    HOME,
    JOURNEY_OPENING,
    "/rmh-capital",
    "/rmh-capital/",
    "RMH Capital",
    "RMH Capital is an integrated advisory and financial services platform for founders, boards and investors, with offices in twelve cities."
);
fixed!(
    FIRM,
    JOURNEY_FIRM,
    "/rmh-capital/firm",
    "/rmh-capital/firm",
    "Our firm — RMH Capital",
    "Offices from Los Angeles to Tokyo, and the principles the firm works by."
);
fixed!(
    BUSINESSES_PAGE,
    JOURNEY_BUSINESSES,
    "/rmh-capital/businesses",
    "/rmh-capital/businesses/",
    "Businesses — RMH Capital",
    "Venture Capital, Corporate Banking, Investment Banking, Markets, Management Consulting and Private Equity at RMH Capital."
);
fixed!(
    DEALS_PAGE,
    JOURNEY_DEALS,
    "/rmh-capital/deals",
    "/rmh-capital/deals/",
    "Transactions — RMH Capital",
    "RMH Capital advised on the $955 billion NvidiAMD combination, a $225 million budget reduction, a $35 million facility and a $50 PIPE."
);
fixed!(
    PLATFORM,
    PLATFORM,
    "/rmh-capital/platform",
    "/rmh-capital/platform",
    "Our platform — RMH Capital",
    "Six businesses that stay with a company from first funding to its sale."
);
fixed!(
    TEAM,
    TEAM,
    "/rmh-capital/team",
    "/rmh-capital/team",
    "Team — RMH Capital",
    "The Operating Committee and the leaders of RMH Capital’s six businesses."
);
fixed!(
    HISTORY,
    HISTORY,
    "/rmh-capital/history",
    "/rmh-capital/history",
    "History — RMH Capital",
    "Six centuries of debate over whether one bank should serve a client in everything, and the firm’s own four years."
);
fixed!(
    INSIGHTS_PAGE,
    INSIGHTS,
    "/rmh-capital/insights",
    "/rmh-capital/insights/",
    "Insights — RMH Capital",
    "Letters from the Chair and views from our bankers."
);
fixed!(
    CAREERS,
    CAREERS,
    "/rmh-capital/careers",
    "/rmh-capital/careers",
    "Careers — RMH Capital",
    "Start in one of six businesses and move to another when you are ready."
);

/// The values `?type=` may name, as the form's options have them.
const INQUIRIES: [&str; 9] = [
    "Investment Banking",
    "Markets",
    "Corporate Banking",
    "Venture Capital",
    "Management Consulting",
    "Private Equity",
    "Careers",
    "Media",
    "General Inquiry",
];

pub const CONTACT: Route = Route {
    path: "/rmh-capital/contact",
    route: "/rmh-capital/contact",
    title: "Contact — RMH Capital",
    description: "One call reaches all six businesses of RMH Capital, through offices from Los Angeles to Tokyo.",
    script: true,
    bare: true,
    draw: contact,
    ..PAGE
};

fn contact(address: &Address, _: &Answers) -> Option<Drawn> {
    let chosen = address
        .query("type")
        .and_then(|wanted| INQUIRIES.into_iter().find(|known| *known == wanted))
        .map(|wanted| Chosen { otherwise: "Investment Banking", wanted });
    drawn(view! { <Capital page=markup::CONTACT chosen=chosen /> })
}

/// A page with an address of its own for each of a fixed list.
struct Of {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    markup: Page,
}

const BUSINESSES: &[Of] = &[
    Of {
        id: "investment-banking",
        title: "Investment Banking — RMH Capital",
        description: "RMHan Stanley advises companies on mergers, acquisitions, listings and financings.",
        markup: markup::BUSINESS_INVESTMENT_BANKING,
    },
    Of {
        id: "markets",
        title: "Markets — RMH Capital",
        description: "RMH Street trades equities, credit and rates for institutional investors.",
        markup: markup::BUSINESS_MARKETS,
    },
    Of {
        id: "corporate-banking",
        title: "Corporate Banking — RMH Capital",
        description: "Credit lines, term loans and treasury services for growing companies.",
        markup: markup::BUSINESS_CORPORATE_BANKING,
    },
    Of {
        id: "venture-capital",
        title: "Venture Capital — RMH Capital",
        description: "RMHCombinator backs founders with an accelerator, seed fund and venture studio.",
        markup: markup::BUSINESS_VENTURE_CAPITAL,
    },
    Of {
        id: "management-consulting",
        title: "Management Consulting — RMH Capital",
        description: "RMHcKinsey advises on strategy, operations and organization through implementation.",
        markup: markup::BUSINESS_MANAGEMENT_CONSULTING,
    },
    Of {
        id: "private-equity",
        title: "Private Equity — RMH Capital",
        description: "RMHstone invests in growth equity and affordable housing.",
        markup: markup::BUSINESS_PRIVATE_EQUITY,
    },
];

const DEALS: &[Of] = &[
    Of {
        id: "rmh-pmc",
        title: "RMHstone and the Arasaka Corporation invest $300 million in RMH PMC — RMH Capital",
        description: "RMHstone and the Arasaka Corporation invest $300 million in RMH PMC at a $1.2 billion equity value. RMHan Stanley is lead financial advisor.",
        markup: markup::DEAL_RMH_PMC,
    },
    Of {
        id: "rmh-studios",
        title: "RMHCombinator leads $50 PIPE in RMH Studios — RMH Capital",
        description: "RMHCombinator leads a $50 private investment in public equity in RMH Studios.",
        markup: markup::DEAL_RMH_STUDIOS,
    },
    Of {
        id: "nvidiamd",
        title: "RMHan Stanley advises on $955 billion NvidiAMD combination — RMH Capital",
        description: "RMHan Stanley is lead financial advisor on the $955 billion combination of AMD and Nvidia.",
        markup: markup::DEAL_NVIDIAMD,
    },
    Of {
        id: "tibetan-buddhism",
        title: "RMH Capital leads $35 million Tibetan Buddhism facility — RMH Capital",
        description: "RMH Capital is lead left bookrunner on Bain Capital’s $35 million facility.",
        markup: markup::DEAL_TIBETAN_BUDDHISM,
    },
    Of {
        id: "university-of-minnesota",
        title: "RMHcKinsey advises University of Minnesota on $225 million budget reduction — RMH Capital",
        description: "RMHcKinsey is strategic advisor to the University of Minnesota on its $225 million budget reduction.",
        markup: markup::DEAL_UNIVERSITY_OF_MINNESOTA,
    },
];

const APPLY: &[Of] = &[
    Of {
        id: "students",
        title: "Apply as a student or graduate — RMH Capital",
        description: "Apply to the RMH Capital summer internship and two-year analyst program, or to Engineering as a graduate.",
        markup: markup::APPLY_STUDENTS,
    },
    Of {
        id: "experienced",
        title: "Apply as an experienced hire — RMH Capital",
        description: "Apply to join a team in one of the six businesses of RMH Capital. Roles are open all year.",
        markup: markup::APPLY_EXPERIENCED,
    },
];

const INSIGHTS: &[Of] = &[
    Of {
        id: "letter-to-partners-2026",
        title: "Letter to our partners, 2026 — RMH Capital",
        description: "The transactions of 2026, and what the firm will do next.",
        markup: markup::ARTICLE_LETTER_TO_PARTNERS_2026,
    },
    Of {
        id: "letter-to-partners-2025",
        title: "Letter to our partners, 2025 — RMH Capital",
        description: "The year the client record went live in all six businesses.",
        markup: markup::ARTICLE_LETTER_TO_PARTNERS_2025,
    },
    Of {
        id: "capital-cycle-2026",
        title: "The 2026 capital cycle — RMH Capital",
        description: "The questions our clients asked this year before they raised, bought or waited.",
        markup: markup::ARTICLE_CAPITAL_CYCLE_2026,
    },
    Of {
        id: "founder-led-targets",
        title: "Why founder-led targets are reshaping M&A — RMH Capital",
        description: "Founder-led targets change who wins the mandate and how a sale is run.",
        markup: markup::ARTICLE_FOUNDER_LED_TARGETS,
    },
    Of {
        id: "single-client-view",
        title: "Building a single client view across six businesses — RMH Capital",
        description: "The engineering behind one shared client record.",
        markup: markup::ARTICLE_SINGLE_CLIENT_VIEW,
    },
    Of {
        id: "integrated-platform",
        title: "The integrated platform — RMH Capital",
        description: "Why a bank that serves a client in everything failed before, and what changed.",
        markup: markup::ARTICLE_INTEGRATED_PLATFORM,
    },
    Of {
        id: "mid-market-liquidity",
        title: "Liquidity for the mid-market — RMH Capital",
        description: "Mid-sized institutions are the core clients of RMH Street.",
        markup: markup::ARTICLE_MID_MARKET_LIQUIDITY,
    },
    Of {
        id: "accelerator-to-ipo",
        title: "From accelerator to IPO — RMH Capital",
        description: "How a first check grows into banking and advisory work over a decade.",
        markup: markup::ARTICLE_ACCELERATOR_TO_IPO,
    },
    Of {
        id: "affordable-housing-cycle",
        title: "Underwriting affordable housing through the cycle — RMH Capital",
        description: "What LIHTC and HUD structures look like when held for fifteen years.",
        markup: markup::ARTICLE_AFFORDABLE_HOUSING_CYCLE,
    },
    Of {
        id: "volcker-basel-nimble",
        title: "Reading Volcker and Basel — RMH Capital",
        description: "How a disciplined firm reads capital rules without overreacting to them.",
        markup: markup::ARTICLE_VOLCKER_BASEL_NIMBLE,
    },
    Of {
        id: "real-time-risk",
        title: "Real-time risk — RMH Capital",
        description: "Exposure is now computed as each commitment is entered.",
        markup: markup::ARTICLE_REAL_TIME_RISK,
    },
    Of {
        id: "equity-window",
        title: "Equity markets reopen — RMH Capital",
        description: "Issuers that prepared during the quiet are the ones moving first.",
        markup: markup::ARTICLE_EQUITY_WINDOW,
    },
    Of {
        id: "relationship-not-transaction",
        title: "How we measure a relationship — RMH Capital",
        description: "How we credit bankers for the whole of a client relationship.",
        markup: markup::ARTICLE_RELATIONSHIP_NOT_TRANSACTION,
    },
    Of {
        id: "patience-premium",
        title: "Credit and the patience premium — RMH Capital",
        description: "Investors who can wait are paid for it, and the balance sheet decides who can.",
        markup: markup::ARTICLE_PATIENCE_PREMIUM,
    },
    Of {
        id: "founders-first-call",
        title: "The case for being a founder’s first call — RMH Capital",
        description: "A founder calls first the person who is useful when almost nobody else is.",
        markup: markup::ARTICLE_FOUNDERS_FIRST_CALL,
    },
];

/// The page of the `id` in `list` that the address names, at `base`. None for any other: React answers its 404.
fn one(list: &'static [Of], base: &str, id: &str, chosen: Option<Chosen>) -> Option<Drawn> {
    let of = list.iter().find(|of| of.id == id)?;
    let head = Head {
        title: of.title.to_owned(),
        description: of.description.to_owned(),
        path: [base, of.id].concat(),
        ..Head::default()
    };
    Some(drawn(view! { <Capital page=of.markup chosen=chosen /> })?.with_head(head))
}

macro_rules! listed {
    ($name:ident, $path:literal, $route:literal, $draw:expr) => {
        pub const $name: Route =
            Route { path: $path, route: $route, kept: Kept::Shortly, script: true, bare: true, draw: $draw, ..PAGE };
    };
}

listed!(BUSINESS, "/rmh-capital/businesses/:id", "/rmh-capital/businesses/$id", |address, _| {
    one(BUSINESSES, "/rmh-capital/businesses/", address.param("id"), None)
});
listed!(DEAL, "/rmh-capital/deals/:id", "/rmh-capital/deals/$id", |address, _| {
    one(DEALS, "/rmh-capital/deals/", address.param("id"), None)
});
listed!(ARTICLE, "/rmh-capital/insights/:slug", "/rmh-capital/insights/$slug", |address, _| {
    one(INSIGHTS, "/rmh-capital/insights/", address.param("slug"), None)
});

pub const APPLY_PAGE: Route = Route {
    path: "/rmh-capital/careers/apply/:track",
    route: "/rmh-capital/careers_/apply/$track",
    script: true,
    bare: true,
    draw: apply,
    ..PAGE
};

fn apply(address: &Address, _: &Answers) -> Option<Drawn> {
    let chosen = address
        .query("program")
        .and_then(|wanted| (wanted == "engineering").then_some(Chosen { otherwise: "campus", wanted: "engineering" }));
    one(APPLY, "/rmh-capital/careers/apply/", address.param("track"), chosen)
}
