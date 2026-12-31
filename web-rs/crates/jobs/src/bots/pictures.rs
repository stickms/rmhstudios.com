//! The bots' pictures: a post's, made by xAI (`image.server.ts`), and a profile's, a public-domain photograph found
//! online (`stock-image.server.ts`).

use std::time::Duration;

use bytes::Bytes;
use serde_json::Value;
use site_api::js;
use site_api::storage::keys;
use site_api::{llm, picture, sniff};
use url::form_urlencoded;

use super::Bots;
use super::net;

const AGENT: &str = "rmhstudios-bot-worker/1.0 (https://rmhstudios.com)";
const MOST_DOWNLOAD: usize = 20 * 1024 * 1024;
const MOST_ANSWER: usize = 4 << 20;

/// Words that a title may not begin a word with (Commons has no filter for the mature).
const EXPLICIT: [&str; 11] =
    ["nude", "nudity", "naked", "nsfw", "erotic", "topless", "porn", "sex", "genital", "lingerie", "corpse"];
const GORE: &str = "gore";

fn explicit(title: &str) -> bool {
    let lower = title.to_lowercase().replace(['-', '_'], " ");
    lower
        .split(|c: char| !(c.is_ascii_alphanumeric()))
        .any(|word| EXPLICIT.iter().chain([&GORE]).any(|term| word.starts_with(term)))
}

fn fits(width: f64, height: f64, wide: bool) -> bool {
    let aspect = width / height;
    if wide { width >= 1000.0 && aspect >= 1.2 } else { width.min(height) >= 400.0 && (0.5..=2.0).contains(&aspect) }
}

struct Candidate {
    url: String,
    width: f64,
}

async fn json(url: &str, patience: Duration) -> Option<Value> {
    let headers = [("user-agent", AGENT), ("accept", "application/json")];
    serde_json::from_slice(&net::get(url, &headers, patience, MOST_ANSWER).await?).ok()
}

async fn openverse(query: &str, wide: bool) -> Vec<Candidate> {
    let params = form_urlencoded::Serializer::new(String::new())
        .extend_pairs([("q", query), ("license", "cc0,pdm"), ("mature", "false"), ("page_size", "20")])
        .finish();
    let url = format!("https://api.openverse.org/v1/images/?{params}");
    let body = json(&url, Duration::from_secs(12)).await.unwrap_or_default();
    let results = body.get("results").and_then(Value::as_array);
    results
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let url = r.get("url")?.as_str().filter(|url| url.starts_with("https://"))?;
            let (width, height) = (r.get("width")?.as_f64()?, r.get("height")?.as_f64()?);
            let title = r.get("title").and_then(Value::as_str);
            (!title.is_some_and(explicit) && fits(width, height, wide))
                .then(|| Candidate { url: url.to_owned(), width })
        })
        .collect()
}

async fn commons(query: &str, wide: bool) -> Vec<Candidate> {
    let exclude: Vec<String> = EXPLICIT.iter().chain([&GORE]).map(|term| format!("-{term}")).collect();
    let search = format!("{query} filetype:bitmap {}", exclude.join(" "));
    let params = form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("action", "query"),
            ("format", "json"),
            ("generator", "search"),
            ("gsrsearch", search.as_str()),
            ("gsrnamespace", "6"),
            ("gsrlimit", "50"),
            ("prop", "imageinfo"),
            ("iiprop", "url|size|extmetadata"),
            ("iiextmetadatafilter", "LicenseShortName"),
            ("iiurlwidth", if wide { "1600" } else { "800" }),
        ])
        .finish();
    let url = format!("https://commons.wikimedia.org/w/api.php?{params}");
    let body = json(&url, Duration::from_secs(10)).await.unwrap_or_default();
    let Some(pages) = body.pointer("/query/pages").and_then(Value::as_object) else { return Vec::new() };
    // `Object.values`: keys that are numbers come in their order.
    let mut pages: Vec<(&String, &Value)> = pages.iter().collect();
    pages.sort_by_key(|(id, _)| id.parse::<u64>().unwrap_or(u64::MAX));
    pages
        .into_iter()
        .filter_map(|(_, page)| {
            let info = page.pointer("/imageinfo/0")?;
            let title = page.get("title")?.as_str()?;
            let license = info.pointer("/extmetadata/LicenseShortName/value")?.as_str()?;
            let free = ["cc0", "public domain", "no restrictions", "pdm"];
            if explicit(title) || !free.contains(&js::trim(license).to_lowercase().as_str()) {
                return None;
            }
            let url = info.get("thumburl")?.as_str().filter(|url| url.starts_with("https://"))?;
            let (width, height) = (info.get("width")?.as_f64()?, info.get("height")?.as_f64()?);
            fits(width, height, wide).then(|| Candidate { url: url.to_owned(), width })
        })
        .collect()
}

