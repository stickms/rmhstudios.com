//! What every screen is made from, and what a screen's code sets on the panels of the files.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use tf2_hud::cond::Env;
use tf2_hud::js::{self, Named, same, show};
use tf2_hud::kv::{Doc, Node};
use tf2_hud::language::Tokens;
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{Embed, Face, Read, read_cached};
use tf2_hud::scheme::{Font, Scheme};

/// The HUD, the screen it is drawn on, and where the pointer is.
#[derive(Clone, Copy)]
pub struct Common<'a> {
    /// The author's files before the game's.
    pub read: Read<'a>,
    pub scheme: &'a Scheme,
    pub env: Env,
    pub minmode: bool,
    pub strings: &'a Tokens,
    pub screen: Screen,
    /// The id of the button the pointer or the keyboard is on.
    pub hover: Option<&'a str>,
    /// How wide a line is: what a canvas measures, or `tf2_hud::scene::guess_width`.
    pub measure: &'a dyn Fn(&str, &Face) -> f64,
}

/// Blocks in blocks that a panel is looked for in. A file may be anybody's.
const DEEPEST: usize = 64;

/// The words of a token, or else `english`, with `%s1`, `%s2` and so on filled in.
pub fn words(strings: &Tokens, token: &str, english: &str, args: &[&str]) -> String {
    let mut out = strings.get(&token.to_lowercase()).map_or(english, String::as_str).to_owned();
    for (at, arg) in args.iter().enumerate() {
        out = out.replace(&["%s", &(at + 1).to_string()].concat(), arg);
    }
    out
}

/// What is between the braces of a block. None when one of them is missing.
pub fn inside<'a>(node: Node<'a>) -> Option<&'a str> {
    let (open, close) = node.braces()?;
    node.doc.text.get(open + 1..close.checked_sub(1)?)
}

/// A block of a file, with what is written in it.
pub struct Found {
    pub inner: String,
    pub props: Props,
}

impl<'a> Common<'a> {
    /// The same HUD with other files in it.
    pub fn over<'b>(&self, read: Read<'b>) -> Common<'b>
    where
        'a: 'b,
    {
        Common {
            read,
            scheme: self.scheme,
            env: self.env,
            minmode: self.minmode,
            strings: self.strings,
            screen: self.screen,
            hover: self.hover,
            measure: self.measure,
        }
    }

    pub fn text(&self, token: &str, english: &str) -> String {
        words(self.strings, token, english, &[])
    }
    pub fn with(&self, token: &str, english: &str, args: &[&str]) -> String {
        words(self.strings, token, english, args)
    }
    /// What a setting of a file says, which may be a `#Token`.
    pub fn says(&self, raw: &str) -> String {
        raw.strip_prefix('#').map_or_else(|| raw.to_owned(), |token| self.text(token, token))
    }

    pub fn has(&self, file: &str) -> bool {
        (self.read)(file).is_some()
    }
    pub fn doc(&self, file: &str) -> Option<Rc<Doc>> {
        (self.read)(file).map(|text: Cow<str>| read_cached(text))
    }
    pub fn plain(&self) -> Reading {
        Reading { env: self.env, minmode: false }
    }
    /// The settings of the first block of that name in a file, however deep it is.
    pub fn props(&self, file: &str, name: &str) -> Option<Props> {
        fn find<'d>(block: Node<'d>, env: Env, name: &str, deep: usize) -> Option<Node<'d>> {
            for child in block.live(env).filter(Node::is_block) {
                if same(child.key(), name) {
                    return Some(child);
                }
                let below = if deep < DEEPEST { find(child, env, name, deep + 1) } else { None };
                if below.is_some() {
                    return below;
                }
            }
            None
        }
        let doc = self.doc(file)?;
        let node = find(doc.block()?, self.env, name, 0)?;
        Some(Props::of(node, Reading { env: self.env, minmode: self.minmode }))
    }
    /// The block at a path of keys below the top one, in the first of `files` that has it: a file, and then what it
    /// takes in with `#base`.
    pub fn block(&self, files: &[&str], path: &[&str]) -> Option<Found> {
        files.iter().find_map(|file| {
            let doc = self.doc(file)?;
            let node = doc.block()?.scope().at(path).filter(Node::is_block)?;
            Some(Found { inner: inside(node)?.to_owned(), props: Props::of(node, self.plain()) })
        })
    }

    pub fn scale(&self) -> f64 {
        self.screen.scale()
    }
    /// Pixels in units of the files.
    pub fn units(&self, px: f64) -> f64 {
        px / self.scale()
    }
    pub fn font(&self, name: &str) -> Option<(&'a Font, f64)> {
        self.scheme.font(Some(name), self.screen.h)
    }
    /// How wide a line is in pixels.
    pub fn line(&self, words: &str, (font, px): (&Font, f64)) -> f64 {
        let face = Face { font_name: font.name.clone(), px, weight: font.weight, ..Face::default() };
        (self.measure)(words, &face)
    }
}

