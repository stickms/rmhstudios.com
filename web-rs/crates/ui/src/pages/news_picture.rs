//! A story's picture is the outlet's own, linked and not copied (`lib/news-wire/parse.ts`). What a feed names is often
//! the original, thousands of pixels wide, and most outlets' image servers make it any size on request: the browser is
//! told those addresses and takes the one that fits. An outlet that does not, or that signs its addresses (The
//! Guardian), keeps the one address it gave.

use leptos::prelude::*;

const WIDTHS: [u32; 4] = [320, 480, 800, 1200];

/// The outlet's own address for the picture at `width`, or None for an outlet that has none.
fn at(src: &str, width: u32) -> Option<String> {
    let rest = src.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    // The first run of digits after `before`, replaced; what follows it.
    let number = |before: &str, value: u32| {
        let start = src.find(before)? + before.len();
        let end = start + src[start..].find(|c: char| !c.is_ascii_digit()).unwrap_or(src.len() - start);
        (end > start).then(|| (format!("{}{value}", &src[..start]), &src[start..end], &src[end..]))
    };
    // Width and height as `{before}{w}{between}{h}`, the height in proportion.
    let both = |before: &str, between: &str| {
        let (head, old, tail) = number(before, width)?;
        let tail = tail.strip_prefix(between)?;
        let end = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
        let (w, h): (u32, u32) = (old.parse().ok()?, tail[..end].parse().ok()?);
        (w > 0).then(|| format!("{head}{between}{}{}", (width * h).div_ceil(w), &tail[end..]))
    };
    let more = |query: &str| Some(format!("{src}{}{query}", if src.contains('?') { '&' } else { '?' }));
    match host {
        // Its widths are a fixed list that ends at 976 for a feed's pictures.
        "ichef.bbci.co.uk" => {
            let kind = if path.starts_with("ace/standard/") { "/ace/standard/" } else { "/news/" };
            number(kind, width.min(976)).map(|(head, _, tail)| head + tail)
        }
        "assetsio.gnwcdn.com" => number("width=", width).map(|(head, _, tail)| head + tail),
        "media.wired.com" => {
            src.contains("/master/pass/").then(|| src.replace("/master/pass/", &format!("/master/w_{width},c_limit/")))
        }
        "images.theconversation.com" => both("&w=", "&h="),
        "www.aljazeera.com" => both("?resize=", "%2C").or_else(|| both("?resize=", ",")),
        "npr.brightspotcdn.com" => both("/resize/", "x"),
        "platform.theverge.com" | "variety.com" | "techcrunch.com" => more(&format!("w={width}")),
        "wp.technologyreview.com" => {
            number("?w=", width).map(|(head, _, tail)| head + tail).or_else(|| more(&format!("w={width}")))
        }
        _ if host.ends_with(".espncdn.com") && path.starts_with("combiner/") => {
            more(&format!("w={width}&h={}", width * 9 / 16))
        }
        _ => None,
    }
}

fn srcset(src: &str) -> Option<String> {
    let set: Option<Vec<_>> = WIDTHS.iter().map(|&width| Some(format!("{} {width}w", at(src, width)?))).collect();
    set.map(|set| set.join(", "))
}

/// The picture. `sizes` is how wide it stands in the page; one that is not `eager` is asked for when its box is near and
/// known, and takes that box's width where the browser can. What holds its place is the box (`.np-pic`, `.np-shot`).
pub(super) fn picture(src: String, alt: String, sizes: &str, eager: bool) -> impl IntoView + use<> {
    let set = srcset(&src);
    let sizes = set.is_some().then(|| if eager { sizes.to_owned() } else { format!("auto, {sizes}") });
    view! {
        <img
            loading=if eager { "eager" } else { "lazy" }
            fetchpriority=eager.then_some("high")
            decoding="async"
            referrerpolicy="no-referrer"
            alt=alt
            sizes=sizes
            srcset=set
            src=src
        />
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outlet_is_asked_for_the_picture_at_the_size_it_is_shown() {
        for (src, small) in [
            (
                "https://ichef.bbci.co.uk/ace/standard/976/cpsprodpb/a.jpg",
                "https://ichef.bbci.co.uk/ace/standard/320/cpsprodpb/a.jpg",
            ),
            ("https://ichef.bbci.co.uk/news/976/cpsprodpb/a.jpg", "https://ichef.bbci.co.uk/news/320/cpsprodpb/a.jpg"),
            (
                "https://assetsio.gnwcdn.com/a.jpg?width=690&quality=85",
                "https://assetsio.gnwcdn.com/a.jpg?width=320&quality=85",
            ),
            (
                "https://media.wired.com/photos/1/master/pass/a.png",
                "https://media.wired.com/photos/1/master/w_320,c_limit/a.png",
            ),
            (
                "https://images.theconversation.com/f.jpg?q=45&w=1050&h=700&fit=crop",
                "https://images.theconversation.com/f.jpg?q=45&w=320&h=214&fit=crop",
            ),
            (
                "https://www.aljazeera.com/a.jpg?resize=1920%2C1440&quality=80",
                "https://www.aljazeera.com/a.jpg?resize=320%2C240&quality=80",
            ),
            (
                "https://npr.brightspotcdn.com/crop/8256x5504+0+0/resize/8256x5504!/q/85/?url=x",
                "https://npr.brightspotcdn.com/crop/8256x5504+0+0/resize/320x214!/q/85/?url=x",
            ),
            (
                "https://platform.theverge.com/a.jpg?quality=90&crop=0,0,100,100",
                "https://platform.theverge.com/a.jpg?quality=90&crop=0,0,100,100&w=320",
            ),
            ("https://variety.com/a.jpg", "https://variety.com/a.jpg?w=320"),
            ("https://wp.technologyreview.com/a.jpg?w=840", "https://wp.technologyreview.com/a.jpg?w=320"),
            (
                "https://a4.espncdn.com/combiner/i?img=%2Fa.jpg",
                "https://a4.espncdn.com/combiner/i?img=%2Fa.jpg&w=320&h=180",
            ),
        ] {
            assert_eq!(at(src, 320).as_deref(), Some(small));
        }
        assert!(srcset("https://ichef.bbci.co.uk/ace/standard/976/a.jpg").unwrap().ends_with("/976/a.jpg 1200w"));
    }

    #[test]
    fn an_address_it_does_not_know_is_left_alone() {
        for src in [
            "https://i.guim.co.uk/a.jpg?width=700&s=signed",
            "https://www.engadget.com/a.jpg",
            "https://www.aljazeera.com/a.jpg",
            "https://ichef.bbci.co.uk/images/a.jpg",
            "/og.png",
        ] {
            assert_eq!(srcset(src), None);
        }
    }
}
