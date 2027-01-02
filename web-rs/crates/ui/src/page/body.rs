//! A page drawn: its markup in the site's frame, and what stands in its place when it is not there or cannot be drawn.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, PAGE, Page, drawn};
use crate::address::Address;
use crate::i18n::{Locale, use_t};
use crate::layout::Early;
use crate::link::AddressLocale;
use crate::shell::SiteShell;
use crate::viewer::{Scripted, Viewer};

/// The year a page says it is, handed in so that a page kept in memory is redrawn when it changes.
#[derive(Clone, Copy)]
pub struct Year(pub i32);

/// The title and description of the page being drawn, as its entry in the list says them.
#[derive(Clone, Copy, Default)]
pub struct OwnWords {
    pub title: &'static str,
    pub description: &'static str,
}

/// For a page whose head says more than its entry, and the same title.
pub fn own_words() -> OwnWords {
    use_context().unwrap_or_default()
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
            image_alt: self.image_alt.map(str::to_owned),
            ..Head::default()
        }
    }

    /// The page for `reader`, drawn from `answers`. None hands it to React.
    pub fn body(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, !self.bare, false)
    }

    /// The page before its answers are in: its frame, its title and controls, and still blocks for the rest.
    pub fn early(&self, address: &Address, reader: Reader) -> Option<Body> {
        self.markup(address, &Answers::default(), reader, !self.bare, true)
    }

    /// In place of a page whose answers did not come after its frame had gone.
    pub fn failed(&self, address: &Address, reader: Reader) -> Option<Body> {
        let missing = Page { draw: failed, bare: true, ..PAGE };
        missing.markup(address, &Answers::default(), reader, false, false)
    }

    /// The whole page when it cannot be drawn: the site's frame, a word and "Try again". Its head says nothing of the
    /// page it stands for, so an admin address tells nobody anything.
    pub fn broken(&self, address: &Address, reader: Reader) -> Option<Body> {
        let missing = Page { draw: failed, bare: self.bare, ..PAGE };
        let head = Head {
            title: "Something went wrong | RMH Studios".to_owned(),
            description: "We could not load this page. Try again, or head back home.".to_owned(),
            path: address.path.to_string(),
            noindex: true,
            ..Head::default()
        };
        let body = missing.markup(address, &Answers::default(), reader, !self.bare, false)?;
        Some(Body { head: Some(head), status: 503, ..body })
    }

    /// A part of a page: what is drawn and nothing around it.
    pub fn part(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, false, false)
    }

    /// A page of one thing that is not there (or that this reader may not know is there), where `draw` has no word of
    /// its own for it: the app answered 404 for what the address names, so the page says so, and is not React's. Not
    /// the blog's or studying's, whose own pages decide.
    fn gone(&self, address: &Address, answers: &Answers) -> Option<Drawn> {
        let of_one = self.path.contains("/:") && !self.path.starts_with("/blog/") && !self.path.starts_with("/study/");
        let missing = answers.0.first().is_some_and(|answer| matches!(answer.status, 404 | 410));
        (of_one && missing).then(|| not_there(address))?
    }

    fn markup(&self, address: &Address, answers: &Answers, reader: Reader, framed: bool, early: bool) -> Option<Body> {
        let Reader { locale, address: language, year, viewer } = reader;
        if self.admin && !viewer.user.as_ref().is_some_and(|user| user.is_admin) {
            return None;
        }
        let owner = Owner::new();
        let body = owner.with(|| {
            provide_context(locale);
            provide_context(StoredValue::new(address.clone()));
            provide_context(Year(year));
            provide_context(OwnWords { title: self.title, description: self.description });
            provide_context(Scripted(self.script || viewer.user.is_some()));
            provide_context(StoredValue::new(viewer));
            if let Some(code) = language {
                provide_context(AddressLocale(code));
            }
            if early {
                provide_context(Early);
            }
            let drawn = (self.draw)(address, answers).or_else(|| framed.then(|| self.gone(address, answers))?);
            let Drawn { view, head, status } = drawn?;
            let view = if early {
                // Gone from sight as soon as the page is after it (`sheets/ground.css`), and then for good
                // (`browser::start`).
                let loading = use_t("common").s("loading", "Loading…");
                view! {
                    <div class="page-wait" aria-busy="true">
                        <p role="status" class="sr-only">{loading}</p>
                        {view}
                    </div>
                }
                .into_any()
            } else {
                view
            };
            let view = if framed { view! { <SiteShell>{view}</SiteShell> }.into_any() } else { view };
            let html = without_marks(&view.to_html());
            Some(Body { html, head, status })
        });
        owner.unset_with_forced_cleanup();
        body
    }
}

/// Nothing is at this address, or nothing this reader may be told of.
pub fn not_there(address: &Address) -> Option<Drawn> {
    let t = use_t("c-ui");
    let title = t.s("astray-missing-title", "Nothing is at this address");
    let head = Head {
        title: format!("{title} | RMH Studios"),
        path: address.path.to_string(),
        noindex: true,
        ..Head::default()
    };
    let said = t.s("astray-missing-body", "It may have moved or been removed.");
    let view = drawn(crate::ui::astray::astray(crate::ui::astray::Kind::Missing, title, said, None))?;
    Some(view.with_head(head).with_status(404))
}

/// In place of the app's own "not found", for a browser that asked for a page (`Site::answer`). Not in the list of pages: it
/// has no address of its own.
pub static NOWHERE: Page = Page {
    path: "/not-found",
    // Any page in the site's frame: its sheets are the frame's.
    route: "/_site/privacy",
    title: "Page not found | RMH Studios",
    description: "Nothing is at this address. It may have moved or been removed.",
    draw: nowhere,
    ..PAGE
};

fn nowhere(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-ui");
    let head = Head {
        title: NOWHERE.title.to_owned(),
        description: NOWHERE.description.to_owned(),
        path: address.path.to_string(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    Some(
        drawn(crate::ui::astray::astray(
            crate::ui::astray::Kind::Missing,
            t.s("astray-missing-title", "Nothing is at this address"),
            t.s("astray-missing-body", "It may have moved or been removed."),
            None,
        ))?
        .with_head(head)
        .with_status(404),
    )
}

fn failed(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-ui");
    let said = t.s("page-error-description", "We could not load this page. Try again, or head back home.");
    let again = (address.whole(), t.s("page-error-retry", "Try again").to_owned());
    drawn(crate::ui::astray::astray(
        crate::ui::astray::Kind::Broke,
        t.s("page-error-title", "Something went wrong"),
        said,
        Some(again),
    ))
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
    use super::without_marks;

    #[test]
    fn only_islands_keep_their_marks() {
        let island = r#"<leptos-island><i>a<!>b</i><leptos-island><!></leptos-island><!></leptos-island>"#;
        assert_eq!(without_marks(&format!("x<!>y<b>{island}</b><!>")), format!("xy<b>{island}</b>"));
    }
}
