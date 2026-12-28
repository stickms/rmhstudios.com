use leptos::prelude::*;

use crate::dates::{Day, Moment};

/// A date the browser turns into how long ago it was, and keeps so (`browser/ago.rs`). A cached page cannot know.
#[component]
pub fn RelativeTime(at: Moment) -> impl IntoView {
    view! {
        <time datetime=at.iso() data-ago="">
            {at.day(Day::Short)}
        </time>
    }
}