/// A Commons original as a thumbnail of 1600 pixels, when it is wider.
fn downsized(c: &Candidate) -> String {
    let thumb = || {
        let rest = c.url.strip_prefix("https://upload.wikimedia.org/wikipedia/commons/")?;
        let parts: Vec<&str> = rest.split('/').collect();
        let [a, ab, name] = parts[..] else { return None };
        let hex = |t: &str, n: usize| t.len() == n && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        (hex(a, 1) && hex(ab, 2) && !name.is_empty() && !name.contains(['?', '#']) && c.width > 1600.0)
            .then(|| format!("https://upload.wikimedia.org/wikipedia/commons/thumb/{a}/{ab}/{name}/1600px-{name}"))
    };
    thumb().unwrap_or_else(|| c.url.clone())
}

impl Bots<'_> {
    /// A picture for `query` that can be read, or none.
    async fn stock(&self, query: &str, wide: bool) -> Option<Bytes> {
        let mut found = openverse(query, wide).await;
        if found.is_empty() {
            found = commons(query, wide).await;
        }
        // So that two bots that search the same thing rarely land on the same picture.
        for c in self.rng.shuffled(found).iter().take(3) {
            let got = net::get(&downsized(c), &[("user-agent", AGENT)], Duration::from_secs(20), MOST_DOWNLOAD).await;
            if let Some(data) = got
                && picture::dimensions(&data).is_some()
            {
                return Some(data);
            }
        }
        None
    }

    fn unique_name(&self, bot: &str) -> String {
        format!("bot-{bot}-{}-{}.webp", self.ctx.now.0, (self.rng.next() * 1e9).round())
    }

    /// `storeBotAvatar`: found, cut to the square of most interest, stored. Its address, or nothing.
    pub async fn stock_avatar(&self, bot: &str, query: &str) -> Option<String> {
        let data = self.stock(query, false).await?;
        let webp = picture::cover_attention(data, 512, 82).await.ok()?;
        let name = self.unique_name(bot);
        let app = self.ctx.app().await.ok()?;
        app.storage.put(&format!("{}{name}", keys::USER_AVATARS), webp.data, "image/webp").await.ok()?;
        Some(keys::user_avatar_url(&app.build.cdn, &name))
    }

    /// `storeBotBanner`: its address and size.
    pub async fn stock_banner(&self, bot: &str, query: &str) -> Option<(String, i32)> {
        let data = self.stock(query, true).await?;
        let webp = picture::banner(data).await.ok()?;
        let name = self.unique_name(bot);
        let app = self.ctx.app().await.ok()?;
        let size = i32::try_from(webp.data.len()).ok()?;
        app.storage.put(&format!("{}{name}", keys::USER_BANNERS), webp.data, "image/webp").await.ok()?;
        Some((keys::user_banner_url(&app.build.cdn, &name), size))
    }

    /// Only an avatar the bot worker stored itself.
    pub async fn remove_avatar(&self, address: Option<&str>) {
        let Ok(app) = self.ctx.app().await else { return };
        let Some(name) = address.and_then(|a| keys::user_avatar_filename(&app.build.cdn, a)) else { return };
        if name.starts_with("bot-") {
            let _ = app.storage.delete(&format!("{}{name}", keys::USER_AVATARS)).await;
        }
    }

    /// `removeStoredBanner`: the picture, the one it was cut from, and the copy at the edge.
    pub async fn remove_banner(&self, address: Option<&str>) {
        let Ok(app) = self.ctx.app().await else { return };
        let Some(name) = address.and_then(|a| keys::user_banner_filename(&app.build.cdn, a)) else { return };
        let key = format!("{}{name}", keys::USER_BANNERS);
        let _ = app.storage.delete(&key).await;
        if let Ok(secret) = std::env::var("BETTER_AUTH_SECRET")
            && !secret.is_empty()
        {
            let _ = app.storage.delete(&keys::banner_source(&secret, name)).await;
        }
        site_api::storage::purge(&key).await;
    }

    /// `generatePostImage`: the address of a picture for a post, or nothing, never an error. The day's budget is taken
    /// right before the paid call and not given back.
    pub async fn post_image(&self, text: &str, bot: &str, prompt: Option<&str>) -> Option<String> {
        if !llm::images_configured() {
            return None;
        }
        let made = async {
            let prompt = match prompt.map(js::trim).filter(|p| !p.is_empty()) {
                Some(prompt) => prompt.to_owned(),
                None => self.image_prompt(text).await?,
            };
            if js::trim(&prompt).is_empty() || !llm::take_image_budget(&self.ctx.db, self.ctx.now).await {
                return Ok(None);
            }
            let Some(url) = llm::image(&prompt).await? else { return Ok(None) };
            let data = llm::download(&url).await?;
            let Some(ext) = sniff::image_ext(&data) else { return Ok(None) };
            let ext = ext.trim_start_matches('.').to_owned();
            let mut name = format!("{bot}-{}-{}.{ext}", self.ctx.now.0, (self.rng.next() * 1e9).round());
            if let Some((width, height)) = picture::dimensions(&data) {
                name = keys::with_dimensions(&name, width, height);
            }
            let app = self.ctx.app().await?;
            app.storage.put(&format!("{}{name}", keys::FEED_IMAGES), data, keys::content_type(&name)).await?;
            Ok::<_, site_api::fail::Fail>(Some(keys::feed_image_url(&app.build.cdn, &name)))
        };
        made.await.unwrap_or_else(|why| {
            eprintln!("generatePostImage failed: {why:?}");
            None
        })
    }
}
