//! `pages/GlossaryPage.tsx`: sorted, grouped and cross-referred in the reader's language, so it is drawn here and not at
//! build time. `browser/brand_deeplink/` keeps its running head.

use std::fmt::Write;

use super::terms::terms;
use crate::calc::brand_deeplink::glossary::{letter_of, plain, see_also, sort_key};
use crate::calc::html::esc;
use crate::i18n::use_t;

/// Where the build's frame leaves room for it.
pub const MARK: &str = "<i data-dl-glossary=\"\"></i>";

pub fn html() -> String {
    let t = use_t("c-deeplink");
    let mut terms = terms();
    terms.sort_by_cached_key(|(_, term, _)| sort_key(term));
    let also = see_also(&terms.iter().map(|&(_, term, def)| (term, def)).collect::<Vec<_>>());
    // The letter and the places of its headwords, in order.
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (at, (_, term, _)) in terms.iter().enumerate() {
        let letter = letter_of(term);
        match groups.last_mut() {
            Some((last, places)) if *last == letter => places.push(at),
            _ => groups.push((letter, vec![at])),
        }
    }

    let word = |at: usize| terms.get(at).map(|(_, term, _)| esc(plain(term))).unwrap_or_default();
    let count = t
        .s("gl.count", "{{n}} entries, {{l}} letters")
        .replace("{{n}}", &terms.len().to_string())
        .replace("{{l}}", &groups.len().to_string());
    let mut out = String::with_capacity(16 * 1024);
    // Writing to a `String` does not fail.
    let _ = write!(
        out,
        "<div class=\"gl\"><header class=\"dl-band dl-band-xl gl-title\" data-align=\"end\"><div class=\"dl-band-card\">\
         <h1 class=\"dl-band-title\"><span class=\"gl-h1\">{}</span></h1><p class=\"dl-band-lede\">{}</p>\
         <p class=\"gl-count dl-fig\" dir=\"auto\">{}</p></div></header>\
         <div class=\"gl-runhead\" aria-hidden=\"true\"><span class=\"gl-runhead-word\">{}</span>\
         <span class=\"gl-runhead-letter\">{}</span><span class=\"gl-runhead-word gl-runhead-last\">{}</span></div>\
         <div class=\"gl-body\"><div class=\"gl-entries\" data-dl-leaf=\"vellum\">",
        esc(t.s("gl.title", "Glossary")),
        esc(t.s("gl.lede", "The words this site uses, defined as narrowly as the methods need them.")),
        esc(&count),
        word(0),
        esc(groups.first().map(|(letter, _)| letter.as_str()).unwrap_or_default()),
        word(5.min(terms.len().saturating_sub(1))),
    );
    for (letter, places) in &groups {
        let letter = esc(letter);
        let _ = write!(
            out,
            "<section id=\"letter-{letter}\" class=\"gl-group\" aria-labelledby=\"letter-h-{letter}\">\
             <h2 id=\"letter-h-{letter}\" class=\"gl-letter\" tabindex=\"-1\">{letter}</h2><dl class=\"gl-list\">"
        );
        for &at in places {
            let Some(&(id, term, def)) = terms.get(at) else { continue };
            let _ = write!(
                out,
                "<div id=\"{id}\" class=\"gl-entry\"><dt class=\"gl-head\">{}</dt><dd class=\"gl-def\">{}",
                esc(term),
                esc(def)
            );
            let refs = also.get(at).map(Vec::as_slice).unwrap_or_default();
            if !refs.is_empty() {
                let _ = write!(
                    out,
                    "<span class=\"gl-also\"><span class=\"gl-also-label dl-sc\">{}</span> ",
                    esc(t.s("gl.see-also", "See also"))
                );
                for (i, &to) in refs.iter().enumerate() {
                    let comma = if i + 1 < refs.len() { "," } else { "" };
                    let id = terms.get(to).map(|t| t.0).unwrap_or_default();
                    let _ = write!(out, "<span><a href=\"#{id}\">{}</a>{comma}</span>", word(to));
                }
                out.push_str("</span>");
            }
            out.push_str("</dd></div>");
        }
        out.push_str("</dl></section>");
    }
    let _ = write!(
        out,
        "</div><nav class=\"gl-thumbs\" aria-label=\"{}\"><button type=\"button\" class=\"gl-arrow\" aria-label=\"{}\">\
         <span aria-hidden=\"true\">‹</span></button><ol class=\"dl-scroller\">",
        esc(t.s("gl.thumbs", "Letters with entries")),
        esc(t.s("gl.prev-letters", "Earlier letters")),
    );
    for (i, (letter, places)) in groups.iter().enumerate() {
        let label = t
            .s("gl.tab-label", "Letter {{l}}, {{n}} entries")
            .replace("{{l}}", letter)
            .replace("{{n}}", &places.len().to_string());
        let current = if i == 0 { " aria-current=\"true\"" } else { "" };
        let letter = esc(letter);
        let _ = write!(
            out,
            "<li><a href=\"#letter-{letter}\" class=\"gl-tab\"{current} aria-label=\"{}\">\
             <span class=\"gl-tab-letter\">{letter}</span><span class=\"gl-tab-n\">{}</span></a></li>",
            esc(&label),
            places.len()
        );
    }
    let _ = write!(
        out,
        "</ol><button type=\"button\" class=\"gl-arrow\" aria-label=\"{}\"><span aria-hidden=\"true\">›</span></button>\
         </nav></div></div>",
        esc(t.s("gl.next-letters", "Later letters"))
    );
    out
}
