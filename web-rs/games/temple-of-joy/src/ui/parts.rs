//! The temple's own primitives (`ui.tsx`) as the shell uses them.

use kit::{Html, html};

/// `TempleButton`: which look, how big, whether it pulses, and what a press does.
pub struct Button {
    pub variant: &'static str,
    pub small: bool,
    pub ready: bool,
    pub press: String,
}

impl Button {
    pub fn new(variant: &'static str, press: String) -> Self {
        Self { variant, small: false, ready: false, press }
    }
    pub fn small(self) -> Self {
        Self { small: true, ..self }
    }
    pub fn ready(self) -> Self {
        Self { ready: true, ..self }
    }
    pub fn draw(self, inside: Html) -> Html {
        html! {
            button type="button" data-variant=(self.variant) data-size=(if self.small { "sm" } else { "md" })
                data-ready=[self.ready.then_some("true")] class="toj-btn" data-do=(self.press) {
                (inside)
            }
        }
    }
}

/// `TempleSection`.
pub fn section(title: &str) -> Html {
    html! { p class="toj-section" { (title) } }
}
