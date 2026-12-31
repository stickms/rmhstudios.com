//! The RMH Deeplink card (`lib/og/deeplink-card.server.tsx`): one design for its front page and every page under it.
//! The palette restates `--dl-*` of `components/deeplink/deeplink.css`.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;

use crate::draw::{Size, family};
use crate::html::{div, esc};
use crate::{Env, Undrawn};

const GROUND: &str = "#eef1f3";
const LEAF: &str = "#ffffff";
const HAIRLINE: &str = "#d3dae0";
const INK: &str = "#0c1116";
const SOFT: &str = "#46505a";
const ACCENT: &str = "#005f57";

pub async fn card(env: &Arc<Env>, eyebrow: &str, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let key = format!("deeplink:{eyebrow}|{title}|{subtitle}");
    env.kept(key, Duration::from_secs(30 * 60), async {
        let rule = div(&format!("display:flex;width:56px;height:3px;background-color:{ACCENT};margin-right:20px"), "");
        let kicker = div(
            &format!(
                "display:flex;font-family:{}, {};font-size:24px;letter-spacing:4px;color:{ACCENT}",
                family::MONO,
                family::OTHERS
            ),
            &esc(&eyebrow.to_uppercase()),
        );
        let mut words = div("display:flex;align-items:center", &(rule + &kicker));
        words += &div(
            &format!(
                "display:flex;margin-top:28px;font-size:{}px;font-weight:600;letter-spacing:-2px;line-height:1.04",
                if site_api::js::len(title) > 28 { 76 } else { 100 }
            ),
            &esc(title),
        );
        words += &div(
            &format!("display:flex;margin-top:28px;max-width:860px;font-size:32px;line-height:1.35;color:{SOFT}"),
            &esc(subtitle),
        );
        let leaf = div(
            &format!(
                "display:flex;flex-direction:column;justify-content:center;flex-grow:1;padding:0 72px;background-color:{LEAF};border:1px solid {HAIRLINE};border-radius:28px"
            ),
            &words,
        );
        let html = div(
            &format!(
                "display:flex;width:1200px;height:630px;padding:40px;background-color:{GROUND};font-family:{}, {};color:{INK}",
                family::SANS,
                family::OTHERS
            ),
            &leaf,
        );
        env.draw(html, Size::new(1200, 630)).await
    })
    .await
}