// Settings that code gives a panel.

/// Keys in small letters, each once.
pub type Keys<'k> = Vec<(&'k str, String)>;

pub fn props(keys: &Keys) -> Props {
    Props::from_pairs(keys.iter().map(|(key, value)| (*key, value.as_str())))
}

/// `[key: value, …]`, of anything that can become a `String`.
macro_rules! keys {
    ($($key:literal: $value:expr),* $(,)?) => { vec![$(($key, String::from($value))),*] };
}
pub(crate) use keys;

pub fn off() -> Props {
    Props::from_pairs([("visible", "0")])
}
pub fn yes(is: bool) -> &'static str {
    if is { "1" } else { "0" }
}

/// A number as a file has it. What is nothing but a sum's lost last digit would be written with an exponent, of which a
/// panel's place reads only the digits before it.
pub fn num(n: f64) -> String {
    if n.abs() < 1e-6 { "0".into() } else { show(n) }
}
/// From the middle: `c-12.5`.
pub fn mid(x: f64) -> String {
    [if x < 0.0 { "c" } else { "c+" }, &num(x)].concat()
}
/// The number in `c-238`.
pub fn from_mid(raw: Option<&str>) -> Option<f64> {
    let rest = raw?.strip_prefix(['c', 'C'])?;
    let sign = usize::from(rest.starts_with(['+', '-']));
    let end = rest[sign..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(rest.len(), |end| end + sign);
    if end > sign { js::number(&rest[..end]) } else { None }
}
/// In quotes, and on one line.
pub fn quoted(text: &str) -> String {
    let plain = text.replace(['"', '\\', '\r', '\n'], " ");
    ["\"", &plain, "\""].concat()
}
/// `"name" { "key" "value" … inner }`. Of two keys that are the same the first counts, so `inner` cannot change these.
pub fn block(name: &str, keys: &Keys, inner: &str) -> String {
    let mut out = [&quoted(name), " { "].concat();
    for (key, value) in keys {
        out.extend([&quoted(key), " ", &quoted(value), " "]);
    }
    out.push_str(inner);
    out.push_str(" }\n");
    out
}

/// A command's word, and what follows it up to the next space.
pub fn verb(command: &str) -> (&str, &str) {
    let mut parts = command.split(' ');
    (parts.next().unwrap_or_default(), parts.next().unwrap_or_default())
}
/// A place in a list, as a command names it. What is no such number is none.
pub fn index(raw: &str) -> Option<usize> {
    js::number(raw).filter(|n| (0.0..1e9).contains(n) && n.fract() == 0.0).map(|n| n as usize)
}

/// What the code of a screen sets, by file and panel.
#[derive(Clone, Default)]
pub struct Fill {
    pub gate: HashMap<String, bool>,
    /// By a panel's name, or by its path below the file's first block where a name is there again (`Row1/PriceLabel`).
    pub set: HashMap<String, Props>,
    pub embeds: HashMap<String, Vec<Embed>>,
    pub vars: Named<String>,
    /// How full a bar is, to 1.
    pub progress: HashMap<String, f64>,
    /// The `if_…` blocks that hold.
    pub conditions: Vec<String>,
}

pub fn at(file: &str, name: &str) -> String {
    [file, "#", &name.to_lowercase()].concat()
}

impl Fill {
    pub fn show(&mut self, file: &str, name: &str, on: bool) {
        self.gate.insert(at(file, name), on);
    }
    pub fn hide(&mut self, file: &str, names: &[&str]) {
        for name in names {
            self.show(file, name, false);
        }
    }
    pub fn set(&mut self, file: &str, name: &str, keys: &Keys) {
        self.set.insert(at(file, name), props(keys));
    }
    pub fn var(&mut self, name: &str, value: impl Into<String>) {
        self.vars.set(name, value.into());
    }
    pub fn embed(&mut self, file: &str, name: &str, all: Vec<Embed>) {
        self.embeds.insert(at(file, name), all);
    }
}

pub fn embed(file: &str) -> Embed {
    Embed { file: file.to_owned(), ..Embed::default() }
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_a_file() {
        assert_eq!([mid(-3.5), mid(0.0), mid(12.0), mid(-5.6e-14)], ["c-3.5", "c+0", "c+12", "c0"]);
        let read = [Some("c-238"), Some("C+12.5x"), Some("c"), Some("12"), None].map(from_mid);
        assert_eq!(read, [Some(-238.0), Some(12.5), None, None, None]);
        assert_eq!(["3", "", "-1", "1.5", "x", "1e99"].map(index), [Some(3), Some(0), None, None, None, None]);
    }

    #[test]
    fn words_come_from_the_language_or_the_call() {
        let strings: Tokens = [("tf_a".to_owned(), "%s2 then %s1".to_owned())].into();
        assert_eq!(words(&strings, "TF_A", "", &["1", "2"]), "2 then 1");
        assert_eq!(words(&strings, "TF_B", "(%s1)", &["x"]), "(x)");
    }
}
