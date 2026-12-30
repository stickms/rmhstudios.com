//! A burst of paper over a win: eighty slips thrown up from a point near the bottom of the window.

use std::time::Duration;

use leptos::prelude::*;

use crate::browser::dom::{append, number};

const COLOURS: [&str; 3] = ["#FFD700", "#F5A623", "#22c55e"];

/// `across` is where from, as a share of the window's width. Not drawn under Still motion: the caller asks.
pub fn burst(across: f64) {
    let mut html = String::from(r#"<div class="cas-burst" aria-hidden="true">"#);
    for i in 0..80 {
        let random = js_sys::Math::random;
        let x = (random() - 0.5) * 60.0;
        let up = 25.0 + random() * 45.0;
        html += &[
            r#"<i style="left:"#,
            &number((across * 100.0).round()),
            "%;--x:",
            &number(x.round()),
            "vw;--y:-",
            &number(up.round()),
            "vh;--r:",
            &number((random() * 720.0).round()),
            "deg;background:",
            COLOURS[i % 3],
            r#""></i>"#,
        ]
        .concat();
    }
    html += "</div>";
    if let Some(burst) = append(&html) {
        set_timeout(move || burst.remove(), Duration::from_millis(1800));
    }
}
