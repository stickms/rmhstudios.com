//! The two pages that must work with nothing else loading: offline, which the service worker keeps (`public/sw.js`), and
//! the one for when the app does not answer. Their styles and script are in the document, their words are the reader's
//! language, and nothing in them is one reader's. The design is `ui/src/ui/astray.rs`'s, from the same sheet.
//!
//! `pages/down.html` is the second in English, for Apache to send when this server is not up either
//! (`deploy/apache/rmhstudios.conf`); a test holds the two alike.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use sha2::{Digest, Sha256};
use site_ui::calc::html::esc;
use site_ui::i18n::Locale;

const SHEET: &str = include_str!("../../ui/sheets/astray.css");

/// The theme's Day and Night (`app/globals/tokens-themes.css`), following the device: the reader's own theme is in
/// sheets that may not be here.
const BASE: &str = "\
:root{color-scheme:light dark;--site-bg:#efeeea;--site-surface:#fff;--site-edge:#7d8088;--site-text:#0f1012;\
--site-text-muted:#5b5e64;--site-accent:#b33507;--site-accent-fg:#fff;--site-font-display:system-ui,sans-serif}\
@media (prefers-color-scheme:dark){:root{--site-bg:#0a0c0f;--site-surface:#111419;--site-edge:#626b76;\
--site-text:#e9ecef;--site-text-muted:#949ca7;--site-accent:#ff6b2c;--site-accent-fg:#0a0c0f}}\
body{margin:0;background:var(--site-bg);color:var(--site-text);font-family:system-ui,sans-serif}\
main{box-sizing:border-box;max-inline-size:1100px;margin-inline:auto;padding-inline:20px}\
.button{box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;min-block-size:44px;\
min-inline-size:44px;padding-inline:20px;border:1px solid var(--site-edge);border-radius:999px;background:var(--site-surface);\
color:var(--site-text);font:600 1rem system-ui,sans-serif;text-decoration:none;cursor:pointer}\
.button[data-primary]{border-color:transparent;background:var(--site-accent);color:var(--site-accent-fg)}\
.button:disabled{opacity:.5;cursor:default}\
:focus-visible{outline:3px solid var(--site-accent);outline-offset:2px}\
.astray-stop[data-cut]{border-style:dashed;color:var(--site-text-muted)}";

const GAME_SHEET: &str = "\
.game{display:flex;flex-direction:column;align-items:flex-start;gap:12px;margin-block-start:16px}\
.game h2{margin:0;font-size:1rem}.game p{margin:0;color:var(--site-text-muted)}\
.game canvas{inline-size:224px;max-inline-size:100%;border:1px solid var(--site-edge);border-radius:8px;\
background:var(--site-surface)}.game div{display:flex;gap:8px;direction:ltr}";

/// The game of the offline page (`components/access/OfflineGame.tsx`).
const GAME: &str = r#"(()=>{
const C=7,R=10,S=32,K='rmh-offline-best';
const root=document.querySelector('.game'),canvas=root.querySelector('canvas'),ctx=canvas.getContext('2d');
const line=root.querySelector('p'),start=root.querySelector('[data-start]');
const slow=matchMedia('(prefers-reduced-motion: reduce)').matches;
let px=3,blocks=[],score=0,over=true,tick=0,timer=0;
const best=()=>{try{return Number(localStorage.getItem(K))||0}catch{return 0}};
const say=(key)=>{line.textContent=root.dataset[key].replace('{{score}}',score).replace('{{best}}',Math.max(best(),score))};
const draw=()=>{const s=getComputedStyle(canvas);ctx.clearRect(0,0,canvas.width,canvas.height);
ctx.fillStyle=s.getPropertyValue('--site-text');for(const b of blocks)ctx.fillRect(b.x*S+3,b.y*S+3,S-6,S-6);
ctx.fillStyle=s.getPropertyValue('--site-accent');ctx.fillRect(px*S+3,(R-1)*S+8,S-6,S-12)};
const move=(d)=>{if(over)return;px=Math.min(C-1,Math.max(0,px+d));draw()};
const step=()=>{tick++;blocks=blocks.map(b=>({x:b.x,y:b.y+1})).filter(b=>b.y<R);
if(tick%2===0)blocks.push({x:Math.floor(Math.random()*C),y:0});
if(blocks.some(b=>b.y===R-1&&b.x===px)){over=true;start.disabled=false;start.textContent=root.dataset.again;say('over');
if(score>best()){try{localStorage.setItem(K,String(score))}catch{}}}
else{score++;say('score');timer=setTimeout(step,slow?700:Math.max(160,420-score*2))}draw()};
start.addEventListener('click',()=>{clearTimeout(timer);px=3;blocks=[];score=0;tick=0;over=false;start.disabled=true;
say('score');draw();timer=setTimeout(step,slow?700:420)});
root.querySelector('[data-left]').addEventListener('click',()=>move(-1));
root.querySelector('[data-right]').addEventListener('click',()=>move(1));
addEventListener('keydown',e=>{if(e.key==='ArrowLeft'||e.key==='a')move(-1);else if(e.key==='ArrowRight'||e.key==='d')move(1)});
say('score');draw();
})();"#;

/// What a CSP calls the one inline script these pages have.
pub fn script_hash() -> String {
    format!("'sha256-{}'", BASE64_STANDARD.encode(Sha256::digest(GAME.as_bytes())))
}

