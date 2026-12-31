//! The arithmetic of /developer and its explorer, as `lib/api/ip-allowlist.ts`, `lib/api/tier-limits.ts` and
//! `lib/developer/explorer.ts` do it. The server holds the same rules; these say so before anything is sent.

use std::net::{IpAddr, Ipv4Addr};

pub const MAX_ALLOWED: usize = 20;

#[derive(Debug, PartialEq)]
pub enum CidrProblem {
    Invalid(String),
    OpenRange,
    Prefix { min: u32, max: u32 },
    TooMany,
}

/// One address or range as the network it names. IPv4 written inside IPv6 is IPv4.
fn network(text: &str) -> Result<(bool, u128, u32), CidrProblem> {
    let invalid = || CidrProblem::Invalid(text.to_owned());
    let (address, prefix) = match text.split_once('/') {
        Some((address, prefix)) => {
            if prefix.is_empty() || prefix.len() > 3 || !prefix.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid());
            }
            (address, Some(prefix.parse::<u32>().map_err(|_| invalid())?))
        }
        None => (text, None),
    };
    let address: IpAddr = address.parse().map_err(|_| invalid())?;
    let (mut v4, mut value, mut prefix) = match address {
        IpAddr::V4(a) => (true, u128::from(u32::from(a)), prefix.unwrap_or(32)),
        IpAddr::V6(a) => (false, u128::from(a), prefix.unwrap_or(128)),
    };
    if !v4 && value >> 32 == 0xffff && prefix >= 96 {
        (v4, value, prefix) = (true, u128::from(u32::from(Ipv4Addr::from(value as u32))), prefix - 96);
    }
    if prefix == 0 {
        return Err(CidrProblem::OpenRange);
    }
    let (min, max) = if v4 { (8, 32) } else { (16, 128) };
    if prefix < min || prefix > max {
        return Err(CidrProblem::Prefix { min, max });
    }
    let host = max - prefix;
    Ok((v4, (value >> host) << host, prefix))
}

/// The lines of the "Allowed addresses" field: what would be saved, and each problem with its line.
pub fn allowlist(text: &str) -> (Vec<String>, Vec<(usize, CidrProblem)>) {
    let (mut entries, mut problems, mut seen) = (Vec::new(), Vec::new(), Vec::new());
    for (index, raw) in text.split('\n').enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        match network(line) {
            Err(problem) => problems.push((index + 1, problem)),
            Ok(found) if seen.contains(&found) => {}
            Ok(_) if entries.len() >= MAX_ALLOWED => problems.push((index + 1, CidrProblem::TooMany)),
            Ok(found) => {
                seen.push(found);
                entries.push(line.to_owned());
            }
        }
    }
    (entries, problems)
}

#[derive(Debug, PartialEq)]
pub enum LimitProblem {
    NotWhole,
    OutOfRange,
}

/// The "Requests per minute" field: blank is the plan's limit.
pub fn limit(text: &str, max: u32) -> Result<Option<u32>, LimitProblem> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.len() > 9 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(LimitProblem::NotWhole);
    }
    match text.parse::<u32>() {
        Ok(n) if n >= 1 && n <= max => Ok(Some(n)),
        _ => Err(LimitProblem::OutOfRange),
    }
}

pub const API_PREFIX: &str = "/api/v1/";
pub const ORIGIN: &str = "https://rmhstudios.com";
const KEY_NAME: &str = "RMH_API_KEY";

pub fn test_key(key: &str) -> bool {
    key.trim().starts_with("rmh_test_")
}

/// A parameter of an endpoint, with what was typed for it.
pub struct Given<'a> {
    pub name: &'a str,
    pub in_path: bool,
    pub required: bool,
    pub value: &'a str,
}

/// The names of the parameters still to fill in.
pub fn missing<'a>(params: &[Given<'a>]) -> Vec<&'a str> {
    params.iter().filter(|p| (p.required || p.in_path) && p.value.trim().is_empty()).map(|p| p.name).collect()
}

pub struct Request {
    pub url: String,
    pub method: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<String>,
}

fn percent(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(char::from(HEX[usize::from(byte >> 4)]));
    out.push(char::from(HEX[usize::from(byte & 15)]));
}

/// A value as one segment of a path: its dots are written out too, so that `..` cannot walk out of it.
fn segment(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(char::from(b));
            }
            _ => percent(&mut out, b),
        }
    }
    out
}

/// A value of a query, as `URLSearchParams` writes it.
fn form(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => out.push(char::from(b)),
            b' ' => out.push('+'),
            _ => percent(&mut out, b),
        }
    }
    out
}

