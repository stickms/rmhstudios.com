//! Hero, rank and item assets (`assets.server.ts`, `art.ts`, `img.ts`), kept twelve hours under Node's key.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Client, Up, num, owned, rows, text};
use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js::{self, Json};

pub const IMG_HOSTS: [&str; 7] = [
    "assets-bucket.deadlock-api.com",
    "api.deadlock-api.com",
    "avatars.steamstatic.com",
    "avatars.akamai.steamstatic.com",
    "avatars.cloudflare.steamstatic.com",
    "avatars.fastly.steamstatic.com",
    "steamcdn-a.akamaihd.net",
];

/// `decodeURIComponent`, or None where it throws.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = text.get(at + 1..at + 3).filter(|p| p.bytes().all(|b| b.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(pair, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// An https address on one of the picture hosts whose path has no colon and no quote.
pub fn is_allowed_image(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else { return false };
    let Some(path) = decode(url.path()) else { return false };
    !path.contains([':', '"']) && url.scheme() == "https" && url.host_str().is_some_and(|h| IMG_HOSTS.contains(&h))
}

/// The proxied form of a picture's address.
pub fn proxied(address: Option<&str>) -> Option<String> {
    let address = address.filter(|a| !a.is_empty() && is_allowed_image(a))?;
    Some(format!("/api/deadlock/img?src={}", js::encode_component(address)))
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hero {
    pub id: f64,
    pub name: String,
    pub small: Option<String>,
    pub card: Option<String>,
    pub bg: Option<String>,
    pub name_art: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Rank {
    pub tier: f64,
    pub name: String,
    pub color: String,
    pub images: Vec<Option<String>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    pub id: f64,
    pub name: String,
    pub image: Option<String>,
    pub slot: Option<String>,
    pub tier: Option<f64>,
    pub cost: Option<f64>,
}

/// Ids in ascending order, as a JavaScript object has its numbered fields.
#[derive(Serialize, Deserialize, Clone)]
pub struct Assets {
    pub heroes: BTreeMap<u64, Hero>,
    pub ranks: Vec<Rank>,
    pub items: BTreeMap<u64, Item>,
}

impl Assets {
    pub fn hero(&self, id: f64) -> Option<&Hero> {
        self.heroes.get(&whole(id)?)
    }

    pub fn item(&self, id: f64) -> Option<&Item> {
        self.items.get(&whole(id)?)
    }

    pub fn hero_name(&self, id: f64) -> String {
        self.hero(id).map_or_else(|| format!("Hero {}", show(id)), |h| h.name.clone())
    }

    pub fn rank_name(&self, badge: f64) -> Option<String> {
        if badge == 0.0 {
            return None;
        }
        let (tier, sub) = ((badge / 10.0).floor(), badge % 10.0);
        let listed = self.ranks.iter().find(|r| r.tier == tier).map(|r| r.name.clone());
        let fallback = || whole(tier).and_then(|t| FALLBACK_RANKS.get(t as usize)).map(|n| (*n).to_owned());
        let name = listed.or_else(fallback).filter(|n| !n.is_empty())?;
        Some(if sub == 0.0 { name } else { format!("{name} {}", show(sub)) })
    }
}

fn whole(id: f64) -> Option<u64> {
    (id >= 0.0 && id.fract() == 0.0 && id < 9e15).then_some(id as u64)
}

/// A number as JavaScript writes it in a text.
pub fn show(value: f64) -> String {
    ryu_js::Buffer::new().format(value).to_owned()
}

const FALLBACK_RANKS: [&str; 12] = [
    "Obscurus",
    "Initiate",
    "Seeker",
    "Acolyte",
    "Sentinel",
    "Mystic",
    "Ritualist",
    "Emissary",
    "Oracle",
    "Phantom",
    "Ascendant",
    "Eternus",
];

fn local_rank_images(app: &App, tier: f64) -> Option<Vec<Option<String>>> {
    let tier = whole(tier)?;
    let art = &app.build.deadlock;
    if !art.ranks.iter().any(|t| u64::from(*t) == tier) {
        return None;
    }
    let base = &art.art_base;
    Some((0..7).map(|sub| (tier != 0 || sub == 0).then(|| format!("{base}/ranks/{tier}-{sub}.webp"))).collect())
}

fn local_hero(app: &App, id: u64, name: Option<&str>) -> Option<Hero> {
    let art = &app.build.deadlock;
    let (own, slug) = art.heroes.get(&u32::try_from(id).ok()?)?;
    let base = format!("{}/heroes/{slug}", art.art_base);
    Some(Hero {
        id: id as f64,
        name: name.unwrap_or(own).to_owned(),
        small: Some(format!("{base}-icon.webp")),
        card: Some(format!("{base}-card.webp")),
        bg: Some(format!("{base}-bg.webp")),
        name_art: Some(format!("{base}-name.svg")),
    })
}

/// Everything the repo holds, for when the upstream is down and nothing is cached.
fn empty(app: &App) -> Assets {
    let heroes = app.build.deadlock.heroes.keys();
    let heroes = heroes.filter_map(|id| Some((u64::from(*id), local_hero(app, u64::from(*id), None)?))).collect();
    let ranks = FALLBACK_RANKS
        .iter()
        .enumerate()
        .map(|(tier, name)| Rank {
            tier: tier as f64,
            name: (*name).to_owned(),
            color: "#7c7c7c".to_owned(),
            images: local_rank_images(app, tier as f64).unwrap_or_default(),
        })
        .collect();
    Assets { heroes, ranks, items: BTreeMap::new() }
}

async fn load(app: &App, client: &Client) -> Result<Assets, Up> {
    let (heroes_raw, ranks_raw, items_raw) = tokio::try_join!(
        client.get_json("/v1/assets/heroes?only_active=true", 30_000),
        client.get_json("/v1/assets/ranks", 30_000),
        client.get_json("/v1/assets/items/by-type/upgrade", 45_000),
    )?;
    let none = Json::Null;
    let mut heroes = BTreeMap::new();
    for h in rows(Some(&heroes_raw)) {
        let images = h.get("images").unwrap_or(&none);
        let Some(id) = whole(num(h, "id")).filter(|id| *id != 0) else { continue };
        let name = owned(h, "name").unwrap_or_else(|| format!("Hero {id}"));
        let picture = |a: &str, b: &str| proxied(text(images, a).or_else(|| text(images, b)));
        let hero = local_hero(app, id, Some(&name)).unwrap_or_else(|| Hero {
            id: id as f64,
            small: picture("icon_image_small_webp", "icon_image_small"),
            card: picture("icon_hero_card_webp", "icon_hero_card"),
            name,
            bg: None,
            name_art: None,
        });
        heroes.insert(id, hero);
    }
    let mut ranks: Vec<Rank> = rows(Some(&ranks_raw))
        .map(|r| {
            let images = r.get("images").unwrap_or(&none);
            let tier = num(r, "tier");
            let picture = |sub: u32| match sub {
                0 => text(images, "large_webp").or_else(|| text(images, "large")),
                _ => text(images, &format!("large_subrank{sub}_webp"))
                    .or_else(|| text(images, &format!("large_subrank{sub}"))),
            };
            Rank {
                tier,
                name: owned(r, "name").unwrap_or_else(|| format!("Tier {}", show(tier))),
                color: owned(r, "color").unwrap_or_else(|| "#7c7c7c".to_owned()),
                images: local_rank_images(app, tier)
                    .unwrap_or_else(|| (0..7).map(|sub| proxied(picture(sub))).collect()),
            }
        })
        .collect();
    ranks.sort_by(|a, b| a.tier.total_cmp(&b.tier));
    let mut items = BTreeMap::new();
    for it in rows(Some(&items_raw)) {
        let Some(id) = whole(num(it, "id")).filter(|id| *id != 0) else { continue };
        let own = app.build.deadlock.items.contains(&id);
        let item = Item {
            id: id as f64,
            name: owned(it, "name").unwrap_or_default(),
            image: if own {
                Some(format!("{}/items/{id}.webp", app.build.deadlock.art_base))
            } else {
                proxied(text(it, "shop_image_webp").or_else(|| text(it, "image_webp")).or_else(|| text(it, "image")))
            },
            slot: owned(it, "item_slot_type"),
            tier: super::finite(it.get("item_tier")),
            cost: super::finite(it.get("cost")),
        };
        items.insert(id, item);
    }
    Ok(Assets { heroes, ranks, items })
}

/// The assets, or the repo's own copy when the upstream is down and nothing is cached.
pub async fn assets(app: &App) -> Arc<Assets> {
    const KEY: &str = "deadlock:assets:v3";
    let keep = Keep::ms(12 * 60 * 60 * 1000);
    let got = app
        .cache
        .through::<Assets, _>(
            KEY,
            keep,
            // What has no heroes is not kept.
            |v| if v.heroes.is_empty() { std::time::Duration::ZERO } else { keep.ttl },
            async || load(app, &Client::from_env()).await.map_err(Fail::from),
        )
        .await;
    got.unwrap_or_else(|error| {
        eprintln!("[deadlock] assets unavailable {error:?}");
        Arc::new(empty(app))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_from_the_picture_hosts_are_proxied() {
        assert_eq!(
            proxied(Some("https://avatars.steamstatic.com/a.jpg")).as_deref(),
            Some("/api/deadlock/img?src=https%3A%2F%2Favatars.steamstatic.com%2Fa.jpg")
        );
        for no in
            ["http://api.deadlock-api.com/a", "https://evil.test/a", "https://api.deadlock-api.com/panorama:%22%22"]
        {
            assert!(!is_allowed_image(no), "{no}");
        }
    }

    #[test]
    fn kept_assets_read_back_as_they_were_written() {
        let text = br#"{"heroes":{"2":{"id":2,"name":"Seven","small":null,"card":null,"bg":null,"nameArt":null}},"ranks":[],"items":{"4249800570":{"id":4249800570,"name":"x","image":null,"slot":null,"tier":1,"cost":500}}}"#;
        let read: Assets = serde_json::from_slice(text).unwrap();
        assert_eq!(js::stringify(&read).unwrap(), text);
    }
}
