//! `lib/og/shared.server.ts`: the card palette (the Day edition), the scale, and member text as a card draws it.

pub const CANVAS: &str = "#efeeea";
pub const SURFACE: &str = "#ffffff";
pub const INK: &str = "#0f1012";
pub const MUTED: &str = "#5b5e64";
pub const DIM: &str = MUTED;
pub const ACCENT: &str = "#b33507";
pub const ACCENT_FG: &str = "#ffffff";
pub const HAIRLINE: &str = "#d9d6cf";
pub const EDGE: &str = "#7d8088";
pub const WELL: &str = "#e6e4df";
pub const SUCCESS: &str = "#136b32";
pub const DANGER: &str = "#c40016";

/// Everything geometric on a card is a site token times this.
pub const SCALE: f64 = 2.0;
pub const RADIUS_POOL: f64 = 28.0 * SCALE;
pub const RADIUS_CARD: f64 = 20.0 * SCALE;
pub const RADIUS: f64 = 10.0 * SCALE;
pub const RADIUS_PILL: f64 = 999.0;
pub const HAIRLINE_W: f64 = 1.0 * SCALE;

/// Runs of two or more white space characters become one space.
pub fn card_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run: Vec<char> = Vec::new();
    let flush = |run: &mut Vec<char>, out: &mut String| {
        if run.len() == 1 {
            out.push(run[0]);
        } else if !run.is_empty() {
            out.push(' ');
        }
        run.clear();
    };
    for c in text.chars() {
        if site_api::js::is_space(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// At most `n` characters, ending in an ellipsis when cut, never inside an emoji's sequence or a mark and its letter.
pub fn truncate(text: &str, n: usize) -> String {
    let text = site_api::js::trim(text);
    if site_api::js::len(text) <= n {
        return text.to_owned();
    }
    let parts = graphemes(text);
    if parts.len() <= n {
        return text.to_owned();
    }
    let kept: String = parts[..n.saturating_sub(1)].concat();
    format!("{}…", kept.trim_end_matches(site_api::js::is_space))
}

/// Near enough to `Intl.Segmenter`'s graphemes: marks, joiners, selectors, skin tones and flags stay with what they
/// belong to.
fn graphemes(text: &str) -> Vec<&str> {
    let extends = |c: char| {
        matches!(u32::from(c),
            0x0300..=0x036f | 0x0483..=0x0489 | 0x0591..=0x05c7 | 0x0610..=0x061a | 0x064b..=0x065f | 0x0670
            | 0x06d6..=0x06ed | 0x0900..=0x0903 | 0x093a..=0x094f | 0x0951..=0x0957 | 0x0962..=0x0963
            | 0x0981..=0x0983 | 0x09bc..=0x09d7 | 0x0e31 | 0x0e34..=0x0e3a | 0x0e47..=0x0e4e | 0x200c..=0x200d
            | 0x20d0..=0x20ff | 0x302a..=0x302f | 0x3099..=0x309a | 0xfe00..=0xfe0f | 0xfe20..=0xfe2f
            | 0x1f3fb..=0x1f3ff | 0xe0020..=0xe007f)
    };
    let flag = |c: char| (0x1f1e6..=0x1f1ff).contains(&u32::from(c));
    let mut starts = Vec::new();
    let (mut joined, mut flags) = (false, 0usize);
    for (at, c) in text.char_indices() {
        let pair = flag(c) && flags % 2 == 1;
        if at == 0 || !(extends(c) || joined || pair) {
            starts.push(at);
        }
        // A virama joins the consonant after it, as ICU's Indic rule has it.
        joined = matches!(c, '\u{200d}' | '\u{094d}' | '\u{09cd}');
        flags = if flag(c) { flags + 1 } else { 0 };
    }
    starts.push(text.len());
    starts.windows(2).map(|at| &text[at[0]..at[1]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_between_letters() {
        assert_eq!(card_text("a  \n b c"), "a b c");
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("👨‍👩‍👧 family", 3), "👨‍👩‍👧…");
        assert_eq!(truncate("🇺🇸🇫🇷🇯🇵", 2), "🇺🇸…");
    }
}
