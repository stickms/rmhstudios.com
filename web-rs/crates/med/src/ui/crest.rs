//! A school's crest, or its initials (`SchoolCrest.tsx`, `engine/crests.ts`).

use leptos::prelude::*;

/// The slugs with a committed picture (`data/medschools/crests.json`, one string a line).
const MANIFEST: &str = include_str!("../../../../../data/medschools/crests.json");

fn has_picture(slug: &str) -> bool {
    MANIFEST
        .lines()
        .any(|line| line.trim().trim_end_matches(',').strip_prefix('"').and_then(|l| l.strip_suffix('"')) == Some(slug))
}

/// Up to two capitals from the significant words of the name.
pub fn initials(name: &str) -> String {
    name.split(|c: char| c.is_whitespace() || "-–,()".contains(c))
        .filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
        .filter(|w| !["the", "of", "at", "and", "for"].contains(&w.to_ascii_lowercase().as_str()))
        .take(2)
        .filter_map(|w| w.chars().next().map(|c| c.to_ascii_uppercase()))
        .collect()
}

/// `size` is 20, 24, 40 or 76. Decorative: the name is always printed beside it.
#[component]
pub fn SchoolCrest(
    #[prop(into)] slug: String,
    #[prop(into)] name: String,
    #[prop(default = 24)] size: u32,
) -> impl IntoView {
    let inner = if has_picture(&slug) {
        let src = format!("/images/medschools/crests/{slug}.webp");
        view! { <img src=src width=size height=size loading="lazy" decoding="async" alt="" /> }.into_any()
    } else {
        view! { <span aria-hidden="true">{initials(&name)}</span> }.into_any()
    };
    view! { <span class=format!("medapp-crest medapp-crest--{size}")>{inner}</span> }
}