/// The request the explorer sends. None while a path parameter is empty or anything required is, and for a path outside
/// the public API: the explorer calls nothing else.
pub fn request(method: &str, path: &str, params: &[Given], body: Option<&str>, key: &str) -> Option<Request> {
    if !path.starts_with(API_PREFIX) || !missing(params).is_empty() {
        return None;
    }
    let mut url = path.to_owned();
    for p in params.iter().filter(|p| p.in_path) {
        url = url.replace(&["{", p.name, "}"].concat(), &segment(p.value.trim()));
    }
    let mut mark = '?';
    for p in params.iter().filter(|p| !p.in_path && !p.value.trim().is_empty()) {
        url.push(mark);
        url.push_str(&form(p.name));
        url.push('=');
        url.push_str(&form(p.value.trim()));
        mark = '&';
    }
    let mut headers = vec![("Accept", "application/json".to_owned())];
    let key = key.trim();
    if !key.is_empty() {
        headers.push(("Authorization", ["Bearer ", key].concat()));
    }
    let body = body.map(str::trim).filter(|b| !b.is_empty()).map(str::to_owned);
    if body.is_some() {
        headers.push(("Content-Type", "application/json".to_owned()));
    }
    Some(Request { url, method: method.to_owned(), headers, body })
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn shell(text: &str) -> String {
    ["'", &text.replace('\'', r"'\''"), "'"].concat()
}

#[derive(Clone, Copy)]
pub enum Language {
    Curl,
    Fetch,
    Python,
}

/// The request as code to copy. The key is read from the environment unless the reader puts it in.
pub fn snippet(request: &Request, language: Language, with_key: bool) -> String {
    let url = [ORIGIN, &request.url].concat();
    let has_key = request.headers.iter().any(|(name, _)| *name == "Authorization");
    match language {
        Language::Curl => {
            let mut lines = vec![["curl -X ", &request.method, " ", &shell(&url)].concat()];
            for (name, value) in &request.headers {
                lines.push(if *name == "Authorization" && !with_key {
                    ["-H \"Authorization: Bearer $", KEY_NAME, "\""].concat()
                } else {
                    ["-H ", &shell(&[name, ": ", value].concat())].concat()
                });
            }
            if let Some(body) = &request.body {
                lines.push(["--data ", &shell(body)].concat());
            }
            lines.join(" \\\n  ")
        }
        Language::Fetch => {
            let mut lines = vec![
                ["const response = await fetch(", &quoted(&url), ", {"].concat(),
                ["  method: ", &quoted(&request.method), ","].concat(),
                "  headers: {".to_owned(),
            ];
            for (name, value) in &request.headers {
                lines.push(if *name == "Authorization" && !with_key {
                    ["    \"Authorization\": `Bearer ${process.env.", KEY_NAME, "}`,"].concat()
                } else {
                    ["    ", &quoted(name), ": ", &quoted(value), ","].concat()
                });
            }
            lines.push("  },".to_owned());
            if let Some(body) = &request.body {
                lines.push(["  body: ", &quoted(body), ","].concat());
            }
            lines.push("});".to_owned());
            lines.push("console.log(response.status, await response.json());".to_owned());
            lines.join("\n")
        }
        Language::Python => {
            let mut lines = Vec::new();
            if has_key && !with_key {
                lines.extend(["import os".to_owned(), String::new()]);
            }
            lines.extend(["import requests", "", "response = requests.request("].map(str::to_owned));
            lines.push(["    ", &quoted(&request.method), ","].concat());
            lines.push(["    ", &quoted(&url), ","].concat());
            lines.push("    headers={".to_owned());
            for (name, value) in &request.headers {
                lines.push(if *name == "Authorization" && !with_key {
                    ["        \"Authorization\": \"Bearer \" + os.environ[\"", KEY_NAME, "\"],"].concat()
                } else {
                    ["        ", &quoted(name), ": ", &quoted(value), ","].concat()
                });
            }
            lines.push("    },".to_owned());
            if let Some(body) = &request.body {
                lines.push(["    data=", &quoted(body), ","].concat());
            }
            lines.extend([")", "print(response.status_code, response.json())"].map(str::to_owned));
            lines.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_allowlist_is_read_as_the_server_reads_it() {
        let (entries, problems) = allowlist("203.0.113.7\n\n 10.1.2.3/24\n10.1.2.0/24\n::ffff:10.0.0.0/104\n");
        assert_eq!(entries, ["203.0.113.7", "10.1.2.3/24", "::ffff:10.0.0.0/104"]);
        assert!(problems.is_empty());
        let (_, problems) = allowlist("example.com\n0.0.0.0/0\n10.0.0.0/4\n01.2.3.4");
        assert_eq!(
            problems,
            [
                (1, CidrProblem::Invalid("example.com".into())),
                (2, CidrProblem::OpenRange),
                (3, CidrProblem::Prefix { min: 8, max: 32 }),
                (4, CidrProblem::Invalid("01.2.3.4".into())),
            ]
        );
        let many: String = (0..21).map(|i| format!("10.0.0.{i}\n")).collect();
        assert_eq!(allowlist(&many).1, [(21, CidrProblem::TooMany)]);
    }

    #[test]
    fn a_limit_is_blank_or_within_the_plan() {
        assert_eq!(limit(" ", 120), Ok(None));
        assert_eq!(limit("120", 120), Ok(Some(120)));
        assert_eq!(limit("121", 120), Err(LimitProblem::OutOfRange));
        assert_eq!(limit("1.5", 120), Err(LimitProblem::NotWhole));
    }

    #[test]
    fn a_request_stays_in_the_public_api_and_keeps_the_key_out_of_code() {
        let params = [
            Given { name: "handle", in_path: true, required: true, value: "../me" },
            Given { name: "q", in_path: false, required: false, value: "a b&c" },
        ];
        let made = request("GET", "/api/v1/users/{handle}", &params, None, "rmh_live_secret").unwrap();
        assert_eq!(made.url, "/api/v1/users/%2E%2E%2Fme?q=a+b%26c");
        for language in [Language::Curl, Language::Fetch, Language::Python] {
            assert!(!snippet(&made, language, false).contains("secret"));
            assert!(snippet(&made, language, true).contains("secret"));
        }
        assert!(request("GET", "/api/developer/keys", &[], None, "").is_none());
    }
}
