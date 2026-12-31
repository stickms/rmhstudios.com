//! Animation scripts: named events, each a list of commands that begin so many seconds after it.
//!
//! ```text
//! event HudHealthBonusPulse
//! {
//!     Animate PlayerStatusHealthBonusImage Alpha "255" Linear 0.0 0.2
//!     RunEvent HudHealthBonusPulseLoop 0.4
//! }
//! ```
//!
//! They look like KeyValues and are not. Commands that nothing here runs (`FireCommand`, `PlaySound`) and ones that
//! nobody knows are passed over: HUDs have both.

use std::collections::BTreeMap;

use crate::anim::{Curve, Kind};
use crate::js::parse_float;
use crate::scene::Read;

/// The file that names the scripts, in the order the game loads them.
pub const MANIFEST: &str = "scripts/hudanimations_manifest.txt";
/// Each is read whole, so a manifest that names one file ten thousand times must not have its way.
const MOST_FILES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Animate { panel: String, variable: String, target: String, curve: Curve, duration: f64 },
    Run(String),
    Stop(String),
    StopAnimation { panel: String, variable: String },
    StopPanel(String),
    Show { panel: String, on: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// In seconds after the event.
    pub start: f64,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    /// In the order they came. One that is defined again is in the place of the first.
    events: Vec<Event>,
    /// By name in small letters.
    places: BTreeMap<String, usize>,
}

struct Token<'a> {
    /// In quotes it is a word whatever it says, and never a bracket or a command.
    quoted: bool,
    text: &'a str,
}

impl Token<'_> {
    fn is(&self, text: &str) -> bool {
        !self.quoted && self.text.eq_ignore_ascii_case(text)
    }
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut push = |quoted, text| out.push(Token { quoted, text });
    loop {
        rest = rest.trim_start_matches(is_space);
        let after = |end: Option<usize>| end.map_or("", |end| &rest[end + 1..]);
        rest = match rest.bytes().next() {
            None => return out,
            Some(b'/') if rest.starts_with("//") => after(rest.find('\n')),
            Some(b'"') => {
                let inside = &rest[1..];
                let end = inside.find('"');
                push(true, &inside[..end.unwrap_or(inside.len())]);
                after(end.map(|end| end + 1))
            }
            Some(b'{' | b'}') => {
                push(false, &rest[..1]);
                &rest[1..]
            }
            // For a platform, `[$X360]`. All of them are read as if they were for this one.
            Some(b'[') => after(rest.find(']')),
            Some(_) => {
                let end = rest.find(|c| is_space(c) || matches!(c, '{' | '}' | '"')).unwrap_or(rest.len());
                push(false, &rest[..end]);
                &rest[end..]
            }
        };
    }
}

/// Reads what follows a command, and gives how many tokens that is.
fn step(command: &Token, args: &[Token], steps: &mut Vec<Step>) -> usize {
    let text = |at: usize| args.get(at).map_or("", |token| token.text);
    let own = |at: usize| text(at).to_owned();
    let num = |at: usize| parse_float(text(at)).unwrap_or(0.0);
    let mut push = |start, act| steps.push(Step { start: num(start), act });
    let word = if command.quoted { String::new() } else { command.text.to_ascii_lowercase() };
    match word.as_str() {
        "animate" => {
            let Some(kind) = Kind::named(text(3)) else { return 1 };
            let (param, at) = if kind.has_param() { (num(4), 5) } else { (0.0, 4) };
            let curve = Curve { kind, param };
            let act = Act::Animate { panel: own(0), variable: own(1), target: own(2), curve, duration: num(at + 1) };
            push(at, act);
            at + 2
        }
        "runevent" => {
            push(1, Act::Run(own(0)));
            2
        }
        // The panel before the event only says where the game looks for it.
        "runeventchild" => {
            push(2, Act::Run(own(1)));
            3
        }
        "stopevent" => {
            push(1, Act::Stop(own(0)));
            2
        }
        "stopanimation" => {
            push(2, Act::StopAnimation { panel: own(0), variable: own(1) });
            3
        }
        "stoppanelanimations" => {
            push(1, Act::StopPanel(own(0)));
            2
        }
        "setvisible" => {
            push(2, Act::Show { panel: own(0), on: num(1) != 0.0 });
            3
        }
        // Known, and nothing to see.
        "firecommand" | "playsound" => 2,
        "setinputenabled" => 3,
        "setfont" | "settexture" | "setstring" => 4,
        _ => 0,
    }
}

