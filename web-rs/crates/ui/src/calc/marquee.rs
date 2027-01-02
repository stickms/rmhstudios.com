//! The changeable letters on the games marquee: a name split over the board's rails, each letter on a tile of its own,
//! hung a little unevenly. The server draws the first name with this and the browser every one after it.

use super::html::esc;

/// Up to this many characters a name takes one rail, in bigger letters.
const ONE_RAIL: usize = 11;

/// A name over one or two rails, broken between words so that the longer rail is as short as can be.
pub fn rails(name: &str) -> Vec<String> {
    let words: Vec<&str> = name.split_whitespace().collect();
    let whole = words.join(" ");
    if whole.chars().count() <= ONE_RAIL || words.len() < 2 {
        return vec![whole];
    }
    let longest = |at: usize| words[..at].join(" ").chars().count().max(words[at..].join(" ").chars().count());
    let at = (1..words.len()).min_by_key(|&at| longest(at)).unwrap_or(1);
    vec![words[..at].join(" "), words[at..].join(" ")]
}

/// The stage's picture: a title's key art, from the stem its variants share and their widths.
pub fn key_art(stem: &str, widths: &str) -> String {
    if stem.is_empty() {
        return String::new();
    }
    let set = |format: &str| {
        let one = |width: &str| [stem, "-", width, ".", format, " ", width, "w"].concat();
        esc(&widths.split(',').map(one).collect::<Vec<_>>().join(", "))
    };
    // A wide picture cropped to a tall stage is drawn wider than the screen.
    // On a phone of three pixels to the point, two are all an eye tells apart.
    let sizes = "(max-width: 767px) and (min-resolution: 3dppx) 100vw, (max-width: 767px) 150vw, 912px";
    [
        r#"<picture><source type="image/avif" srcset=""#,
        &set("avif"),
        r#"" sizes=""#,
        sizes,
        r#""><img alt="" decoding="async" fetchpriority="high" sizes=""#,
        sizes,
        r#"" srcset=""#,
        &set("webp"),
        r#""></picture>"#,
    ]
    .concat()
}

/// How one tile hangs: its lean in tenths of a degree and its drop in tenths of a pixel. The same letter in the same
/// place always hangs the same way.
fn hang(letter: char, place: usize) -> (i32, i32) {
    let mixed = (letter as u32).wrapping_mul(31).wrapping_add(place as u32).wrapping_mul(2_654_435_761) >> 8;
    ((mixed % 37) as i32 - 18, (mixed / 37 % 31) as i32 - 15)
}

/// The board's letters. `--n` is the longest rail, which sizes them, and `--i` each tile's turn to be slid on.
pub fn letters(name: &str) -> String {
    let rails = rails(name);
    let longest = rails.iter().map(|rail| rail.chars().count()).max().unwrap_or(1).max(8);
    let total = rails.iter().map(|rail| rail.chars().filter(|c| !c.is_whitespace()).count()).sum::<usize>().max(1);
    let mut place = 0;
    let mut out = [
        r#"<span class="mq-set" style="--n:"#,
        &longest.to_string(),
        ";--rows:",
        &rails.len().to_string(),
        ";--all:",
        &total.to_string(),
        r#"">"#,
    ]
    .concat();
    for rail in &rails {
        out.push_str(r#"<span class="mq-rail">"#);
        for word in rail.split(' ') {
            out.push_str(r#"<span class="mq-word">"#);
            for letter in word.chars() {
                let (lean, drop) = hang(letter, place);
                let style =
                    ["--i:", &place.to_string(), ";--r:", &lean.to_string(), ";--y:", &drop.to_string()].concat();
                let mut one = [0; 4];
                out.push_str(&[r#"<span class="mq-tile" style=""#, &style, r#"">"#].concat());
                out.push_str(&esc(letter.encode_utf8(&mut one)));
                out.push_str("</span>");
                place += 1;
            }
            out.push_str("</span>");
        }
        out.push_str("</span>");
    }
    out.push_str("</span>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_broken_where_both_rails_are_shortest() {
        assert_eq!(rails("Hearthworks"), ["Hearthworks"]);
        assert_eq!(rails("House Always Wins"), ["House", "Always Wins"]);
        assert_eq!(rails("Counter-Strike: Global Offensive"), ["Counter-Strike:", "Global Offensive"]);
        assert_eq!(rails("Daily Puzzles Club"), ["Daily", "Puzzles Club"]);
        assert_eq!(rails("Extraordinarily-long"), ["Extraordinarily-long"]);
        assert_eq!(rails(""), [""]);
    }

    #[test]
    fn key_art_asks_for_every_width_in_both_formats() {
        let drawn = key_art("/a/b-1f", "160,640");
        assert!(drawn.contains("/a/b-1f-160.avif 160w, /a/b-1f-640.avif 640w"));
        assert!(drawn.contains("/a/b-1f-640.webp 640w"));
        assert_eq!(key_art("", ""), "");
    }

    #[test]
    fn every_letter_has_a_tile_and_hangs_the_same_way_again() {
        let drawn = letters("A <b>");
        assert_eq!(drawn.matches(r#"class="mq-tile""#).count(), 4);
        assert!(drawn.contains("&lt;") && !drawn.contains("<b>"));
        assert_eq!(drawn, letters("A <b>"));
        assert!((0..200).all(|place| {
            let (lean, drop) = hang('e', place);
            (-18..=18).contains(&lean) && (-15..=15).contains(&drop)
        }));
    }
}
