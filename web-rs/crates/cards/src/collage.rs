//! Up to four pictures laid out as a post's photos (`lib/og/collage.ts`, `collage-render.server.tsx`).

use crate::Env;
use crate::chrome::{MEDIA_RADIUS, framed_image, media_tag};
use crate::html::div;
use crate::media::{self, Fit, Picture};
use crate::theme::{RADIUS, SCALE};

pub const MOST_TILES: usize = 4;
const GAP: f64 = 4.0 * SCALE;

pub struct Tile {
    pub picture: Picture,
    pub left: f64,
    pub top: f64,
}

/// Where each of `count` pictures goes in a box: left, top, width, height.
pub fn boxes(count: usize, (w, h): (f64, f64), gap: f64) -> Vec<(f64, f64, f64, f64)> {
    let half_w = ((w - gap) / 2.0).floor();
    let half_h = ((h - gap) / 2.0).floor();
    let (right, lower) = (w - half_w, h - half_h);
    match count.min(MOST_TILES) {
        0 => vec![],
        1 => vec![(0.0, 0.0, w, h)],
        2 => vec![(0.0, 0.0, half_w, h), (right, 0.0, half_w, h)],
        // The tall tile leads: it is the one the author chose first.
        3 => vec![(0.0, 0.0, half_w, h), (right, 0.0, half_w, half_h), (right, lower, half_w, half_h)],
        _ => vec![
            (0.0, 0.0, half_w, half_h),
            (right, 0.0, half_w, half_h),
            (0.0, lower, half_w, half_h),
            (right, lower, half_w, half_h),
        ],
    }
}

/// The tiles of the sources that can be read, laid out for as many as that is. None when none can.
pub async fn read(env: &Env, sources: &[String], size: (f64, f64)) -> Option<Vec<Tile>> {
    let mut list = Vec::new();
    for source in sources.iter().take(MOST_TILES) {
        if let Some(bytes) = media::read(env, source).await {
            list.push(bytes);
        }
    }
    for _ in 0..2 {
        if list.is_empty() {
            break;
        }
        let places = boxes(list.len(), size, GAP);
        let encoded: Vec<Option<Picture>> = list
            .iter()
            .zip(&places)
            .map(|(bytes, (_, _, width, height))| {
                media::encode(bytes, width.round() as u32, height.round() as u32, Fit::Cover, false)
            })
            .collect();
        if encoded.iter().all(Option::is_some) {
            return Some(
                encoded
                    .into_iter()
                    .flatten()
                    .zip(places)
                    .map(|(picture, (left, top, _, _))| Tile { picture, left, top })
                    .collect(),
            );
        }
        let kept: Vec<bool> = encoded.iter().map(Option::is_some).collect();
        let mut kept = kept.into_iter();
        list.retain(|_| kept.next().unwrap_or(false));
    }
    None
}

/// The HTML of the tiles, with "GIF" on the first when `gif` is set.
pub fn draw(tiles: &[Tile], (width, height): (f64, f64), gif: bool) -> String {
    let radius = if tiles.len() == 1 { MEDIA_RADIUS } else { RADIUS };
    let inner: String = tiles
        .iter()
        .enumerate()
        .map(|(i, tile)| {
            let tag = if i == 0 && gif { media_tag("GIF", 8.0 * SCALE) } else { String::new() };
            div(
                &format!("display:flex;position:absolute;left:{}px;top:{}px", tile.left, tile.top),
                &framed_image(&tile.picture, radius, &tag),
            )
        })
        .collect();
    div(&format!("display:flex;position:relative;width:{width}px;height:{height}px"), &inner)
}