impl Script {
    pub fn read(text: &str) -> Self {
        let mut out = Self::default();
        let tokens = tokens(text);
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            if !token.is("event") {
                at += 1;
                continue;
            }
            let name = tokens.get(at + 1).map_or("", |token| token.text);
            at += 2;
            if !tokens.get(at).is_some_and(|token| token.is("{")) {
                continue;
            }
            at += 1;
            let mut steps = Vec::new();
            while let Some(token) = tokens.get(at).filter(|token| !token.is("}")) {
                at += 1;
                at += step(token, tokens.get(at..).unwrap_or_default(), &mut steps);
            }
            at += 1;
            out.put(Event { name: name.to_owned(), steps });
        }
        out
    }

    /// The scripts of a HUD as one, or None when it has none of those its manifest names.
    pub fn of(read: Read) -> Option<Self> {
        let files = manifest_files(&read(MANIFEST)?);
        let mut out = None::<Self>;
        for text in files.iter().filter_map(|file| read(file)) {
            let script = Self::read(&text);
            match &mut out {
                Some(out) => script.events.into_iter().for_each(|event| out.put(event)),
                None => out = Some(script),
            }
        }
        out
    }

    fn put(&mut self, event: Event) {
        let next = self.events.len();
        let at = *self.places.entry(event.name.to_lowercase()).or_insert(next);
        match self.events.get_mut(at) {
            Some(had) => *had = event,
            None => self.events.push(event),
        }
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }
    /// Which of the events has that name. The game does not mind capitals.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.places.get(&name.to_lowercase()).copied()
    }
}

/// The files a manifest names.
pub fn manifest_files(text: &str) -> Vec<String> {
    const KEY: &str = "\"file\"";
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('"').filter(|_| out.len() < MOST_FILES) {
        rest = &rest[at..];
        let named = rest.get(..KEY.len()).filter(|key| key.eq_ignore_ascii_case(KEY)).and_then(|key| {
            let inside = rest[key.len()..].strip_prefix(is_space)?.trim_start_matches(is_space).strip_prefix('"')?;
            inside.split_once('"').filter(|(name, _)| !name.is_empty())
        });
        rest = match named {
            Some((name, after)) => {
                out.push(name.replace('\\', "/"));
                after
            }
            None => &rest[1..],
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_ends_too_early_or_is_no_script() {
        let script = Script::read("event A { Wibble 1 2 \"animate\" Animate X Alpha \"1\" Linear 0 1 } event");
        assert_eq!((script.events().len(), script.events()[0].steps.len()), (1, 1));
        let script = Script::read("event B { RunEvent");
        assert_eq!(script.events()[0].steps, [Step { start: 0.0, act: Act::Run(String::new()) }]);
        // Spaces that are not of the common four end a word, and are passed over.
        assert_eq!(Script::read("event\u{c}C\u{a0}{ StopEvent A 1 }").find("c"), Some(0));
        assert_eq!(Script::read(&"event a { [ \"".repeat(1000)).events().len(), 1);
    }

    #[test]
    fn what_a_manifest_names() {
        let named = manifest_files(
            "m { \"FILE\"\t\"a\\b.txt\" \"file\"\"no\" \"file\" \"\" file \"x\" \"file\" \"c\" \"file\" \"",
        );
        assert_eq!(named, ["a/b.txt", "c"]);
        assert_eq!(manifest_files(&"\"file\" \"a\"".repeat(1000)).len(), MOST_FILES);
    }

    #[test]
    fn a_later_script_goes_before_an_earlier_one() {
        let read = |file: &str| match file {
            MANIFEST => Some("\"file\" \"a\" \"file\" \"gone\" \"file\" \"b\"".into()),
            "a" => Some("event One { RunEvent Two 0 } event Two { }".into()),
            "b" => Some("event ONE { }".into()),
            _ => None,
        };
        let script = Script::of(&read).unwrap();
        let events: Vec<_> = script.events().iter().map(|event| (event.name.as_str(), event.steps.len())).collect();
        assert_eq!(events, [("ONE", 0), ("Two", 0)]);
        assert_eq!(Script::of(&|file| (file == MANIFEST).then_some("\"file\" \"a\"".into())), None);
    }
}
