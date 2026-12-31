//! `lib/rmhcalculator/graph-link.ts`: the link that opens the same functions in anyone's calculator.

use serde::{Deserialize, Serialize};

use super::js;

pub const MAX_FUNCTIONS: usize = 4;
pub const MAX_FUNCTION_LENGTH: usize = 200;
pub const MAX_SEARCH_LENGTH: usize = 8192;
pub const MAX_DOMAIN: f64 = 1e9;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Domain {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Content {
    pub functions: Vec<String>,
    pub domain: Option<Domain>,
}

/// Why a link is refused. `none` is a query that is no graph link at all.
pub type Refusal = &'static str;

/// `application/x-www-form-urlencoded`, decoded as `URLSearchParams` does it: a bad `%` stays as it is.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |i: usize| bytes.get(i).and_then(|b| char::from(*b).to_digit(16));
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 2;
            }
            (b'+', ..) => out.push(b' '),
            (byte, ..) => out.push(byte),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Encoded as `URLSearchParams.toString` does it.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            b if b.is_ascii_alphanumeric() => out.push(char::from(b)),
            b => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(char::from(HEX[usize::from(b >> 4)]));
                out.push(char::from(HEX[usize::from(b & 15)]));
            }
        }
    }
    out
}

fn pairs(search: &str) -> Vec<(String, String)> {
    let search = search.strip_prefix('?').unwrap_or(search);
    search
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(name), decode(value))
        })
        .collect()
}

/// `^-?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$`, either case.
fn is_number(text: &str) -> bool {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let text = text.strip_prefix('-').unwrap_or(text);
    let whole = digits(text);
    let mut rest = &text[whole..];
    if whole > 0 {
        rest = rest.strip_prefix('.').map_or(rest, |part| &part[digits(part)..]);
    } else {
        let Some(part) = rest.strip_prefix('.').filter(|part| digits(part) > 0) else { return false };
        rest = &part[digits(part)..];
    }
    if let Some(power) = rest.strip_prefix(['e', 'E']) {
        let power = power.strip_prefix(['+', '-']).unwrap_or(power);
        let count = digits(power);
        if count == 0 {
            return false;
        }
        rest = &power[count..];
    }
    rest.is_empty()
}

/// One end of a domain: None where there is none, `Some(None)` for one that is no number.
fn end(raw: Option<&str>) -> Option<Option<f64>> {
    let text = js::trim(raw?);
    let number = is_number(text).then(|| text.parse::<f64>().ok()).flatten();
    Some(number.filter(|n| n.is_finite() && n.abs() <= MAX_DOMAIN))
}

pub fn parse(search: &str) -> Result<Content, Refusal> {
    if search.is_empty() {
        return Err("none");
    }
    if js::length(search) > MAX_SEARCH_LENGTH {
        return Err("too-long");
    }
    let pairs = pairs(search);
    let get = |name: &str| pairs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    if get("tab") != Some("graph") {
        return Err("none");
    }
    let raw: Vec<&str> = pairs.iter().filter(|(n, _)| n == "f").map(|(_, v)| v.as_str()).collect();
    if raw.is_empty() {
        return Err("none");
    }
    if raw.len() > MAX_FUNCTIONS {
        return Err("too-many");
    }
    let mut functions = Vec::new();
    for function in raw {
        if js::length(function) > MAX_FUNCTION_LENGTH {
            return Err("function-too-long");
        }
        let text = js::trim(function);
        if text.chars().any(|c| c < ' ' || ('\u{7f}'..='\u{9f}').contains(&c)) {
            return Err("bad-function");
        }
        if !text.is_empty() {
            functions.push(text.to_owned());
        }
    }
    if functions.is_empty() {
        return Err("bad-function");
    }
    let domain = match (end(get("min")), end(get("max"))) {
        (None, None) => None,
        (Some(Some(min)), Some(Some(max))) if max > min => Some(Domain { min, max }),
        _ => return Err("bad-domain"),
    };
    Ok(Content { functions, domain })
}

/// The link, or None when it would not be one the parser accepts.
pub fn build(origin: &str, content: &Content) -> Option<String> {
    let mut query = "tab=graph".to_owned();
    for function in content.functions.iter().map(|f| js::trim(f)).filter(|f| !f.is_empty()) {
        query.push_str("&f=");
        query.push_str(&encode(function));
    }
    if let Some(Domain { min, max }) = content.domain {
        query.push_str(&format!("&min={}&max={}", encode(&js::number(min)), encode(&js::number(max))));
    }
    parse(&query).ok().map(|_| format!("{origin}/rmhcalculator?{query}"))
}
