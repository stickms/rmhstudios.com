//! The shared look of every link-preview card (`lib/og/chrome.server.tsx`): the field, the brand row, the white sheet
//! and the footer. Each function returns HTML.

use std::sync::LazyLock;

use crate::draw::family;
use crate::html::{data_uri, div, esc, img, span, svg_uri};
use crate::media::Picture;
use crate::theme::*;

pub const LANDSCAPE: (u32, u32) = (1200, 630);
pub const STORY: (u32, u32) = (1080, 1920);

/// The site's face, with its Cyrillic and the other scripts behind it.
pub static SANS: LazyLock<String> =
    LazyLock::new(|| format!("{}, {}, {}", family::SITE, family::SITE_CYRILLIC, family::OTHERS));
/// The mono face, for small data: the kind of page, a handle, a date, an address.
pub static MONO: LazyLock<String> = LazyLock::new(|| format!("{}, {}", family::SITE_MONO, *SANS));

const DEPTH: &str = "0 2px 4px rgba(15, 16, 18, 0.06), 0 24px 64px -24px rgba(15, 16, 18, 0.18)";
const DEPTH_PILL: &str = "0 2px 4px rgba(15, 16, 18, 0.05), 0 6px 16px -8px rgba(15, 16, 18, 0.14)";

/// `public/favicon.svg`, its view narrowed to the disc, as a `data:` address.
pub fn favicon(svg: &str) -> String {
    const DISC: &str = "12.5 12.5 125 125";
    let narrowed = match svg.split_once("viewBox=\"").and_then(|(head, tail)| Some((head, tail.split_once('"')?.1))) {
        Some((head, rest)) => format!("{head}viewBox=\"{DISC}\"{rest}"),
        None => svg.to_owned(),
    };
    data_uri("image/svg+xml", narrowed.as_bytes())
}

/// The site's mark: drawn at `size`, taking the room of `layout`.
pub fn brand_mark(mark: &str, size: f64, layout: f64) -> String {
    let overhang = ((size - layout) / 2.0).max(0.0);
    div(
        &format!(
            "display:flex;flex-shrink:0;width:{size}px;height:{size}px;margin-top:-{overhang}px;margin-bottom:-{overhang}px"
        ),
        &img(mark, size, size, ""),
    )
}

pub fn kicker(text: &str, color: &str, scale: f64) -> String {
    span(&format!("font-size:{}px;font-weight:600;color:{color}", 13.0 * SCALE * scale), text)
}

/// The kind of page: the ember, then the words in the mono face.
fn ember(text: &str, scale: f64) -> String {
    let dot = 7.0 * SCALE * scale;
    div(
        &format!("display:flex;align-items:center;gap:{}px", 7.0 * SCALE * scale),
        &(div(&format!("width:{dot}px;height:{dot}px;border-radius:{dot}px;background-color:{ACCENT}"), "")
            + &span(&format!("font-family:{};font-size:{}px;color:{MUTED}", *MONO, 11.5 * SCALE * scale), text)),
    )
}

/// Small data in the footer or under a name.
pub fn meta(text: &str, size: f64) -> String {
    span(&format!("font-family:{};font-size:{size}px;color:{DIM}", *MONO), text)
}

pub const TRACKING: &str = "-0.025em";

/// PP Neue Montreal's average advance, in em, with a margin for the end of each wrapped line.
pub const AVG_ADVANCE: f64 = 0.47;

/// The largest step at which `text` still fits `width`×`height`, else the last.
pub fn fit_text(text: &str, width: f64, height: f64, steps: &[f64], line_height: f64, advance: f64) -> f64 {
    let fits = |size: &f64| lines_of(text, width, *size, advance) * size * line_height <= height;
    steps.iter().copied().find(fits).unwrap_or(steps[steps.len() - 1])
}

/// Scripts that break between any two characters, and are about twice as wide as a Latin letter.
fn wide(c: char) -> bool {
    matches!(u32::from(c),
        0x1100..=0x11ff | 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60
        // `\p{Extended_Pictographic}`, near enough for a count of lines.
        | 0x2600..=0x27bf | 0x1f000..=0x1faff)
}

