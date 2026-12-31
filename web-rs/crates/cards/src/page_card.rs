//! The generic page card (`lib/og/page-card.server.tsx`): what a page is, what it says, and what its numbers are.

use crate::Env;
use crate::chrome::*;
use crate::collage;
use crate::draw::Size;
use crate::html::{div, span};
use crate::media::{self, Fit, Picture};
use crate::theme::*;

const PANE_PAD: f64 = 28.0 * SCALE;
const PANE_PAD_STORY: f64 = 44.0 * SCALE;
/// Share of the panel the page's own picture takes.
const ART_SHARE: f64 = 0.46;
const TITLE_LINE: f64 = 1.06;
const SUBTITLE_LINE: f64 = 1.4;
const SUBTITLE_GAP: f64 = 12.0 * SCALE;
const BYLINE_AVATAR: f64 = 20.0 * SCALE;
const BYLINE_GAP: f64 = 16.0 * SCALE;
const FOOTER_CHIP_SCALE: f64 = 0.86;

#[derive(Clone, Default)]
pub struct Byline {
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
}

#[derive(Clone, Default)]
pub struct PageCard {
    /// Everything that is drawn: two calls with one key draw one picture. `art` and `gallery` are added to it.
    pub key: String,
    pub eyebrow: String,
    pub title: String,
    pub subtitle: String,
    /// A short label above the title.
    pub lead: String,
    pub stats: Vec<Stat>,
    pub byline: Option<Byline>,
    /// The page's own picture: a source `media::read` knows.
    pub art: Option<String>,
    /// A picture the caller drew itself. Takes the place of `art`; landscape only, and `key` must name it.
    pub art_bytes: Option<Vec<u8>>,
    /// Up to four pictures in place of one.
    pub gallery: Vec<String>,
    /// The path in the footer.
    pub path: Option<String>,
    /// The footer's host, for a page on a sibling site.
    pub host: Option<String>,
    pub story: bool,
}

impl PageCard {
    /// The key it is kept and drawn once under.
    pub fn full_key(&self) -> String {
        format!(
            "page:{}:{}:{}:{}",
            if self.story { "story" } else { "landscape" },
            self.key,
            self.art.as_deref().unwrap_or(""),
            self.gallery.join("|")
        )
    }
}

fn clean(text: &str, n: usize) -> String {
    truncate(&card_text(text), n)
}

