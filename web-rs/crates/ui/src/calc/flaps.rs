//! A number on split flaps, for the departures board of /predictions.

use crate::calc::html::esc;

/// Each character its own tile, read left to right in every language. It is decoration: whoever draws it says the number
/// in words beside it.
pub fn flaps(text: &str) -> String {
    let mut out = String::from(r#"<span class="dep-flaps" dir="ltr" aria-hidden="true">"#);
    for (n, c) in text.chars().enumerate() {
        out += if c == '%' {
            r#"<span class="dep-flap dep-flap--unit" style="--c:"#
        } else {
            r#"<span class="dep-flap" style="--c:"#
        };
        out += &n.min(5).to_string();
        out += r#"">"#;
        out += &esc(&c.to_string());
        out += "</span>";
    }
    out + "</span>"
}
