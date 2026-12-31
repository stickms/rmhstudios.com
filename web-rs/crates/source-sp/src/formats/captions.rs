//! `formats/captions.ts`: resource/closecaption_<language>.txt, a KeyValues file of tokens and their text.

use source_formats::binary::decode_text;
use source_formats::keyvalues::{KvParseOptions, is_js_space, js_trim, parse_key_values_block};
use std::collections::HashMap;

/// Tokens in lower case, as the engine hashes them.
#[derive(Clone, Debug, Default)]
pub struct CaptionTable(HashMap<String, String>);

impl CaptionTable {
    pub fn new(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        CaptionTable(entries.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The text of a token, with its tags.
    pub fn get(&self, token: &str) -> Option<&str> {
        self.0.get(&token.to_lowercase()).map(String::as_str)
    }
}

fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) {
        let units = rest.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]]));
        let mut s: String = char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect();
        if rest.len() % 2 == 1 {
            s.push('\u{FFFD}');
        }
        // TextDecoder drops a second mark too.
        return s.strip_prefix('\u{FEFF}').map(str::to_owned).unwrap_or(s);
    }
    if bytes.starts_with(&[0xff, 0xfe]) {
        let s = decode_text(bytes);
        return s.strip_prefix('\u{FEFF}').map(str::to_owned).unwrap_or(s);
    }
    let s = String::from_utf8_lossy(bytes);
    s.strip_prefix('\u{FEFF}').unwrap_or(&s).to_owned()
}

/// UTF-16 with a mark, or UTF-8; the Tokens block.
pub fn parse_caption_file(bytes: &[u8]) -> CaptionTable {
    let options = KvParseOptions { escapes: false, evaluate: None };
    let root = parse_key_values_block(&decode(bytes), &options);
    let tokens = root.as_ref().and_then(|r| r.get("Tokens"));
    CaptionTable::new(tokens.iter().flat_map(|t| &t.children).filter_map(|c| Some((c.key.clone(), c.value.clone()?))))
}

/// The caption without its formatting tags.
pub fn strip_caption_tags(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(len) = rest[open..].find('>') else { break };
        plain.push_str(&rest[..open]);
        rest = &rest[open + len + 1..];
    }
    plain.push_str(rest);
    let mut out = String::with_capacity(plain.len());
    let mut space = false;
    for c in js_trim(&plain).chars() {
        if is_js_space(c) {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_whatever_the_encoding() {
        let text = "\"lang\" { \"Language\" \"English\" \"Tokens\" { \"Foo.Bar\" \"<clr:1,2,3>Hello   <I>there\" } }";
        let mut le = vec![0xff, 0xfe];
        le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let mut be = vec![0xfe, 0xff];
        be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        for bytes in [text.as_bytes(), &le, &be] {
            let t = parse_caption_file(bytes);
            assert_eq!(t.len(), 1);
            assert_eq!(strip_caption_tags(t.get("foo.BAR").unwrap()), "Hello there");
        }
    }
}