/// The HTML of the card, its pictures read.
pub async fn html(env: &Env, data: &PageCard) -> String {
    let centred = data.story;
    let size = if centred { STORY } else { LANDSCAPE };
    let pad = if centred { PANE_PAD_STORY } else { PANE_PAD };
    let mut title = clean(&data.title, 110);
    if title.is_empty() {
        title = "RMH Studios".to_owned();
    }
    let subtitle = clean(&data.subtitle, 200);
    let lead = clean(&data.lead, 60);
    let frame = frame_metrics(size, centred);

    // The pictures first: what is left of the panel is what the text gets.
    let beside = pane_box(frame, pad, ART_SHARE, false);
    let mut tiles = None;
    let mut art: Option<Picture> = None;
    if !centred {
        if !data.gallery.is_empty() {
            tiles = collage::read(env, &data.gallery, beside.media).await;
        }
        if tiles.is_none() {
            let (width, height) = (beside.media.0.round() as u32, beside.media.1.round() as u32);
            art = match (&data.art_bytes, &data.art) {
                (Some(bytes), _) => media::encode(bytes, width, height, Fit::Cover, false),
                (None, Some(source)) => {
                    media::load(env, source, beside.media.0, beside.media.1, Fit::Cover, false).await
                }
                _ => None,
            };
        }
    }
    let has_art = tiles.is_some() || art.is_some();
    let PaneBox { width: inner, height: pane_height, .. } =
        if has_art { beside } else { pane_box(frame, pad, 0.0, !centred) };

    // Height the pane's own rows claim before the title gets any.
    let kicker_size = 11.0 * SCALE * if centred { 1.3 } else { 1.0 };
    let lead_lines = if lead.is_empty() {
        0.0
    } else {
        (site_api::js::len(&lead) as f64 * kicker_size * 0.6 / inner).ceil().clamp(1.0, 2.0)
    };
    let lead_band = lead_lines * 26.0 * SCALE;
    let subtitle_room = pane_height * if centred { 0.5 } else { 0.36 };
    let byline_band = if data.byline.is_some() { BYLINE_AVATAR + BYLINE_GAP } else { 0.0 };
    let measured = |subtitle_size: f64| {
        let subtitle_lines = (subtitle_room / (subtitle_size * SUBTITLE_LINE)).floor().max(1.0);
        let taken = subtitle_lines.min(lines_of(&subtitle, inner, subtitle_size, AVG_ADVANCE));
        let band = if subtitle.is_empty() { 0.0 } else { subtitle_size * SUBTITLE_LINE * taken + SUBTITLE_GAP };
        let title_box = pane_height - lead_band - band - byline_band;
        let steps: &[f64] = if centred {
            &[120.0, 100.0, 84.0, 68.0, 56.0, 46.0]
        } else {
            &[104.0, 92.0, 80.0, 70.0, 60.0, 52.0, 45.0, 39.0, 34.0]
        };
        let title_size = fit_text(&title, inner, title_box, steps, TITLE_LINE, AVG_ADVANCE);
        let title_lines = (title_box / (title_size * TITLE_LINE)).floor().max(1.0);
        (subtitle_size, subtitle_lines, title_size, title_lines)
    };
    // The largest supporting line that fits and still leaves the title clearly the larger.
    let steps: &[f64] = if centred { &[64.0, 56.0, 48.0] } else { &[38.0, 34.0, 30.0, 27.0, 24.0] };
    let (subtitle_size, subtitle_lines, title_size, title_lines) = steps
        .iter()
        .filter(|size| lines_of(&subtitle, inner, **size, AVG_ADVANCE) * **size * SUBTITLE_LINE <= subtitle_room)
        .map(|size| measured(*size))
        .find(|(subtitle_size, _, title_size, _)| *title_size >= subtitle_size * 1.6)
        .unwrap_or_else(|| measured(steps[steps.len() - 1]));

    let align = if centred { "center" } else { "flex-start" };
    let justify = format!("justify-content:{align};text-align:{}", if centred { "center" } else { "left" });
    let mut words = String::new();
    if !lead.is_empty() {
        words += &div(
            &format!("display:flex;margin-bottom:{}px;align-self:{align}", 10.0 * SCALE),
            &kicker(&lead, INK, if centred { 1.3 } else { 1.0 }),
        );
    }
    words += &div(
        &format!("display:flex;{justify}"),
        &span(
            &format!(
                "display:block;line-clamp:{title_lines};text-wrap:balance;font-size:{title_size}px;font-weight:600;line-height:{TITLE_LINE};letter-spacing:{TRACKING};color:{INK}"
            ),
            &title,
        ),
    );
    if !subtitle.is_empty() {
        words += &div(
            &format!("display:flex;margin-top:{SUBTITLE_GAP}px;{justify}"),
            &span(
                &format!(
                    "display:block;line-clamp:{subtitle_lines};text-wrap:pretty;font-size:{subtitle_size}px;line-height:{SUBTITLE_LINE};color:{MUTED}"
                ),
                &subtitle,
            ),
        );
    }
    if let Some(byline) = &data.byline {
        let avatar = media::avatar(env, byline.image.as_deref()).await;
        let name = clean(&byline.name, 30);
        let mut row = avatar_disc(avatar.as_deref(), &initial(&name), BYLINE_AVATAR);
        row += &span(&format!("font-size:{}px;font-weight:600;color:{INK}", 15.0 * SCALE), &name);
        if let Some(handle) = byline.handle.as_deref().filter(|handle| !handle.is_empty()) {
            row += &span(&format!("font-size:{}px;color:{MUTED}", 15.0 * SCALE), &format!("@{handle}"));
        }
        words += &div(
            &format!(
                "display:flex;align-items:center;gap:{}px;margin-top:{BYLINE_GAP}px;align-self:{align}",
                10.0 * SCALE
            ),
            &row,
        );
    }
    let style = format!("justify-content:center;align-items:{}", if centred { "center" } else { "stretch" });
    let body = pane(Pane {
        pad,
        hug: centred,
        globe: !centred && !has_art,
        media: match (&tiles, &art) {
            (Some(tiles), _) => Some(collage::draw(tiles, beside.media, false)),
            (None, Some(art)) => Some(framed_image(art, MEDIA_RADIUS, "")),
            _ => None,
        },
        style: &style,
        children: if centred {
            words
        } else {
            div(&format!("display:flex;flex-direction:column;width:{inner}px"), &words)
        },
    });

    // The footer's address shares its row with the chips: the path goes when the two do not fit.
    let chips_width: f64 = data
        .stats
        .iter()
        .map(|s| {
            (22.0 * SCALE
                + site_api::js::len(&s.value) as f64 * 17.0
                + site_api::js::len(&s.label) as f64 * 11.0
                + 16.0 * SCALE)
                * FOOTER_CHIP_SCALE
        })
        .sum();
    let host = data.host.as_deref().unwrap_or("rmhstudios.com");
    let with_path = format!("{host}{}", data.path.as_deref().unwrap_or(""));
    let shown = if chips_width + site_api::js::len(&with_path) as f64 * 13.5 <= frame.width {
        with_path.as_str()
    } else {
        host
    };
    let url = div(
        "display:flex;flex-shrink:0",
        &meta(if centred { host } else { shown }, if centred { 18.0 } else { 11.0 } * SCALE),
    );

    let chips = if centred { None } else { stat_chips(&data.stats, FOOTER_CHIP_SCALE) };
    let mut children = body;
    if centred {
        if let Some(chips) = stat_chips(&data.stats, 1.6) {
            children += &div(&format!("display:flex;justify-content:center;margin-top:{}px", 40.0 * SCALE), &chips);
        }
        children += &div(
            &format!("display:flex;justify-content:center;margin-top:{}px", 56.0 * SCALE),
            &brand_mark(&env.mark, 110.0 * SCALE, 110.0 * SCALE),
        );
    }
    let (footer_left, footer_right) = match chips {
        Some(chips) => (chips, Some(url)),
        None => (url, None),
    };
    card_frame(CardFrame {
        size,
        mark: &env.mark,
        eyebrow: &data.eyebrow,
        centred,
        children,
        footer_left: Some(footer_left),
        footer_right,
    })
}

/// Draws it, at most once at a time and once in `ttl`.
pub async fn png(
    env: &std::sync::Arc<Env>,
    data: PageCard,
    ttl: std::time::Duration,
) -> Result<bytes::Bytes, crate::Undrawn> {
    let env2 = env.clone();
    env.kept(data.full_key(), ttl, async move {
        let size = if data.story { STORY } else { LANDSCAPE };
        let html = html(&env2, &data).await;
        env2.draw(html, Size::new(size.0, size.1)).await
    })
    .await
}