/// How many lines `text` takes at `size`, by the average advance of its letters. Infinite when a word is wider than the
/// box.
pub fn lines_of(text: &str, width: f64, size: f64, advance: f64) -> f64 {
    let room = width / (size * advance);
    let (mut lines, mut at) = (1.0, 0.0);
    for word in text.split(site_api::js::is_space) {
        let long: f64 = word
            .chars()
            .map(|c| {
                if wide(c) {
                    2.1
                } else if matches!(u32::from(c), 0x0400..=0x052f) {
                    1.25
                } else {
                    1.0
                }
            })
            .sum();
        let breaks = word.chars().any(wide);
        if long > room && !breaks {
            return f64::INFINITY;
        }
        if long > room {
            lines += ((at + long) / room).floor();
            at = (at + long) % room;
        } else if at + long > room {
            lines += 1.0;
            at = long + 1.0;
        } else {
            at += long + 1.0;
        }
    }
    lines
}

/// How far a picture stands in from the panel's edges.
const MEDIA_INSET: f64 = 8.0 * SCALE;
pub const MEDIA_RADIUS: f64 = RADIUS_CARD;

#[derive(Clone, Copy)]
pub struct PaneBox {
    /// The room for the words.
    pub width: f64,
    pub height: f64,
    /// The box a picture beside them is encoded for.
    pub media: (f64, f64),
}

pub fn pane_box(frame: Frame, pad: f64, media_share: f64, globe: bool) -> PaneBox {
    let media = if media_share > 0.0 { (frame.width * media_share).round() - MEDIA_INSET } else { 0.0 };
    let width = if media > 0.0 || !globe {
        frame.width - pad * 2.0 - if media > 0.0 { media + MEDIA_INSET } else { 0.0 }
    } else {
        frame.width - pad - PLANET * 0.98
    };
    PaneBox { width, height: frame.height - pad * 2.0, media: (media, frame.height - MEDIA_INSET * 2.0) }
}

/// The white sheet a card's words and picture sit on.
#[derive(Default)]
pub struct Pane<'a> {
    pub pad: f64,
    /// The picture, at the panel's end.
    pub media: Option<String>,
    /// The planet at the panel's end, where a picture would stand. Measure with `pane_box(…, true)`.
    pub globe: bool,
    /// As tall as what it holds: a story card's panel.
    pub hug: bool,
    /// Added to the style of the words' column.
    pub style: &'a str,
    pub children: String,
}

pub fn pane(pane: Pane<'_>) -> String {
    let Pane { pad, media, globe, hug, style, children } = pane;
    let mut inner = if globe { planet() } else { String::new() };
    inner += &div(
        &format!("display:flex;flex-direction:column;flex-grow:1;flex-basis:0;min-width:0;padding:{pad}px;{style}"),
        &children,
    );
    if let Some(media) = media {
        inner += &div(&format!("display:flex;flex-shrink:0;padding:{MEDIA_INSET}px;padding-left:0"), &media);
    }
    div(
        &format!(
            "display:flex;position:relative;flex-grow:{};border-radius:{RADIUS_POOL}px;background-color:{SURFACE};box-shadow:{DEPTH}",
            u8::from(!hug)
        ),
        &inner,
    )
}

/// How far the planet reaches in from the sheet's end.
const PLANET: f64 = 180.0 * SCALE;

/// The still lightning globe (`web-rs/crates/ui/src/shell/still.rs`, docs/design/navigation.md), drawn once: its core,
/// its limbs of light to names it has none of here, and the glass.
fn globe_picture() -> &'static str {
    static PICTURE: LazyLock<String> = LazyLock::new(crate::globe::picture);
    &PICTURE
}

fn planet() -> String {
    let height = PLANET * 2.6;
    div(
        &format!(
            "position:absolute;left:0;top:0;right:0;bottom:0;display:flex;align-items:center;justify-content:flex-end;overflow:hidden;border-radius:{RADIUS_POOL}px"
        ),
        &img(
            globe_picture(),
            PLANET,
            height,
            &format!("flex-shrink:0;margin-top:-{height}px;margin-bottom:-{height}px"),
        ),
    )
}

/// The field: the plain page under one low accent light.
fn field(width: f64, height: f64) -> String {
    let body = format!(
        "<defs><radialGradient id=\"l\" cx=\"50%\" cy=\"0%\" r=\"70%\"><stop offset=\"0\" stop-color=\"{ACCENT}\" stop-opacity=\".16\"/><stop offset=\"1\" stop-color=\"{ACCENT}\" stop-opacity=\"0\"/></radialGradient></defs><rect width=\"{width}\" height=\"{height}\" fill=\"url(#l)\"/>"
    );
    img(&svg_uri(width, height, &body), width, height, "position:absolute;left:0;top:0")
}

