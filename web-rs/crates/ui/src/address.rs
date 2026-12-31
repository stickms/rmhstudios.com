//! The address a page is drawn at.

use std::fmt::Write;
use std::sync::Arc;

/// `/news/a-story?p=2`, matched to `/news/:slug`: its path without its language, what `:slug` stands for, and its query.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Address {
    pub path: Arc<str>,
    params: Vec<(&'static str, String)>,
    query: Vec<(String, String)>,
}

impl Address {
    /// Any path, with no names in it: where nothing is.
    pub fn at(path: &str) -> Address {
        Address { path: path.into(), ..Self::default() }
    }

    pub fn has_query(&self) -> bool {
        !self.query.is_empty()
    }

    /// `path` as `pattern` reads it. None if it is another page's. A trailing slash is another address.
    pub fn matched(pattern: &'static str, path: &str, query: Option<&str>) -> Option<Address> {
        let mut params = Vec::new();
        let (mut parts, mut given) = (pattern.split('/'), path.split('/'));
        loop {
            let part = parts.next();
            // `*name`, last: all that is left, its slashes kept (a DOI).
            if let Some(name) = part.and_then(|part| part.strip_prefix('*')) {
                let rest = given.map(|one| decode(one, false)).collect::<Option<Vec<_>>>()?.join("/");
                if rest.trim_matches('/').is_empty() {
                    return None;
                }
                params.push((name, rest));
                break;
            }
            match (part, given.next()) {
                (None, None) => break,
                (Some(part), Some(given)) => match part.strip_prefix(':') {
                    Some(name) if !given.is_empty() => params.push((name, decode(given, false)?)),
                    None if part == given => {}
                    _ => return None,
                },
                _ => return None,
            }
        }
        let query = query.unwrap_or_default().split('&').filter(|pair| !pair.is_empty());
        let query = query.filter_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(name, true)?, decode(value, true)?))
        });
        Some(Address { path: path.into(), params, query: query.collect() })
    }

    /// What `:name` stands for.
    pub fn param(&self, name: &str) -> &str {
        self.params.iter().find(|(n, _)| *n == name).map(|(_, value)| value.as_str()).unwrap_or_default()
    }

    /// `?name=`, trimmed. None when it is not there or empty.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(n, _)| n == name).map(|(_, value)| value.trim()).filter(|value| !value.is_empty())
    }

    /// The path with its query, as a link back here writes it.
    pub fn whole(&self) -> String {
        let query: Vec<(&str, Option<&str>)> = self.query.iter().map(|(n, v)| (n.as_str(), Some(v.as_str()))).collect();
        href(&self.path, &query)
    }

    /// Whether `other` has everything this query asks for.
    pub fn holds_in(&self, other: &Address) -> bool {
        self.query.iter().all(|pair| other.query.contains(pair))
    }
}

/// `path` with those of `query` that have a value.
pub fn href(path: &str, query: &[(&str, Option<&str>)]) -> String {
    let mut out = path.to_owned();
    let mut mark = '?';
    for (name, value) in query {
        if let Some(value) = value {
            out.push(mark);
            encode(&mut out, name, true);
            out.push('=');
            encode(&mut out, value, true);
            mark = '&';
        }
    }
    out
}

/// One part of a path, made safe to put between slashes.
pub fn segment(text: &str) -> String {
    let mut out = String::new();
    encode(&mut out, text, false);
    out
}

/// As the browser's `URLSearchParams` writes a query, or `encodeURIComponent` a path.
fn encode(out: &mut String, text: &str, query: bool) {
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => out.push(byte.into()),
            b'!' | b'~' | b'\'' | b'(' | b')' if !query => out.push(byte.into()),
            b' ' if query => out.push('+'),
            _ => drop(write!(out, "%{byte:02X}")),
        }
    }
}

fn decode(text: &str, query: bool) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'+' if query => b' ',
            b'%' => {
                let digit = |b: Option<u8>| (b? as char).to_digit(16);
                (digit(bytes.next())? * 16 + digit(bytes.next())?) as u8
            }
            byte => byte,
        });
    }
    String::from_utf8(out).ok()
}

impl Address {
    /// The query as it came, name and value, for a page that writes it anew.
    pub fn pairs(&self) -> &[(String, String)] {
        &self.query
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_reads_the_parts_that_vary() {
        let at = |path, query| Address::matched("/news/:slug", path, query);
        let address = at("/news/caf%C3%A9-1", Some("p=a+b%26c&empty=&x")).unwrap();
        assert_eq!((address.param("slug"), address.query("p")), ("café-1", Some("a b&c")));
        assert_eq!((address.query("empty"), address.query("x"), address.query("y")), (None, None, None));
        for other in ["/news", "/news/", "/news/a/b", "/blog/a", "/news/%ff", "/news/a%"] {
            assert_eq!(at(other, None), None, "{other}");
        }
    }

    #[test]
    fn an_address_is_written_as_a_browser_writes_it() {
        assert_eq!(
            href("/news", &[("q", Some("a b&ü")), ("page", None), ("c", Some("1"))]),
            "/news?q=a+b%26%C3%BC&c=1"
        );
        assert_eq!(href("/news", &[("q", None)]), "/news");
        assert_eq!(segment("a b/c"), "a%20b%2Fc");
        let doi = Address::matched("/x/doi/*doi", "/x/doi/10.1/a%20b/c", None).unwrap();
        assert_eq!(doi.param("doi"), "10.1/a b/c");
        assert_eq!(Address::matched("/x/doi/*doi", "/x/doi/", None), None);
    }
}
