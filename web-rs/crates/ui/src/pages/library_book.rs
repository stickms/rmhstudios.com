//! /library/:slug (`app/routes/library.$slug.tsx`): the book reader. The server draws the reader's frame with the cover
//! where the book will stand; `browser/reader/` opens the file and works everything else.

use leptos::prelude::*;
use serde_json::{Value, json};

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::viewer::use_user;

/// Off until a browser run has seen the reader work: React's page draws the address until then.
const SHIPS: bool = false;

/// The book, as whoever may open it gets it: a hidden or missing one is a 404, which React answers.
pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/library/", &segment(address.param("slug"))].concat()]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    if !SHIPS {
        return None;
    }
    let said: Value = answers.found(0)?;
    let data: Value = answers.found(1)?;
    let book = said.get("book")?.clone();
    // A build without its islands has none of the programs the reader hosts.
    let libs = data["src"].as_str()?.to_owned();
    // The widget of highlights, Listen and the reading clock (`components/reading/rust-widget.ts`).
    let tools = data["tools"].as_str()?.to_owned();
    let text = |key: &str| book[key].as_str().unwrap_or_default().to_owned();
    let (title, description) = (text("title"), text("description"));
    let path = ["/library/", &segment(address.param("slug"))].concat();
    let head = Head {
        title: format!("{title} | RMH Studios Library"),
        description: description.clone(),
        path: path.clone(),
        kind: "book",
        json_ld: vec![schema(&title, &description, &path)],
        ..Head::default()
    };
    Some(drawn(view_of(book, title, data["faces"].clone(), [libs, tools]))?.with_head(head))
}

/// `bookSchema` (`lib/schema.ts`).
fn schema(name: &str, description: &str, path: &str) -> Value {
    const SITE: &str = "https://rmhstudios.com";
    let mut node = json!({
        "@context": "https://schema.org",
        "@type": "Book",
        "name": name,
        "url": format!("{SITE}{path}"),
        "publisher": { "@type": "Organization", "name": "RMH Studios", "url": SITE },
    });
    if !description.is_empty() {
        node["description"] = description.into();
    }
    node
}

fn view_of(book: Value, title: String, faces: Value, [libs, tools]: [String; 2]) -> impl IntoView {
    // The reader has no frame of the site to name the member on.
    let member = use_user().map(|user| user.id);
    let t = use_t("c-library");
    let back = t.s("back-to-library", "Back to library");
    let details = t.s("show-book-details", "Show book details");
    let opening = t.s("opening-book", "Opening book…");
    let cover = book["coverUrl"].as_str().map(str::to_owned);
    let shown = title.clone();
    view! {
        <main
            class="lib-reader"
            tabindex="-1"
            data-reader=""
            data-no-keep=""
            aria-busy="true"
            data-book=book.to_string()
            data-faces=faces.to_string()
            data-libs=libs
            data-tools=tools
            data-member=member
        >
            <header class="lib-reader__bar">
                <a href="/library" class="lib-reader__btn" aria-label=back>
                    {icon(Icon::ArrowLeft, "size-4 rtl:-scale-x-100")}
                </a>
                <button type="button" class="lib-reader__identity" data-do="details" aria-label=details>
                    <span class="lib-reader__title" title=shown dir="auto">
                        {title}
                    </span>
                </button>
                <div class="lib-reader__actions"></div>
            </header>
            <p
                role="status"
                aria-live="polite"
                data-continued=""
                class="t-meta pointer-events-none absolute inset-x-0 top-20 z-10 px-4 text-center"
            ></p>
            <div class="lib-reader__stage">
                <div class="lib-reader__viewport">
                    <div class="lib-reader__cover" aria-hidden="true">
                        {cover.map(|src| view! { <img src=src alt="" decoding="async" /> })}
                    </div>
                </div>
                <p class="lib-reader__loading t-meta" role="status" aria-live="polite">
                    {opening}
                </p>
                <div class="lib-reader__scrub" aria-hidden="true"></div>
            </div>
        </main>
    }
}
