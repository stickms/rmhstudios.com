//! The card of a profile (`lib/og/profile-image.server.tsx`).

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;

use crate::chrome::*;
use crate::draw::Size;
use crate::html::{div, span};
use crate::theme::*;
use crate::{Env, Undrawn, media};

const PANE_PAD: f64 = 26.0 * SCALE;
const AVATAR: f64 = 52.0 * SCALE;
const TTL: Duration = Duration::from_secs(10 * 60);

pub struct Profile {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
    pub bio: Option<String>,
    pub followers: i64,
    pub posts: i64,
}

/// `toFixed(1)` without a trailing `.0`, after dividing.
fn short(n: i64, by: f64, unit: char) -> String {
    let text = format!("{:.1}", n as f64 / by);
    format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text))
}

fn format_count(n: i64) -> String {
    match n {
        1_000_000.. => short(n, 1_000_000.0, 'M'),
        1_000.. => short(n, 1_000.0, 'K'),
        _ => n.to_string(),
    }
}

fn clip(text: &str, n: usize) -> String {
    truncate(&card_text(text), n)
}

async fn html(env: &Env, data: &Profile) -> String {
    let avatar = media::avatar(env, data.image.as_deref()).await;
    let handle = data.handle.as_deref().filter(|handle| !handle.is_empty());
    let named = [data.name.as_str(), handle.unwrap_or("")].into_iter().find(|name| !name.is_empty());
    let name = clip(named.unwrap_or("RMH Studios"), 30);
    let bio = clip(data.bio.as_deref().unwrap_or(""), 180);

    let frame = frame_metrics(LANDSCAPE, false);
    let PaneBox { width: inner, height: pane_height, .. } = pane_box(frame, PANE_PAD, 0.0, true);
    // The identity row takes the avatar's height; the bio gets what's left.
    let bio_box = pane_height - AVATAR - 18.0 * SCALE;
    let name_size =
        fit_text(&name, inner - AVATAR - 20.0 * SCALE, AVATAR * 0.62, &[58.0, 48.0, 40.0, 34.0], 1.1, AVG_ADVANCE);
    let bio_size = fit_text(&bio, inner, bio_box, &[40.0, 34.0, 28.0, 24.0], 1.28, AVG_ADVANCE);

    let plural = |n: i64, one, many| if n == 1 { one } else { many };
    let stats = [
        Stat {
            value: format_count(data.followers),
            label: plural(data.followers, "follower", "followers").to_owned(),
            lead: true,
        },
        Stat::new(format_count(data.posts), plural(data.posts, "post", "posts")),
    ];

    let mut words =
        span(&format!("font-size:{name_size}px;font-weight:600;letter-spacing:{TRACKING};color:{INK}"), &name);
    if let Some(handle) = handle {
        words +=
            &div(&format!("display:flex;margin-top:{}px", 4.0 * SCALE), &meta(&format!("@{handle}"), 14.0 * SCALE));
    }
    let identity = div(
        &format!("display:flex;align-items:center;gap:{}px", 20.0 * SCALE),
        &(avatar_disc(avatar.as_deref(), &initial(&name), AVATAR) + &div("display:flex;flex-direction:column", &words)),
    );
    let (weight, color) = if bio.is_empty() { (400, MUTED) } else { (500, INK) };
    let about = div(
        &format!("display:flex;flex:1;align-items:center;width:{inner}px;margin-top:{}px", 16.0 * SCALE),
        &span(
            &format!(
                "font-size:{bio_size}px;line-height:1.32;letter-spacing:{TRACKING};font-weight:{weight};color:{color}"
            ),
            if bio.is_empty() { "View this profile on RMH Studios" } else { &bio },
        ),
    );
    card_frame(CardFrame {
        size: LANDSCAPE,
        mark: &env.mark,
        eyebrow: "Profile",
        children: pane(Pane { pad: PANE_PAD, globe: true, children: identity + &about, ..Pane::default() }),
        footer_left: stat_chips(&stats, 0.86),
        // With no handle the frame's own address would take the left, which the chips have.
        footer_right: handle.map(|handle| meta(&format!("rmhstudios.com/u/{}", clip(handle, 24)), 11.0 * SCALE)),
        ..CardFrame::default()
    })
}

pub async fn png(env: &Arc<Env>, data: Profile) -> Result<Bytes, Undrawn> {
    // Counts in tens, so that each follow or post does not draw it anew.
    let key = format!("profile:{}:{}:{}", data.id, data.followers / 10, data.posts / 10);
    let drawing = env.clone();
    env.kept(key, TTL, async move {
        let html = html(&drawing, &data).await;
        drawing.draw(html, Size::new(LANDSCAPE.0, LANDSCAPE.1)).await
    })
    .await
}
