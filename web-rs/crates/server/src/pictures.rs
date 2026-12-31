//! Smaller pictures for a reader saving data (`hooks/useDataSaver.ts`, `capWidths` in `OptimizedImage.tsx`): each
//! `srcset` of a drawn page stops at about one picture pixel for each CSS pixel of its slot, so a sharp screen asks for
//! a half or a third of the bytes. It is done to the finished markup, so no page has to know.

/// The widest the marquee's stage is drawn (`calc/marquee.rs`), for the widths the browser draws it from later.
const STAGE: u32 = 912;
/// A slot that names no size.
const UNSIZED: u32 = 800;

pub fn smaller(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (tag, after) = rest.split_at(end_of_tag(rest));
        out.push_str(&capped(tag));
        rest = after;
    }
    out.push_str(rest);
    out
}

/// How long the tag at the start of `html` is: up to its `>`, one inside a quoted value aside.
fn end_of_tag(html: &str) -> usize {
    let picture = html.starts_with("<img") || html.starts_with("<source");
    if !picture && !html.split('>').next().is_some_and(|tag| tag.contains("data-widths=\"")) {
        return 1;
    }
    let mut quoted = false;
    for (at, byte) in html.bytes().enumerate() {
        match byte {
            b'"' => quoted = !quoted,
            b'>' if !quoted => return at + 1,
            _ => {}
        }
    }
    html.len()
}

/// Where the value of `name` is in `tag`.
fn value(tag: &str, name: &str) -> Option<(usize, usize)> {
    let opening = [" ", name, "=\""].concat();
    let start = tag.find(&opening)? + opening.len();
    Some((start, start + tag[start..].find('"')?))
}

/// The last length in pixels `sizes` names: the slot on a wide window.
fn slot(tag: &str) -> u32 {
    let of = |name| value(tag, name).map(|(start, end)| &tag[start..end]);
    let sized = of("sizes").and_then(|sizes| sizes.rsplit([',', ' ']).find_map(|word| word.strip_suffix("px")));
    sized.or_else(|| of("width")).and_then(|length| length.parse().ok()).unwrap_or(UNSIZED)
}

/// The widths up to the first that fills `slot`.
fn enough(widths: &[u32], slot: u32) -> u32 {
    widths.iter().copied().filter(|width| *width >= slot).min().unwrap_or(u32::MAX)
}

fn capped(tag: &str) -> String {
    let mut tag = tag.to_owned();
    if let Some((start, end)) = value(&tag, "srcset") {
        let width = |candidate: &str| -> Option<u32> { candidate.rsplit_once(' ')?.1.strip_suffix('w')?.parse().ok() };
        let candidates: Vec<&str> = tag[start..end].split(", ").collect();
        let widths: Vec<u32> = candidates.iter().filter_map(|candidate| width(candidate)).collect();
        let most = enough(&widths, slot(&tag));
        let kept: Vec<&str> =
            candidates.into_iter().filter(|candidate| width(candidate).is_none_or(|width| width <= most)).collect();
        let kept = kept.join(", ");
        tag.replace_range(start..end, &kept);
    }
    if let Some((start, end)) = value(&tag, "data-widths") {
        let widths: Vec<u32> = tag[start..end].split(',').filter_map(|width| width.parse().ok()).collect();
        let most = enough(&widths, STAGE);
        let kept: Vec<String> = widths.iter().filter(|width| **width <= most).map(u32::to_string).collect();
        if !kept.is_empty() {
            tag.replace_range(start..end, &kept.join(","));
        }
    }
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_stops_at_the_slot() {
        let tag = r#"<img src="a" srcset="a?w=160 160w, a?w=320 320w, a?w=640 640w" sizes="(max-width: 34rem) 50vw, 272px" alt="a > b">"#;
        assert_eq!(
            smaller(tag),
            r#"<img src="a" srcset="a?w=160 160w, a?w=320 320w" sizes="(max-width: 34rem) 50vw, 272px" alt="a > b">"#
        );
    }

    #[test]
    fn the_width_stands_in_and_other_markup_is_left() {
        assert_eq!(
            smaller(r#"<p>1 < 2</p><img width="72" srcset="a 160w, b 320w">"#),
            r#"<p>1 < 2</p><img width="72" srcset="a 160w">"#
        );
        assert_eq!(smaller(r#"<li data-widths="640,960,1600">x</li>"#), r#"<li data-widths="640,960">x</li>"#);
    }
}
