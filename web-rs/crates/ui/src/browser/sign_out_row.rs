//! The Sign out row of /sections.

use leptos::prelude::document;

use super::listen;
use crate::islands::sign_out;

pub fn attach() {
    if let Ok(Some(button)) = document().query_selector("button.sections-list__row") {
        listen(&button, "click", false, |_| sign_out::begin(None));
    }
}