fn document(locale: Locale, title: &str, meta: &str, sheet: &str, body: &str) -> String {
    [
        r#"<!DOCTYPE html><html lang=""#,
        locale.code,
        r#"" dir=""#,
        locale.dir(),
        r#""><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">"#,
        "<title>",
        &esc(title),
        "</title>",
        meta,
        r#"<link rel="icon" href="/favicon.svg"><style>"#,
        BASE,
        // Without the sheet's note to the repository.
        SHEET.split_once("*/").map_or(SHEET, |(_, rules)| rules),
        sheet,
        "</style></head><body><main class=\"astray-page\">",
        body,
        "</main></body></html>\n",
    ]
    .concat()
}

/// `card` is the share picture's whole address.
pub fn offline(locale: Locale, card: &str) -> String {
    // As the React route says them (`app/routes/offline.tsx`).
    let title = "Offline | RMH Studios";
    let description = "RMH Studios needs a connection for this page. There is a small game to play until it is back.";
    let (common, ui, game) = (locale.t("common"), locale.t("c-ui"), locale.t("f-access"));
    let mut meta = String::from(r#"<meta name="robots" content="noindex">"#);
    for (kind, name, content) in [
        ("name", "description", description),
        ("property", "og:title", title),
        ("property", "og:description", description),
        ("property", "og:image", card),
        ("property", "og:url", "https://rmhstudios.com/offline"),
        ("name", "twitter:card", "summary_large_image"),
    ] {
        meta.extend(["<meta ", kind, "=\"", name, "\" content=\"", &esc(content), "\">"]);
    }
    let body = [
        r#"<section class="astray"><div class="astray-trail"><ol><li><span class="astray-stop">"#,
        &esc(ui.s("astray-device", "This device")),
        r#"</span></li></ol></div><div class="astray-body"><h1 class="astray-title">"#,
        &esc(common.s("offline-title", "You're offline")),
        r#"</h1><p class="astray-said">"#,
        &esc(
            common.s("offline-body", "RMH Studios needs a connection for this page. Check your network and try again.")
        ),
        // An empty address is this one again: the page the reader wanted, when the worker served this in its place.
        r#"</p><div class="astray-ways"><a class="button" data-primary href="">"#,
        &esc(common.s("offline-retry", "Try again")),
        r#"</a></div><section class="game" data-score=""#,
        &esc(game.s("game-score", "Score {{score}} · Best {{best}}")),
        r#"" data-over=""#,
        &esc(game.s("game-over", "Game over. Score {{score}}, best {{best}}.")),
        r#"" data-again=""#,
        &esc(game.s("game-again", "Play again")),
        r#""><h2>"#,
        &esc(game.s("game-title", "While you wait")),
        r#"</h2><canvas width="224" height="320" role="img" aria-label=""#,
        &esc(game.s("game-canvas", "Dodge game: move left and right to avoid falling blocks")),
        r#""></canvas><p aria-live="polite"></p><div><button type="button" class="button" data-left aria-label=""#,
        &esc(game.s("game-left", "Move left")),
        r#"">←</button><button type="button" class="button" data-start>"#,
        &esc(game.s("game-start", "Play")),
        r#"</button><button type="button" class="button" data-right aria-label=""#,
        &esc(game.s("game-right", "Move right")),
        r#"">→</button></div></section></div></section><script>"#,
        GAME,
        "</script>",
    ]
    .concat();
    document(locale, title, &meta, GAME_SHEET, &body)
}

pub fn down(locale: Locale) -> String {
    let (ui, common) = (locale.t("c-ui"), locale.t("common"));
    let title = ui.s("astray-down-title", "The site is restarting");
    let body = [
        r#"<section class="astray"><div class="astray-trail"><ol><li><span class="astray-stop">RMH Studios</span></li></ol></div><p class="astray-mark" aria-hidden="true">503</p><div class="astray-body"><h1 class="astray-title">"#,
        &esc(title),
        r#"</h1><p class="astray-said">"#,
        &esc(ui.s("astray-down-body", "This takes a moment. Try again shortly.")),
        r#"</p><div class="astray-ways"><a class="button" data-primary href="">"#,
        &esc(common.s("offline-retry", "Try again")),
        r#"</a><a class="button" href="https://status.rmhstudios.com/">"#,
        &esc(ui.s("astray-down-status", "Site status")),
        "</a></div></div></section>",
    ]
    .concat();
    document(locale, &[title, " | RMH Studios"].concat(), r#"<meta name="robots" content="noindex">"#, "", &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing they need is elsewhere, so they stand with nothing else loading.
    #[test]
    fn neither_asks_for_anything() {
        for page in [offline(Locale::ENGLISH, "https://rmhstudios.com/card"), down(Locale::ENGLISH)] {
            for part in ["<link rel=\"stylesheet\"", "<script src", "@import", "url(", "<img"] {
                assert!(!page.contains(part), "{part}");
            }
        }
    }

    /// `UPDATE_DOWN_HTML=1 cargo test` writes it again after a change here.
    #[test]
    fn apaches_copy_is_the_english_one() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/pages/down.html");
        if std::env::var_os("UPDATE_DOWN_HTML").is_some() {
            std::fs::write(path, down(Locale::ENGLISH)).expect("pages/down.html");
        }
        assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), down(Locale::ENGLISH));
    }
}