/// A quoted or embedded fragment of the page's own content: a well in the panel.
pub fn inset(style: &str, children: &str) -> String {
    div(
        &format!(
            "display:flex;flex-direction:column;background-color:{CANVAS};border-radius:{RADIUS}px;padding:{}px;{style}",
            18.0 * SCALE
        ),
        children,
    )
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Stat {
    pub value: String,
    pub label: String,
    /// Fill the pill with the accent. One per card, at most.
    #[serde(default)]
    pub lead: bool,
}

impl Stat {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Stat {
        Stat { value: value.into(), label: label.into(), lead: false }
    }
}

/// A row of figures, as pills. None when there are none.
pub fn stat_chips(stats: &[Stat], scale: f64) -> Option<String> {
    let chips: String = stats
        .iter()
        .filter(|stat| !stat.value.is_empty())
        .map(|stat| {
            let (fill, value, label) =
                if stat.lead { (ACCENT, ACCENT_FG, ACCENT_FG) } else { (SURFACE, INK, MUTED) };
            div(
                &format!(
                    "display:flex;align-items:baseline;gap:{}px;padding-left:{}px;padding-right:{}px;padding-top:{}px;padding-bottom:{}px;border-radius:{RADIUS_PILL}px;background-color:{fill};box-shadow:{DEPTH_PILL}",
                    5.0 * SCALE,
                    14.0 * SCALE * scale,
                    14.0 * SCALE * scale,
                    5.0 * SCALE * scale,
                    6.0 * SCALE * scale,
                ),
                &(span(
                    &format!("font-size:{}px;font-weight:600;letter-spacing:-0.022em;color:{value}", 15.0 * SCALE * scale),
                    &stat.value,
                ) + &span(
                    &format!("font-size:{}px;font-weight:500;color:{label}", 11.0 * SCALE * scale),
                    &stat.label,
                )),
            )
        })
        .collect();
    (!chips.is_empty()).then(|| div(&format!("display:flex;align-items:center;gap:{}px", 10.0 * SCALE), &chips))
}

/// An avatar, or the initial in a well, ringed.
pub fn avatar_disc(picture: Option<&str>, initial: &str, size: f64) -> String {
    let Some(picture) = picture else {
        return div(
            &format!(
                "display:flex;align-items:center;justify-content:center;width:{size}px;height:{size}px;border-radius:{size}px;background-color:{WELL};border:{HAIRLINE_W}px solid {HAIRLINE};color:{INK};font-size:{}px;font-weight:600",
                size * 0.42
            ),
            &esc(initial),
        );
    };
    div(
        &format!("display:flex;position:relative;width:{size}px;height:{size}px"),
        &(img(picture, size, size, &format!("border-radius:{size}px"))
            + &div(
                &format!(
                    "position:absolute;left:0;top:0;width:{size}px;height:{size}px;border-radius:{size}px;border:{HAIRLINE_W}px solid {HAIRLINE}"
                ),
                "",
            )),
    )
}

/// The first letter of a name, in capitals.
pub fn initial(name: &str) -> String {
    name.chars().next().map_or_else(|| "R".to_owned(), |c| c.to_uppercase().collect())
}

/// A picture under a hairline rim, with `overlay` over it.
pub fn framed_image(picture: &Picture, radius: f64, overlay: &str) -> String {
    let Picture { src, width, height } = picture;
    div(
        &format!("display:flex;position:relative;width:{width}px;height:{height}px"),
        &(img(src, *width, *height, &format!("border-radius:{radius}px"))
            + &div(
                &format!(
                    "position:absolute;left:0;top:0;width:{width}px;height:{height}px;border-radius:{radius}px;border:{HAIRLINE_W}px solid rgba(15, 16, 18, 0.08)"
                ),
                "",
            )
            + overlay),
    )
}

/// The small ink pill that labels a picture, "GIF".
pub fn media_tag(text: &str, inset: f64) -> String {
    div(
        &format!(
            "position:absolute;left:{inset}px;bottom:{inset}px;display:flex;align-items:center;padding-left:{}px;padding-right:{}px;padding-top:{}px;padding-bottom:{}px;border-radius:{RADIUS_PILL}px;background-color:{INK};color:{ACCENT_FG};font-size:{}px;font-weight:600;letter-spacing:0",
            9.0 * SCALE,
            9.0 * SCALE,
            3.0 * SCALE,
            4.0 * SCALE,
            11.0 * SCALE
        ),
        &esc(text),
    )
}

/// The verified check, drawn.
pub fn verified_badge(size: f64) -> String {
    let arm = (size * 0.34).round();
    let weight = (size * 0.12).round().max(2.0);
    div(
        &format!(
            "display:flex;align-items:center;justify-content:center;width:{size}px;height:{size}px;border-radius:{size}px;background-color:{ACCENT}"
        ),
        &div(
            &format!(
                "width:{arm}px;height:{}px;margin-bottom:{}px;border-left:{weight}px solid {ACCENT_FG};border-bottom:{weight}px solid {ACCENT_FG};transform:rotate(-45deg)",
                arm * 0.62,
                arm * 0.24
            ),
            "",
        ),
    )
}

const PAD: f64 = 20.0 * SCALE;
const PAD_STORY: f64 = 44.0 * SCALE;
const MARK: f64 = 16.0 * SCALE;
const MARK_STORY: f64 = 30.0 * SCALE;
const MARK_GROW: f64 = 1.375;
const FOOTER: f64 = 27.0 * SCALE;
const GUTTER: f64 = 13.0 * SCALE;

/// The room a card's frame leaves for its body.
#[derive(Clone, Copy)]
pub struct Frame {
    pub width: f64,
    pub height: f64,
    pub pad: f64,
    pub gutter: f64,
}

pub fn frame_metrics((width, height): (u32, u32), centred: bool) -> Frame {
    let pad = if centred { PAD_STORY } else { PAD };
    let mark = if centred { MARK_STORY } else { MARK };
    Frame {
        width: f64::from(width) - pad * 2.0,
        height: f64::from(height) - pad * 2.0 - mark - FOOTER - GUTTER * 2.0,
        pad,
        gutter: GUTTER,
    }
}

/// What every card shares. `mark` is the favicon (`Env::mark`).
#[derive(Default)]
pub struct CardFrame<'a> {
    pub size: (u32, u32),
    pub mark: &'a str,
    /// What kind of page this is.
    pub eyebrow: &'a str,
    /// Stacked and centred, for the story card.
    pub centred: bool,
    pub children: String,
    /// Bottom left: the site's address when None.
    pub footer_left: Option<String>,
    pub footer_right: Option<String>,
}

