//! The picture drawn for an emoji (`lib/og/fallback-glyphs.server.ts`): the Twemoji SVG of the sequence. Every failure
//! answers nothing, and the card is still drawn.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use crate::Env;
use crate::html::data_uri;

const BASE: &str = "https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.3/assets/svg/";
const MOST_KEPT: usize = 512;

static KEPT: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

/// The emoji sequences in a card's text. A character is one when it is shown as a picture without being asked
/// (`Emoji_Presentation`, near enough), or is followed by U+FE0F.
pub fn sequences(html: &str) -> Vec<String> {
    let picture = |c: char| matches!(u32::from(c), 0x1f000..=0x1faff | 0x231a..=0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd..=0x25fe | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab | 0x26bd..=0x26be | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55);
    let flag = |c: char| (0x1f1e6..=0x1f1ff).contains(&u32::from(c));
    let extends = |c: char| matches!(u32::from(c), 0xfe0f | 0x1f3fb..=0x1f3ff | 0x20e3 | 0xe0020..=0xe007f);
    let mut found: Vec<String> = Vec::new();
    let mut chars = html.chars().peekable();
    while let Some(first) = chars.next() {
        let asked = chars.peek() == Some(&'\u{fe0f}') && u32::from(first) >= 0xa9;
        if !(picture(first) || asked) {
            continue;
        }
        let mut sequence = String::from(first);
        if flag(first) && chars.peek().copied().is_some_and(flag) {
            sequence.extend(chars.next());
        }
        loop {
            if chars.peek().copied().is_some_and(extends) {
                sequence.extend(chars.next());
            } else if chars.peek() == Some(&'\u{200d}') {
                sequence.extend(chars.next());
                sequence.extend(chars.next());
            } else {
                break;
            }
        }
        if sequence.len() <= 100 && !found.contains(&sequence) {
            found.push(sequence);
        }
    }
    found
}

/// Twemoji's file name: the code points in hex, without U+FE0F unless there is a joiner.
fn file_name(emoji: &str) -> String {
    let joined = emoji.contains('\u{200d}');
    let points = emoji.chars().filter(|c| joined || *c != '\u{fe0f}');
    points.map(|c| format!("{:x}", u32::from(c))).collect::<Vec<_>>().join("-")
}

/// The pictures of the emoji in `html`, as `Painter::png` takes them.
pub async fn pictures(env: &Env, html: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for emoji in sequences(html).into_iter().take(64) {
        let name = file_name(&emoji);
        let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner).get(&name).cloned();
        let src = match kept {
            Some(src) => src,
            None => {
                let Some(svg) = env.host.remote(&format!("{BASE}{name}.svg"), 64 << 10).await else { continue };
                let src = data_uri("image/svg+xml", &svg);
                let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
                if kept.len() >= MOST_KEPT {
                    kept.clear();
                }
                kept.insert(name, src.clone());
                src
            }
        };
        found.push((emoji, src));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emoji_is_taken_whole() {
        assert_eq!(sequences("a 👨‍👩‍👧 b 🇫🇷 ❤\u{fe0f} ©"), ["👨‍👩‍👧", "🇫🇷", "❤\u{fe0f}"]);
        assert_eq!(file_name("❤\u{fe0f}"), "2764");
    }
}
