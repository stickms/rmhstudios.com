//! What a reader typed, or an address names (`lib/rmh-research/scholar/ids.ts`).

fn digits(text: &str, least: usize, most: usize) -> bool {
    (least..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether the work page can open `id`: an OpenAlex work id, `doi:`, `pmid:`, `pmcid:` or `arxiv:`.
pub fn is_work_address(id: &str) -> bool {
    if id.strip_prefix(['W', 'w']).is_some_and(|rest| digits(rest, 2, 12)) {
        return true;
    }
    id.split_once(':').is_some_and(|(scheme, value)| {
        !value.is_empty() && ["doi", "pmid", "arxiv", "pmcid"].iter().any(|s| scheme.eq_ignore_ascii_case(s))
    })
}

pub fn is_author_address(id: &str) -> bool {
    if id.strip_prefix(['A', 'a']).is_some_and(|rest| digits(rest, 2, 12)) {
        return true;
    }
    let Some((scheme, orcid)) = id.split_once(':') else { return false };
    let parts: Vec<&str> = orcid.split('-').collect();
    scheme.eq_ignore_ascii_case("orcid")
        && parts.len() == 4
        && parts[..3].iter().all(|p| digits(p, 4, 4))
        && parts[3].len() == 4
        && digits(&parts[3][..3], 3, 3)
        && matches!(parts[3].as_bytes()[3], b'0'..=b'9' | b'X' | b'x')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        for id in ["W12", "w999", "doi:10.1/x", "PMID:4", "arxiv:2101.00001"] {
            assert!(is_work_address(id), "{id}");
        }
        for id in ["W1", "a-title-of-old", "doi:", "W12x"] {
            assert!(!is_work_address(id), "{id}");
        }
        assert!(is_author_address("A5023888391"));
        assert!(is_author_address("orcid:0000-0002-1825-009X"));
        assert!(!is_author_address("orcid:0000-0002-1825"));
    }
}
