//! /black-lives-matter (`components/blm/BlackLivesMatterPage.tsx`). The build draws the document from the React
//! component itself; `browser/extras/reveal.rs` brings its parts in as they are reached.

use std::time::SystemTime;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::pages::{Answers, Drawn, drawn};

pub const TITLE: &str = "Black Lives Matter | RMH Studios";
pub const DESCRIPTION: &str = "RMH Studios stands with the Black community against racism and injustice. What we commit to in the product we build and in how we work.";

#[derive(Deserialize)]
struct Data {
    body: String,
}

/// The footer's year is the reader's, not the build's.
fn this_year(body: String) -> String {
    let seconds = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut year = site_ui::dates::Moment::from_ms(seconds as i64 * 1000).iso();
    year.truncate(4);
    match body.find("© ") {
        Some(at) => {
            let from = at + "© ".len();
            match body.get(from..from + 4) {
                Some(built) if built.bytes().all(|b| b.is_ascii_digit()) => {
                    [&body[..from], &year, &body[from + 4..]].concat()
                }
                _ => body,
            }
        }
        None => body,
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Data { body } = answers.found(0)?;
    drawn(view! { <div data-odds-reveal="" style="display:contents" inner_html=this_year(body)></div> })
}
