//! Every page the Rust server draws.

mod ai_practices;
mod cookies;
mod copyright;
mod legal;
mod privacy;
mod quotes;
mod terms;

use leptos::prelude::*;

use crate::i18n::{Locale, T, URL_LOCALES};
use crate::link::{AddressLocale, CurrentPath};
use crate::shell::SiteShell;
use crate::viewer::Viewer;

/// A page, its address and what its head says.
pub struct Page {
    pub path: &'static str,
    /// The React route whose stylesheets it takes from the Vite build.
    pub route: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Its share picture (`cardImageForPath`), without the version.
    pub card: &'static str,
    /// The start of its keys in the `seo` namespace, for a page with an address in every language.
    pub seo: Option<&'static str>,
    draw: fn() -> AnyView,
}

/// The year a page says it is, handed in so that a page kept in memory is redrawn when it changes.
#[derive(Clone, Copy)]
pub struct Year(pub i32);

pub static PAGES: [Page; 6] = [
    Page {
        path: "/privacy",
        route: "/_site/privacy",
        title: "Privacy Policy | RMH Studios",
        description: "What personal data RMH Studios collects, how it is used and stored, and the rights you have over it.",
        card: "/api/og/page/privacy",
        seo: Some("privacy"),
        draw: || view! { <privacy::PrivacyPage /> }.into_any(),
    },
    Page {
        path: "/terms",
        route: "/_site/terms",
        title: "Terms of Use | RMH Studios",
        description: "The Terms of Use governing your access to RMH Studios websites, products and services.",
        card: "/api/og/page/terms",
        seo: Some("terms"),
        draw: || view! { <terms::TermsPage /> }.into_any(),
    },
    Page {
        path: "/cookies",
        route: "/_site/cookies",
        title: "Cookie Policy | RMH Studios",
        description: "The cookies and similar technologies RMH Studios uses, what each is for, and how to control them.",
        card: "/api/og/page/cookies",
        seo: Some("cookies"),
        draw: || view! { <cookies::CookiesPage /> }.into_any(),
    },
    Page {
        path: "/copyright",
        route: "/_site/copyright",
        title: "Copyright | RMH Studios",
        description: "Copyright, DMCA takedown and counter-notice procedures for content on RMH Studios.",
        card: "/api/og/page/copyright",
        seo: Some("copyright"),
        draw: || view! { <copyright::CopyrightPage /> }.into_any(),
    },
    Page {
        path: "/quotes",
        route: "/_site/quotes",
        title: "Steve Jobs Quotes | RMH Studios",
        description: "A collection of the most inspiring Steve Jobs quotes on innovation, design, life, and technology.",
        card: "/api/og/section/quotes",
        seo: None,
        draw: || view! { <quotes::QuotesPage /> }.into_any(),
    },
    Page {
        path: "/developer/ai-practices",
        route: "/_site/developer/ai-practices",
        title: "Coding with AI | RMH Studios Developer",
        description: "How we use AI coding tools on rmhstudios.com: the loop, the rules, the commit gate, review.",
        card: "/api/og/page/developer~ai-practices",
        seo: None,
        draw: || view! { <ai_practices::AiPracticesPage /> }.into_any(),
    },
];

/// Every page with an address per language (`lib/i18n/localized-paths.ts`), those React still draws included, because
/// links to them carry the language too. Titles under `/games/` are in it as well: see {@link is_localized}.
const LOCALIZED: [&str; 7] = ["/", "/games", "/library", "/privacy", "/terms", "/cookies", "/copyright"];

pub fn is_localized(path: &str) -> bool {
    LOCALIZED.contains(&path)
}

/// `/es/privacy`, and `/es` for the home page.
pub fn with_locale(code: &str, path: &str) -> String {
    if path == "/" { format!("/{code}") } else { format!("/{code}{path}") }
}

/// The page at a request's path, and the language the address names.
pub fn find(path: &str) -> Option<(&'static Page, Option<&'static str>)> {
    if let Some(page) = PAGES.iter().find(|p| p.path == path) {
        return Some((page, None));
    }
    URL_LOCALES.into_iter().find_map(|code| {
        let rest = path.strip_prefix('/')?.strip_prefix(code)?;
        PAGES.iter().find(|p| p.seo.is_some() && p.path == rest).map(|page| (page, Some(code)))
    })
}

impl Page {
    /// The title and description in the address's language.
    pub fn words(&self, t: T) -> (&'static str, &'static str) {
        match self.seo {
            Some(name) => {
                (t.s(&format!("{name}-title"), self.title), t.s(&format!("{name}-description"), self.description))
            }
            None => (self.title, self.description),
        }
    }

    /// The page's body, in the site's frame, as `viewer` gets it.
    pub fn body(&self, locale: Locale, address: Option<&'static str>, year: i32, viewer: Viewer) -> String {
        let (path, draw) = (self.path, self.draw);
        let owner = Owner::new();
        let html = owner.with(|| {
            provide_context(locale);
            provide_context(CurrentPath(path));
            provide_context(Year(year));
            provide_context(StoredValue::new(viewer));
            if let Some(code) = address {
                provide_context(AddressLocale(code));
            }
            view! { <SiteShell>{draw()}</SiteShell> }.to_html()
        });
        owner.unset_with_forced_cleanup();
        without_marks(&html)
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
        let at = |path| find(path).map(|(page, code)| (page.path, code));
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
        for page in &PAGES {
            let html = page.body(Locale::ENGLISH, None, 2027, Viewer::default());
            assert_eq!(html.matches("<h1").count(), 1, "{}", page.path);
            assert!(!html.contains("{{"), "{} has an unfilled placeholder", page.path);
        }
        assert!(PAGES[3].body(Locale::ENGLISH, None, 2027, Viewer::default()).contains("© 2027"));
    }
}
