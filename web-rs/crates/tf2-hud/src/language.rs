//! The game's words: `#Token` and what it says, from `resource/tf_<language>.txt`. Such a file is KeyValues, most often
//! in UTF-16. All files of a language lie over each other, and the chosen language over English: what one lacks, the
//! one below it has.

use std::collections::HashMap;
use std::rc::Rc;

use kit::data::{List, Text};
use kit::table;

use crate::cond::PC;
use crate::kv::{Doc, Node};
use crate::tables::Language;

/// By the token in small letters, without the `#`.
pub type Tokens = HashMap<String, String>;

pub const ENGLISH: &str = "english";
/// All that the game has.
pub static LANGUAGES: List<Language> = table!("languages");

/// The game's files of a language, the last over the others: names of keys, the options, and all else.
pub fn game_files(language: &str) -> [String; 3] {
    ["valve", "gameui", "tf"].map(|kind| format!("resource/{kind}_{language}.txt"))
}

pub fn language_file(language: &str) -> String {
    let [.., file] = game_files(language);
    file
}

fn decode(bytes: &[u8]) -> String {
    let wide = |of: fn([u8; 2]) -> u16| {
        let (pairs, odd) = bytes[2..].as_chunks::<2>();
        let units: Vec<_> = pairs.iter().map(|pair| of(*pair)).collect();
        let mut text = String::from_utf16_lossy(&units);
        // Half a letter at the end is a sign for something lost, and one with the half pair before it.
        let half_pair = units.last().is_some_and(|unit| (0xd800..0xdc00).contains(unit));
        if !odd.is_empty() && !half_pair {
            text.push(char::REPLACEMENT_CHARACTER);
        }
        text
    };
    let text = match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).into_owned(),
    };
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let next = if c == '\\' { chars.peek().copied() } else { None };
        out.push(match next {
            Some('n') => '\n',
            Some('t') => '\t',
            Some(c @ ('"' | '\\')) => c,
            _ => {
                out.push(c);
                continue;
            }
        });
        chars.next();
    }
    out
}

/// A language file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    /// What it says it is, in small letters. The file's name may say something else.
    pub language: Option<String>,
    pub tokens: Tokens,
}

impl Words {
    /// It is megabytes: keep it as long as the file is the same.
    pub fn read(bytes: &[u8]) -> Self {
        let doc = Doc::read(decode(bytes));
        let mut out = Self::default();
        for entry in doc.block().into_iter().flat_map(Node::children) {
            match (entry.key().to_lowercase().as_str(), entry.value()) {
                ("language", Some(value)) => out.language = Some(value.to_lowercase()),
                ("tokens", None) => {
                    for token in entry.live(PC) {
                        let Some(value) = token.value() else { continue };
                        let key = token.key().to_lowercase();
                        let key = key.strip_prefix('#').map(str::to_owned).unwrap_or(key);
                        out.tokens.insert(key, unescape(value));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// The game's language for one of the site (`pt-BR`, `zh-TW`), or None when the game has it not.
pub fn of_site(locale: &str) -> Option<&'static str> {
    const LANGUAGES: &str = "en:english zh:schinese es:spanish fr:french pt:brazilian ru:russian de:german \
        ja:japanese ko:koreana it:italian vi:vietnamese tr:turkish pl:polish nl:dutch cs:czech el:greek ro:romanian \
        sv:swedish th:thai uk:ukrainian hu:hungarian da:danish fi:finnish nb:norwegian no:norwegian bg:bulgarian";
    let tag = locale.to_lowercase().replacen('_', "-", 1);
    let mut parts = tag.split('-');
    match (parts.next().unwrap_or_default(), parts.next().unwrap_or_default()) {
        ("zh", "tw" | "hk" | "hant") => Some("tchinese"),
        ("pt", "pt") => Some("portuguese"),
        ("es", region) if !matches!(region, "" | "es") => Some("latam"),
        (language, _) => LANGUAGES
            .split(' ')
            .filter_map(|pair| pair.split_once(':'))
            .find(|(site, _)| *site == language)
            .map(|p| p.1),
    }
}

/// The language to read in: the site's when `has` has its file, or English.
pub fn for_site(locale: &str, has: impl Fn(&str) -> bool) -> &'static str {
    of_site(locale).filter(|id| has(&language_file(id))).unwrap_or(ENGLISH)
}

/// A HUD's own files for a language, `resource/<anything>_<language>.txt`, those in English first.
pub fn hud_files<'a>(paths: impl IntoIterator<Item = &'a str>, language: &str) -> Vec<&'a str> {
    let mut out: Vec<_> = paths
        .into_iter()
        .filter_map(|path| {
            let lower = path.to_ascii_lowercase();
            let name = lower.strip_prefix("resource/")?.strip_suffix(".txt")?;
            let (before, of) = name.rsplit_once('_')?;
            let is_one = !before.is_empty()
                && !name.contains('/')
                && !of.is_empty()
                && of.bytes().all(|b| b.is_ascii_lowercase())
                && (of == ENGLISH || of == language);
            is_one.then_some((of != ENGLISH, path))
        })
        .collect();
    kit::js::sort_by(&mut out, Ord::cmp);
    out.into_iter().map(|(_, path)| path).collect()
}

/// What each token says: the HUD's own files over the game's, and in both the language over English. `fallback` is for
/// what none of them has. The readers give a file as [`Words::read`] read it, and None for one that is not there.
pub fn tokens<'a>(
    language: &str,
    game: impl Fn(&str) -> Option<Rc<Words>>,
    hud: impl Fn(&str) -> Option<Rc<Words>>,
    hud_paths: impl IntoIterator<Item = &'a str>,
    fallback: Tokens,
) -> Tokens {
    let mut out = fallback;
    let mut add = |words: Option<Rc<Words>>| {
        for (token, says) in words.iter().flat_map(|words| &words.tokens) {
            out.insert(token.clone(), says.clone());
        }
    };
    game_files(ENGLISH).iter().for_each(|path| add(game(path)));
    if language != ENGLISH {
        game_files(language).iter().for_each(|path| add(game(path)));
    }
    hud_files(hud_paths, language).into_iter().for_each(|path| add(hud(path)));
    out
}
