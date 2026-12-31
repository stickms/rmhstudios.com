//! RMH Research's rules with no page in them: where a paper's address leads (`components/rmh-research/paper-link.ts`),
//! what a search's address says (`lib/rmh-research/params.ts`), the sections and the figures.

use super::store::coins;
use crate::address::{href, segment};

pub mod find;
pub mod fields;
pub mod ids;
pub mod library;
pub mod rindex;
pub mod search;
pub mod sheet;

pub const HOME: &str = "/rmh-research";

/// A count in the reader's language, with Western digits on Arabic pages (`paper/figures.ts`).
pub fn figure(language: &str, n: i64) -> String {
    coins(language, n)
}

/// Where a paper's title leads (`paperLink`): its sheet, another site, or nowhere. A DOI goes to the splat route, whose
/// segments keep their slashes.
pub fn paper_href(id: &str, landing: Option<&str>) -> Option<String> {
    let web = |url: Option<&str>| {
        let url = url.map(str::trim)?;
        let low = url.get(..8).unwrap_or(url).to_ascii_lowercase();
        (low.starts_with("http://") || low.starts_with("https://")).then(|| url.to_owned())
    };
    let raw = id.trim();
    if raw.is_empty() {
        return web(landing);
    }
    let prefixed = raw.split_once(':').and_then(|(scheme, value)| {
        let scheme = scheme.to_ascii_lowercase();
        (matches!(scheme.as_str(), "doi" | "pmid" | "pmcid" | "arxiv") && !value.is_empty())
            .then(|| (scheme, value.trim()))
    });
    let Some((scheme, value)) = prefixed else {
        // An OpenAlex work id, the only bare address.
        let digits = raw.strip_prefix(['W', 'w']).unwrap_or_default();
        if (2..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
            return Some([HOME, "/paper/", &raw.to_ascii_uppercase()].concat());
        }
        return web(landing);
    };
    if scheme == "doi" {
        let doi = strip_resolver(value).split('/').filter(|part| !part.is_empty()).collect::<Vec<_>>();
        return (!doi.is_empty()).then(|| {
            let path = doi.iter().map(|part| segment(&part.to_lowercase())).collect::<Vec<_>>().join("/");
            [HOME, "/paper/doi/", &path].concat()
        });
    }
    if scheme == "arxiv" && value.contains('/') {
        return Some(["https://arxiv.org/abs/", value].concat());
    }
    // The router writes `:` as it is in a path segment.
    Some([HOME, "/paper/", &scheme, ":", &segment(value)].concat())
}

fn strip_resolver(value: &str) -> &str {
    let low = value.to_ascii_lowercase();
    for start in ["https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/"] {
        if low.starts_with(start) {
            return &value[start.len()..];
        }
    }
    value
}

/// The site's reader for a paper, only for an address that is one path segment (`isReaderAddress`).
pub fn reader_href(id: &str) -> Option<String> {
    (ids::is_work_address(id) && !id.contains('/')).then(|| [HOME, "/read/", &segment(id).replace("%3A", ":")].concat())
}

pub fn author_href(id: &str) -> String {
    [HOME, "/authors/", &segment(id)].concat()
}

/// `/rmh-research/search?q=`.
pub fn search_for(q: &str) -> String {
    href("/rmh-research/search", &[("q", Some(q))])
}

/// The six places the head and foot name, in their order (`page-keys.ts`): id and address.
pub const SECTIONS: [(&str, &str); 6] = [
    ("search", "/rmh-research"),
    ("fields", "/rmh-research/fields"),
    ("register", "/rmh-research/authors"),
    ("reports", "/rmh-research/reports"),
    ("reader", "/rmh-research/read"),
    ("library", "/rmh-research/library"),
];

/// The section a page's key falls in (`SECTION_OF`).
pub fn section_of(page: &str) -> Option<&'static str> {
    Some(match page {
        "search" | "paper" => "search",
        "fields" | "field" | "topic" => "fields",
        "authors" | "author" | "works" | "rindex" => "register",
        "reports" | "sources" | "psychology" | "leak" | "optimization" => "reports",
        "reader" => "reader",
        "library" => "library",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paper_leads_where_paper_link_says() {
        let to = |id| paper_href(id, None);
        assert_eq!(to("w2741809807").as_deref(), Some("/rmh-research/paper/W2741809807"));
        assert_eq!(to("doi:10.1038/S41586-020").as_deref(), Some("/rmh-research/paper/doi/10.1038/s41586-020"));
        assert_eq!(to("doi:https://doi.org/10.1/a//b c/").as_deref(), Some("/rmh-research/paper/doi/10.1/a/b%20c"));
        assert_eq!(to("pmid:123").as_deref(), Some("/rmh-research/paper/pmid:123"));
        assert_eq!(to("arxiv:hep-th/9901001").as_deref(), Some("https://arxiv.org/abs/hep-th/9901001"));
        assert_eq!(to("arxiv:2101.00001").as_deref(), Some("/rmh-research/paper/arxiv:2101.00001"));
        assert_eq!(to("nonsense"), None);
        assert_eq!(paper_href("", Some("https://a.example/x")).as_deref(), Some("https://a.example/x"));
        assert_eq!(paper_href("", Some("javascript:alert(1)")), None);
        assert_eq!(reader_href("doi:10.1/a"), None);
        assert_eq!(reader_href("W12").as_deref(), Some("/rmh-research/read/W12"));
    }
}
