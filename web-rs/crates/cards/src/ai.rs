//! The Adaptive Intelligence cards (`lib/og/ai-card.server.tsx`): a keynote slide in the microsite's own look.

use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

use crate::chrome::fit_text;
use crate::draw::family;
use crate::html::{data_uri, div, esc, img, span};
use crate::{Env, Size, Undrawn, media};

const W: u32 = 1200;
const H: u32 = 630;
const MARK_SRC: &str = "/brand/adaptive-intelligence-mark.svg";
const MARK: f64 = 52.0;
const PAD: f64 = 64.0;
/// The picture's column, full bleed on the right.
const ART_W: u32 = 500;
const LONG_WORD_ADVANCE: f64 = 0.56;
const KEEP: Duration = Duration::from_secs(30 * 60);

struct Inks {
    bg: &'static str,
    ink: &'static str,
    ink2: &'static str,
    turn: &'static str,
    meta: &'static str,
    accent: &'static str,
}

const PAPER: Inks =
    Inks { bg: "#f5f5f7", ink: "#1d1d1f", ink2: "#424245", turn: "#6e6e73", meta: "#6e6e73", accent: "#a34000" };
const SCREEN: Inks =
    Inks { bg: "#000000", ink: "#f5f5f7", ink2: "#a1a1a6", turn: "#a1a1a6", meta: "#a1a1a6", accent: "#ff9f0a" };

/// Where a print's subject stands, for those the column cannot take from the middle: `x`, `y`, and a zoom.
fn crop_for(src: &str) -> Option<(f64, f64, f64)> {
    const CROPS: [(&str, (f64, f64, f64)); 4] = [
        ("leopard-2008", (0.47, 0.5, 1.0)),
        ("lasica-2007", (0.4, 0.5, 1.0)),
        ("wraps-up-2007", (0.5, 0.5, 1.0)),
        ("gotfryd-1984", (0.5, 0.0, 1.4)),
    ];
    let stem = src.rsplit('/').next().unwrap_or("");
    CROPS
        .iter()
        .find(|(id, _)| stem.strip_prefix(id).is_some_and(|rest| rest.starts_with('-') || rest == ".webp"))
        .map(|(_, crop)| *crop)
}

/// The page's picture at exactly the column's size, its white taken down to the paper's grey on paper.
fn art_uri(bytes: &[u8], src: &str, paper: bool, bitmap: bool) -> Option<String> {
    let image = image::load_from_memory(bytes).ok()?;
    let cut: DynamicImage = if bitmap {
        // A one-bit print is cropped at its own scale, never resampled, so the dither stays crisp.
        if image.width() >= ART_W && image.height() >= H {
            image.crop_imm((image.width() - ART_W) / 2, (image.height() - H) / 2, ART_W, H)
        } else {
            image.resize_to_fill(ART_W, H, FilterType::Nearest)
        }
    } else if let Some((x, y, zoom)) = crop_for(src) {
        let height = (f64::from(H) * zoom).round() as u32;
        let width = (f64::from(image.width()) * f64::from(height) / f64::from(image.height().max(1))).round() as u32;
        let scaled = image.resize_exact(width.max(1), height, FilterType::Lanczos3);
        let left = (x * f64::from(scaled.width()) - f64::from(ART_W) / 2.0).round();
        let top = (y * f64::from(scaled.height()) - f64::from(H) / 2.0).round();
        let left = left.min(f64::from(scaled.width()) - f64::from(ART_W)).max(0.0) as u32;
        let top = top.min(f64::from(scaled.height()) - f64::from(H)).max(0.0) as u32;
        scaled.crop_imm(left, top, ART_W, H)
    } else {
        crate::media::cover(&image, ART_W, H)
    };
    let rgba = cut.to_rgba8();
    let ground: [u32; 3] = if paper { [245, 245, 247] } else { [255, 255, 255] };
    let flat = RgbImage::from_fn(cut.width(), cut.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let on = |c: u8, to: u32| {
            let white = (u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255;
            ((white * to + 127) / 255) as u8
        };
        Rgb([on(r, ground[0]), on(g, ground[1]), on(b, ground[2])])
    });
    let mut out = Vec::new();
    if bitmap {
        flat.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).ok()?;
        Some(data_uri("image/png", &out))
    } else {
        flat.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 84)).ok()?;
        Some(data_uri("image/jpeg", &out))
    }
}

pub async fn card(
    env: &Arc<Env>,
    file: &str,
    eyebrow: &str,
    title: &str,
    subtitle: &str,
    path: &str,
    art: Option<&str>,
) -> Result<Bytes, Undrawn> {
    let key = format!("ai:{file}|{eyebrow}|{title}|{subtitle}|{}", art.unwrap_or(""));
    env.kept(key, KEEP, async {
        // The pages whose `AiPage` is a screen are drawn on black (`AI_SCREEN_CARDS`).
        let screen = matches!(file, "ai-fly" | "ai-models");
        let inks = if screen { SCREEN } else { PAPER };
        let mark = media::read(env, MARK_SRC).await.map(|svg| data_uri("image/svg+xml", &svg));
        let art = match art {
            Some(src) => {
                let bitmap = src.rsplit_once('/').is_some_and(|(_, name)| name.starts_with("bitmap-"));
                let bytes = media::read(env, src).await;
                let src = src.to_owned();
                match bytes {
                    Some(bytes) => tokio::task::spawn_blocking(move || art_uri(&bytes, &src, !screen, bitmap))
                        .await
                        .map_err(|why| Undrawn::Failed(why.to_string()))?,
                    None => None,
                }
            }
            None => None,
        };
        let html = html(&inks, mark.as_deref(), art.as_deref(), eyebrow, title, subtitle, path);
        env.draw(html, Size::new(W, H)).await
    })
    .await
}

