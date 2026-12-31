//! What a page is: its address, what it asks the app for, what its head says and how it is drawn.

use std::sync::Arc;

use leptos::prelude::*;
use serde::de::DeserializeOwned;

use crate::address::Address;

pub struct Page {
    /// `/news/:slug`: `:slug` is any one part.
    pub path: &'static str,
    /// The React route whose stylesheets it takes from the Vite build.
    pub route: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Alt text for the page's static share card when it differs from the title.
    pub image_alt: Option<&'static str>,
    /// Its own stylesheet (`web-rs/crates/ui/sheets/`), sent inside the document: it is never late and never old.
    pub sheet: Option<&'static str>,
    /// The start of its keys in the `seo` namespace, for a page with an address in every language.
    pub seo: Option<&'static str>,
    pub kept: Kept,
    /// It loads the script for every reader, not only for a member: parts of it work in the browser.
    pub script: bool,
    /// The parts of `browser/lazy.rs` it starts with, fetched along with the script instead of after it.
    pub parts: &'static [&'static str],
    /// The `GET`s of the site's own API whose answers it is drawn from, all sent at once with the reader's cookies.
    pub asks: Option<fn(&Address) -> Vec<String>>,
    /// What it asks for besides, for a reader with a session.
    pub member_asks: Option<fn(&Address) -> Vec<String>>,
    /// Its frame is its own: it is not drawn inside the site's.
    pub bare: bool,
    /// React draws it for a reader with a session, and nothing is asked for it first.
    pub visitors_only: bool,
    /// It is drawn for a site admin and for nobody else, whatever `draw` says: React answers the rest, and sends them
    /// away (`pages/admin/desk.rs`).
    pub admin: bool,
    /// A list the build took from the React app's modules (`scripts/web-rs/data.ts`), answered after [`Page::asks`].
    pub data: Option<&'static str>,
    /// It can be sent before its answers are in: [`Page::draw`] draws it from none of them, its lists as
    /// [`crate::layout::Waiting`]. None for an address whose head or frame the answers decide.
    pub early: bool,
    /// Its `<body>` says where the realtime hub is for a visitor too, not only for a member: a room anyone may watch.
    pub hub: bool,
    /// None hands the page to React.
    /// Asked once the others are answered, and added after them: what only an answer can name.
    pub then: Option<fn(&Address, &Answers) -> Vec<String>>,
    pub draw: fn(&Address, &Answers) -> Option<Drawn>,
}

/// Who else may get the document a signed-out reader got (`server/nitro/anon-html-cache.ts`). A page may only be
/// `Shortly` or `Article` if it is the same for every one of them: its answers are then kept and reused too.
#[derive(Clone, Copy, PartialEq)]
pub enum Kept {
    No,
    Shortly,
    /// It changes when it is published again, not with time.
    Article,
}

/// What most pages are.
pub const PAGE: Page = Page {
    path: "",
    route: "",
    title: "",
    description: "",
    image_alt: None,
    sheet: None,
    seo: None,
    kept: Kept::No,
    script: false,
    parts: &[],
    asks: None,
    member_asks: None,
    bare: false,
    visitors_only: false,
    admin: false,
    data: None,
    early: false,
    then: None,
    hub: false,
    draw: |_, _| None,
};

/// A page as drawn. `head` is only for a page whose head depends on what it was drawn from.
pub struct Drawn {
    pub view: AnyView,
    pub head: Option<Head>,
    pub status: u16,
}

/// The whole page is `view`, and its head is what [`Page`] says.
pub fn drawn(view: impl IntoView + 'static) -> Option<Drawn> {
    Some(Drawn { view: view.into_any(), head: None, status: 200 })
}

impl Drawn {
    pub fn with_head(self, head: Head) -> Self {
        Self { head: Some(head), ..self }
    }

    pub fn with_status(self, status: u16) -> Self {
        Self { status, ..self }
    }
}

/// What a page's head says (`buildMeta` in `lib/seo.ts`).
#[derive(Clone, Default)]
pub struct Head {
    pub title: String,
    pub description: String,
    /// Its canonical address, from the slash on.
    pub path: String,
    /// `og:type`. Empty is `website`.
    pub kind: &'static str,
    /// Its share picture, when it is not the card drawn from the page.
    pub image: Option<Image>,
    /// Alt text for the static share card when `image` is `None`.
    pub image_alt: Option<String>,
    /// `noindex, follow`: search engines keep it out.
    pub hidden: bool,
    /// `noindex` alone: the page says nothing about its links.
    pub noindex: bool,
    /// Nothing about its address goes to where its links lead.
    pub no_referrer: bool,
    /// It names no canonical address.
    pub no_canonical: bool,
    /// The canonical address, when it is not `path` (a page with several addresses).
    pub canonical: Option<String>,
    /// It has no address per language, though others at its path do: no alternates are named.
    pub alone: bool,
    /// `article:published_time`.
    pub published: Option<String>,
    /// The oEmbed address and its title.
    pub oembed: Option<(String, String)>,
    /// The large picture at its top, from another site: fetched with the page.
    pub picture: Option<String>,
    /// The hue and chroma its ground is mixed from, when they are what the page shows and not its set's
    /// (`sheets/ground.css`).
    pub ground: Option<(f64, f64)>,
    /// Its feed: title and path.
    pub feed: Option<(String, String)>,
    /// schema.org nodes as JSON.
    pub json_ld: Vec<serde_json::Value>,
    /// Nobody may store it (`private, no-store`): a draft an admin reads.
    pub unkept: bool,
}

#[derive(Clone)]
pub struct Image {
    /// A path on the site or a whole address.
    pub url: String,
    pub size: Option<(u32, u32)>,
    /// What it shows, when that is not the page's title.
    pub alt: Option<String>,
}

/// What the app answered, in the order the page asked.
#[derive(Clone, Default)]
pub struct Answers(pub Vec<Answer>);

#[derive(Clone)]
pub struct Answer {
    pub status: u16,
    pub body: Arc<[u8]>,
}

pub enum Said<T> {
    Found(T),
    /// The app says there is no such thing.
    Missing,
}

impl Answers {
    /// The answer to the ask at `index`. None when the app failed or said something else than expected; `?` then leaves
    /// the page to React, which has its own way to fail.
    pub fn said<T: DeserializeOwned>(&self, index: usize) -> Option<Said<T>> {
        let answer = self.0.get(index)?;
        match answer.status {
            200..300 => match serde_json::from_slice(&answer.body) {
                Ok(value) => Some(Said::Found(value)),
                Err(error) => {
                    eprintln!("[rmh-web] answer {index} is not what the page expects: {error}");
                    None
                }
            },
            404 | 410 => Some(Said::Missing),
            _ => None,
        }
    }

    /// [`Self::said`], for what is always there.
    pub fn found<T: DeserializeOwned>(&self, index: usize) -> Option<T> {
        match self.said(index)? {
            Said::Found(value) => Some(value),
            Said::Missing => None,
        }
    }
}
