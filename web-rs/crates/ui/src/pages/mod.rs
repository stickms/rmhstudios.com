//! Every page the Rust server draws.

mod ai_practices;
mod cookies;
mod copyright;
mod legal;
mod news;
mod page;
mod privacy;
mod quotes;
mod terms;

use leptos::prelude::*;

pub use page::{Answer, Answers, Drawn, Head, Image, Kept, PAGE, Page, Said, drawn};

use crate::address::Address;
use crate::i18n::{Locale, URL_LOCALES};
pub use crate::i18n::{is_localized, with_locale};
use crate::link::AddressLocale;
use crate::shell::SiteShell;
use crate::viewer::{Scripted, Viewer};

/// The year a page says it is, handed in so that a page kept in memory is redrawn when it changes.
#[derive(Clone, Copy)]
pub struct Year(pub i32);

pub static PAGES: [Page; 7] = [
    Page {
        path: "/privacy",
        route: "/_site/privacy",
        title: "Privacy Policy | RMH Studios",
        description: "What personal data RMH Studios collects, how it is used and stored, and the rights you have over it.",
        seo: Some("privacy"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <privacy::PrivacyPage /> }),
        ..PAGE
    },
    Page {
        path: "/terms",
        route: "/_site/terms",
        title: "Terms of Use | RMH Studios",
        description: "The Terms of Use governing your access to RMH Studios websites, products and services.",
        seo: Some("terms"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <terms::TermsPage /> }),
        ..PAGE
    },
    Page {
        path: "/cookies",
        route: "/_site/cookies",
        title: "Cookie Policy | RMH Studios",
        description: "The cookies and similar technologies RMH Studios uses, what each is for, and how to control them.",
        seo: Some("cookies"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <cookies::CookiesPage /> }),
        ..PAGE
    },
    Page {
        path: "/copyright",
        route: "/_site/copyright",
        title: "Copyright | RMH Studios",
        description: "Copyright, DMCA takedown and counter-notice procedures for content on RMH Studios.",
        seo: Some("copyright"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <copyright::CopyrightPage /> }),
        ..PAGE
    },
    Page {
        path: "/quotes",
        route: "/_site/quotes",
        title: "Steve Jobs Quotes | RMH Studios",
        description: "A collection of the most inspiring Steve Jobs quotes on innovation, design, life, and technology.",
        draw: |_, _| drawn(view! { <quotes::QuotesPage /> }),
        ..PAGE
    },
    Page {
        path: "/developer/ai-practices",
        route: "/_site/developer/ai-practices",
        title: "Coding with AI | RMH Studios Developer",
        description: "How we use AI coding tools on rmhstudios.com: the loop, the rules, the commit gate, review.",
        draw: |_, _| drawn(view! { <ai_practices::AiPracticesPage /> }),
        ..PAGE
    },
    Page {
        path: "/news",
        route: "/_site/news/",
        title: "RMH News | RMH Studios",
        description: "Headlines from BBC News, The Guardian, NPR, Ars Technica, NASA and more, sorted into topics and updated every 20 minutes.",
        kept: Kept::Shortly,
        script: true,
        asks: Some(news::front_asks),
        draw: news::front,
        ..PAGE
    },
];

/// The page at a request's path, that address, and the language the path names.
pub fn find(path: &str, query: Option<&str>) -> Option<(&'static Page, Address, Option<&'static str>)> {
    let at = |path: &str, localized: bool| {
        PAGES
            .iter()
            .filter(|page| !localized || page.seo.is_some())
            .find_map(|page| Address::matched(page.path, path, query).map(|address| (page, address)))
    };
    if let Some((page, address)) = at(path, false) {
        return Some((page, address, None));
    }
    URL_LOCALES.into_iter().find_map(|code| {
        let rest = path.strip_prefix('/')?.strip_prefix(code)?;
        at(rest, true).map(|(page, address)| (page, address, Some(code)))
    })
}

/// Who a page is drawn for, and in what language and year.
pub struct Reader {
    pub locale: Locale,
    /// The language the address names.
    pub address: Option<&'static str>,
    pub year: i32,
    pub viewer: Viewer,
}

/// A page's markup, in the site's frame.
pub struct Body {
    pub html: String,
    pub head: Option<Head>,
    pub status: u16,
}

impl Page {
    /// What its head says when it does not depend on what it is drawn from, in the address's language.
    pub fn head(&self, address: &Address, locale: Locale) -> Head {
        let t = locale.t("seo");
        let (title, description) = match self.seo {
            Some(name) => {
                (t.s(&format!("{name}-title"), self.title), t.s(&format!("{name}-description"), self.description))
            }
            None => (self.title, self.description),
        };
        Head {
            title: title.to_owned(),
            description: description.to_owned(),
            path: address.path.to_string(),
            ..Head::default()
        }
    }

    /// The page for `reader`, drawn from `answers`. None hands it to React.
    pub fn body(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        let Reader { locale, address: language, year, viewer } = reader;
        let owner = Owner::new();
        let body = owner.with(|| {
            provide_context(locale);
            provide_context(StoredValue::new(address.clone()));
            provide_context(Year(year));
            provide_context(Scripted(self.script || viewer.user.is_some()));
            provide_context(StoredValue::new(viewer));
            if let Some(code) = language {
                provide_context(AddressLocale(code));
            }
            let Drawn { view, head, status } = (self.draw)(address, answers)?;
            let html = without_marks(&view! { <SiteShell>{view}</SiteShell> }.to_html());
            Some(Body { html, head, status })
        });
        owner.unset_with_forced_cleanup();
        body
    }
}

/// `html` without the marks Leptos leaves for the script that takes a page over (`<!>`), which only islands need. In
/// text `<` is escaped, so nothing else looks like one.
fn without_marks(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut islands = 0_usize;
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<leptos-island") {
            islands += 1;
        } else if rest.starts_with("</leptos-island") {
            islands = islands.saturating_sub(1);
        } else if islands == 0
            && let Some(after) = rest.strip_prefix("<!>")
        {
            rest = after;
            continue;
        }
        out.push('<');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_page_with_an_address_per_language_answers_at_one() {
        let at = |path| find(path, None).map(|(page, _, code)| (page.path, code));
        assert_eq!(at("/privacy"), Some(("/privacy", None)));
        assert_eq!(at("/es/privacy"), Some(("/privacy", Some("es"))));
        assert_eq!(at("/es/quotes"), None);
        assert_eq!(at("/privacy/"), None);
        assert_eq!(at("/esprivacy"), None);
        assert_eq!(at("/"), None);
    }

    #[test]
    fn only_islands_keep_their_marks() {
        let island = r#"<leptos-island><i>a<!>b</i><leptos-island><!></leptos-island><!></leptos-island>"#;
        assert_eq!(without_marks(&format!("x<!>y<b>{island}</b><!>")), format!("xy<b>{island}</b>"));
    }

    #[test]
    fn every_page_draws_its_own_title_once() {
        let html = |page: &Page| {
            let address = Address::matched(page.path, page.path, None).unwrap();
            let reader = Reader { locale: Locale::ENGLISH, address: None, year: 2027, viewer: Viewer::default() };
            page.body(&address, &Answers::default(), reader).unwrap().html
        };
        for page in PAGES.iter().filter(|page| page.asks.is_none()) {
            let html = html(page);
            assert_eq!(html.matches("<h1").count(), 1, "{}", page.path);
            assert!(!html.contains("{{"), "{} has an unfilled placeholder", page.path);
        }
        assert!(html(&PAGES[3]).contains("© 2027"));
    }
}
