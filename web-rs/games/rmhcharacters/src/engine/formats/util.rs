//! Shared helpers for the format converters (`formats/util.ts`).

use super::super::factory::js_number;
use super::super::types::*;
use super::super::value::Value;

/// A number as script writes one.
pub fn number(n: f64) -> String {
    if n == 0.0 {
        "0".to_owned()
    } else if n.fract() == 0.0 && n.abs() < 9e15 {
        (n as i64).to_string()
    } else {
        n.to_string()
    }
}

/// A letter without its marks (`normalize('NFKD')` with the combining marks dropped), for Latin letters.
fn unmarked(c: char, out: &mut String) {
    const PLAIN: [(&str, char); 23] = [
        ("àáâãäåāăą", 'a'),
        ("çćĉċč", 'c'),
        ("ď", 'd'),
        ("èéêëēĕėęě", 'e'),
        ("ĝğġģ", 'g'),
        ("ĥ", 'h'),
        ("ìíîïĩīĭį", 'i'),
        ("ĵ", 'j'),
        ("ķ", 'k'),
        ("ĺļľ", 'l'),
        ("ñńņň", 'n'),
        ("òóôõöōŏő", 'o'),
        ("ŕŗř", 'r'),
        ("śŝşš", 's'),
        ("ţť", 't'),
        ("ùúûüũūŭůűų", 'u'),
        ("ŵ", 'w'),
        ("ýÿŷ", 'y'),
        ("źżž", 'z'),
        ("ª", 'a'),
        ("º", 'o'),
        ("²", '2'),
        ("³", '3'),
    ];
    if c.is_ascii() {
        out.push(c);
    } else if !('\u{300}'..='\u{36f}').contains(&c) {
        out.push(PLAIN.iter().find(|(had, _)| had.contains(c)).map_or(c, |p| p.1));
    }
}

pub fn slug(s: &str) -> String {
    let mut plain = String::new();
    for c in s.to_lowercase().chars() {
        unmarked(c, &mut plain);
    }
    let mut out = String::new();
    let mut gap = false;
    for c in plain.chars().filter(|c| !matches!(c, '\'' | '’')) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// Something with an id and a name, as `matchByName` takes.
pub trait Entry {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
}
macro_rules! entries {
    ($($kind:ty),*) => {$(
        impl Entry for $kind {
            fn id(&self) -> &str {
                &self.id
            }
            fn name(&self) -> &str {
                &self.name
            }
        }
    )*};
}
entries!(
    Dnd5eClass,
    Dnd5eSubclass,
    Dnd5eSpecies,
    Dnd5eBackground,
    Dnd5eFeat,
    Dnd5eSpell,
    Dnd5eWeapon,
    Dnd5eArmor,
    Dnd5eGear,
    Pf2eAncestry,
    Pf2eHeritage,
    Pf2eBackground,
    Pf2eClass,
    Pf2eSubclass,
    Pf2eFeat,
    Pf2eSpell,
    Pf2eWeapon,
    Pf2eArmor,
    Pf2eGear
);
impl<T: Entry> Entry for &T {
    fn id(&self) -> &str {
        (**self).id()
    }
    fn name(&self) -> &str {
        (**self).name()
    }
}

/// Without what stands in brackets (`/\(.*?\)/g`).
pub(crate) fn unbracketed(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        match after.find([')', '\n']) {
            Some(close) if after.as_bytes()[close] == b')' => {
                out.push_str(&rest[..open]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out + rest
}

/// Find a data entry by id or by (loosely matched) name.
pub fn match_by_name<'a, T: Entry>(list: &'a [T], name: &str) -> Option<&'a T> {
    if name.trim().is_empty() {
        return None;
    }
    let s = slug(&unbracketed(name));
    list.iter()
        .find(|x| x.id() == s)
        .or_else(|| list.iter().find(|x| slug(x.name()) == s))
        .or_else(|| {
            list.iter().find(|x| {
                let had = slug(x.name());
                s.starts_with(&had) || had.starts_with(&s)
            })
        })
}

/// `matchByName` of a value that may be no string.
pub fn match_value<'a, T: Entry>(list: &'a [T], name: &Value) -> Option<&'a T> {
    match_by_name(list, name.str()?)
}

pub fn as_str(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        Value::Num(n) => number(*n),
        _ => String::new(),
    }
}

pub fn as_num(v: &Value, fallback: f64) -> f64 {
    let n = match v {
        Value::Num(n) => *n,
        Value::Str(s) => js_number(s),
        _ => f64::NAN,
    };
    if n.is_finite() { n } else { fallback }
}

/// Takes the tags out: `<br>` and the end of a block become new lines.
pub fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let tag = &rest[open..];
        let Some(close) = tag[1..].find('>').map(|i| i + 1) else {
            rest = tag;
            break;
        };
        if close == 1 {
            // `<>` is no tag.
            out.push('<');
            rest = &tag[1..];
            continue;
        }
        let inner = tag[1..close].to_ascii_lowercase();
        let br = inner.strip_prefix("br").is_some_and(|r| {
            let r = r.trim_start();
            r.is_empty() || r == "/"
        });
        let block = inner.strip_prefix('/').is_some_and(|r| {
            matches!(r, "p" | "div" | "li")
                || (r.len() == 2 && r.starts_with('h') && r.as_bytes()[1].is_ascii_digit())
        });
        if br || block {
            out.push('\n');
        }
        rest = &tag[close + 1..];
    }
    out.push_str(rest);
    let mut out = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().to_owned()
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Paragraphs → minimal HTML for formats that store rich text.
pub fn to_html(s: &str) -> String {
    let mut parts = Vec::new();
    let mut rest = s;
    while let Some(at) = rest.find("\n\n") {
        parts.push(&rest[..at]);
        rest = rest[at..].trim_start_matches('\n');
    }
    parts.push(rest);
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p>{}</p>", escape_html(p).replace('\n', "<br>")))
        .collect()
}

/// Random 16-char id in Foundry's alphabet.
pub fn foundry_id(env: &mut dyn Env) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..16).map(|_| CHARS[(env.word() & 0xff) as usize % CHARS.len()] as char).collect()
}