pub fn card_frame(card: CardFrame<'_>) -> String {
    let CardFrame { size: (width, height), mark, eyebrow, centred, children, footer_left, footer_right } = card;
    let (width, height) = (f64::from(width), f64::from(height));
    let pad = if centred { PAD_STORY } else { PAD };
    let mark_size = if centred { MARK_STORY } else { MARK };
    let justify = if centred { "center" } else { "space-between" };

    let name = div(
        &format!("display:flex;align-items:center;gap:{}px", if centred { 10.0 } else { 8.0 } * SCALE),
        &(brand_mark(mark, (mark_size * MARK_GROW).round(), mark_size)
            + &span(
                &format!(
                    "font-size:{}px;font-weight:600;letter-spacing:-0.01em;color:{INK}",
                    if centred { 20.0 } else { 13.0 } * SCALE
                ),
                "RMH Studios",
            )),
    );
    let kind = if eyebrow.is_empty() || centred { String::new() } else { ember(eyebrow, 1.0) };
    let brand = div(
        &format!(
            "position:relative;display:flex;align-items:center;justify-content:{justify};gap:{}px;height:{mark_size}px",
            12.0 * SCALE
        ),
        &(name + &kind),
    );
    let mut body = String::new();
    if centred && !eyebrow.is_empty() {
        body =
            div(&format!("display:flex;justify-content:center;margin-bottom:{}px", 20.0 * SCALE), &ember(eyebrow, 1.6));
    }
    body += &children;
    let body = div(
        &format!(
            "position:relative;display:flex;flex-direction:column;flex:1;justify-content:center;min-height:0;margin-top:{GUTTER}px;margin-bottom:{GUTTER}px"
        ),
        &body,
    );
    let left = footer_left.unwrap_or_else(|| meta("rmhstudios.com", if centred { 18.0 } else { 11.0 } * SCALE));
    let footer = div(
        &format!(
            "position:relative;display:flex;align-items:center;justify-content:{justify};gap:{}px;height:{FOOTER}px",
            12.0 * SCALE
        ),
        &(left + &footer_right.unwrap_or_default()),
    );
    div(
        &format!(
            "position:relative;width:{width}px;height:{height}px;display:flex;flex-direction:column;background-color:{CANVAS};padding:{pad}px;font-family:{}",
            *SANS
        ),
        &(field(width, height) + &brand + &body + &footer),
    )
}
