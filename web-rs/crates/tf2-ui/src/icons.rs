//! The icons (`tables.ts`).

use kit::{Html, html};

/// The shapes inside a 24 by 24 drawing.
#[derive(Clone, Copy, PartialEq)]
pub struct Icon(&'static str);

/// Beside words that say the same: nobody hears it.
pub fn icon(what: Icon, class: &str) -> Html {
    html! {
        svg class=(class) viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (what) }
    }
}

impl maud::ToHtml for Icon {
    fn append_html_to(&self, out: &mut maud::Output) {
        out.push_already_escaped(self.0);
    }
}

// Every icon the React components draw, by its name in capitals.
include!(concat!(env!("OUT_DIR"), "/icons.rs"));