fn html(
    inks: &Inks,
    mark: Option<&str>,
    art: Option<&str>,
    eyebrow: &str,
    title: &str,
    subtitle: &str,
    path: &str,
) -> String {
    // The first sentence is the headline in ink, and what follows it is the turn, in grey.
    let split = title
        .char_indices()
        .find(|(at, c)| matches!(c, '.' | '?') && title[at + 1..].starts_with(site_api::js::is_space))
        .map(|(at, _)| at);
    let (head, turn) = match split {
        Some(at) => {
            let rest = &title[at + 1..];
            let space = rest.chars().next().map_or(0, char::len_utf8);
            (&title[..=at], &rest[space..])
        }
        None => (title, ""),
    };
    let centred = art.is_none();
    let (w, h, art_w) = (f64::from(W), f64::from(H), f64::from(ART_W));
    let text_w = if centred { w - PAD * 2.0 - 80.0 } else { w - art_w - PAD * 2.0 };
    let title_text = if turn.is_empty() { head.to_owned() } else { format!("{head} {turn}") };
    let (height, steps): (f64, &[f64]) = if centred {
        (200.0, &[96.0, 88.0, 80.0, 72.0, 64.0, 58.0])
    } else {
        (216.0, &[80.0, 72.0, 66.0, 60.0, 54.0, 50.0, 46.0])
    };
    let fitted = fit_text(&title_text, text_w, height, steps, 1.06, 0.49);
    // A word never breaks: the longest one has to fit the column on its own.
    let longest = title_text.split(' ').map(site_api::js::len).max().unwrap_or(1).max(1);
    let title_size = fitted.min((text_w / (longest as f64 * LONG_WORD_ADVANCE)).floor());
    let sub_w = if centred { 900.0 } else { text_w };
    let sub_size = fit_text(subtitle, sub_w, 116.0, &[30.0, 28.0, 26.0, 24.0], 1.36, 0.49);
    let align = if centred { "center" } else { "flex-start" };

    let disc = div(
        &format!(
            "display:flex;align-items:center;justify-content:center;width:{MARK}px;height:{MARK}px;border-radius:{MARK}px;background-color:#000000"
        ),
        &mark.map_or_else(String::new, |mark| img(mark, MARK - 12.0, MARK - 12.0, "")),
    );
    let brand = div(
        "display:flex;align-items:center",
        &(disc
            + &div(
                &format!(
                    "display:flex;margin-left:16px;font-size:27px;font-weight:600;letter-spacing:-0.4px;color:{}",
                    inks.ink
                ),
                "Adaptive Intelligence",
            )),
    );

    let words: Vec<(&str, &str)> = head
        .split(' ')
        .map(|word| (word, inks.ink))
        .chain(turn.split(' ').filter(|_| !turn.is_empty()).map(|word| (word, inks.turn)))
        .collect();
    let gap = (title_size * 0.24).round();
    let spans: String = words
        .iter()
        .enumerate()
        .map(|(i, (word, color))| {
            let margin = if i == words.len() - 1 { 0.0 } else { gap };
            span(&format!("color:{color};margin-right:{margin}px"), word)
        })
        .collect();
    let headline = div(
        &format!(
            "display:flex;flex-wrap:wrap;justify-content:{align};margin-top:18px;font-size:{title_size}px;font-weight:600;line-height:1.06;letter-spacing:{:.2}px",
            -0.04 * title_size
        ),
        &spans,
    );
    let body_w = if centred { w - PAD * 2.0 } else { text_w };
    let body = div(
        &format!(
            "display:flex;flex-direction:column;align-items:{align};width:{body_w}px;text-align:{}",
            if centred { "center" } else { "left" }
        ),
        &(div(
            &format!("display:flex;font-size:30px;font-weight:600;letter-spacing:-0.45px;color:{}", inks.accent),
            &esc(eyebrow),
        ) + &headline
            + &div(
                &format!(
                    "display:flex;margin-top:24px;max-width:{sub_w}px;font-size:{sub_size}px;font-weight:400;line-height:1.36;letter-spacing:{:.2}px;color:{};justify-content:{align}",
                    -0.012 * sub_size,
                    inks.ink2
                ),
                &esc(subtitle),
            )),
    );
    // One line always: a long address steps down.
    let url = format!("rmhstudios.com{path}");
    let foot_size = fit_text(&url, text_w, 30.0, &[21.0, 20.0, 19.0, 18.0, 17.0, 16.0], 1.3, 0.49);
    let foot = div(&format!("display:flex;font-size:{foot_size}px;color:{};white-space:nowrap", inks.meta), &esc(&url));
    let column = div(
        &format!(
            "display:flex;flex-direction:column;justify-content:space-between;align-items:{align};width:{}px;height:{h}px;padding:{}px {PAD}px {}px",
            if centred { w } else { w - art_w },
            PAD - 8.0,
            PAD - 14.0
        ),
        &(brand + &body + &foot),
    );
    let picture = art.map_or_else(String::new, |art| img(art, art_w, h, &format!("width:{art_w}px;height:{h}px")));
    div(
        &format!(
            "display:flex;width:{w}px;height:{h}px;background-color:{};font-family:{}, {};color:{}",
            inks.bg,
            family::INTER,
            family::OTHERS,
            inks.ink
        ),
        &(column + &picture),
    )
}
