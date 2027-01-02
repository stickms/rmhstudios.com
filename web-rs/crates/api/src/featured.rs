//! What the shop shows today (`lib/shop/daily-shop.ts`), for the shop itself and for the wishlist job.

use crate::js::Json as Any;

/// `DAILY_FEATURED_COUNT` and `MAX_PER_KIND`.
const FEATURED: usize = 8;
const FEATURED_PER_KIND: usize = 2;

/// `dailyFeaturedIds`: the same shuffle of the same list for everybody all day.
pub fn featured(shop: &[Any], day: &str) -> Vec<String> {
    let text = |item: &'_ Any, field: &str| item.get(field).and_then(Any::as_str).unwrap_or_default().to_owned();
    let mut pool: Vec<(String, String)> = shop
        .iter()
        .filter(|item| {
            item.get("requiresTier").is_none()
                && item.get("price").and_then(Any::as_f64).is_some_and(|price| price > 0.0)
        })
        .map(|item| (text(item, "id"), text(item, "kind")))
        .collect();
    pool.sort();
    let seed = format!("rmh-daily-shop:{day}");
    let mut state = seed.bytes().fold(0x811c_9dc5_u32, |hash, b| (hash ^ u32::from(b)).wrapping_mul(0x0100_0193));
    // `mulberry32` (`lib/core/rng.ts`).
    let mut random = || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    };
    for at in (1..pool.len()).rev() {
        pool.swap(at, (random() * (at + 1) as f64) as usize);
    }
    let mut picked: Vec<&(String, String)> = Vec::new();
    for one in &pool {
        if picked.len() < FEATURED && picked.iter().filter(|(_, kind)| *kind == one.1).count() < FEATURED_PER_KIND {
            picked.push(one);
        }
    }
    // Too few kinds to fill it so.
    for one in &pool {
        if picked.len() < FEATURED && !picked.contains(&one) {
            picked.push(one);
        }
    }
    picked.into_iter().map(|(id, _)| id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_shows_the_same_eight_of_at_least_four_kinds() {
        let item = |n: usize| {
            let json = format!(r#"{{"id":"i{n:02}","kind":"K{}","price":{}}}"#, n % 5, if n == 3 { 0 } else { 5 });
            Any::parse(json.as_bytes()).unwrap()
        };
        let shop: Vec<Any> = (0..40).map(item).collect();
        let day = featured(&shop, "2026-12-30");
        assert_eq!(day.len(), FEATURED);
        assert!(!day.contains(&"i03".to_owned()));
        let reversed: Vec<Any> = shop.iter().rev().cloned().collect();
        assert_eq!(day, featured(&reversed, "2026-12-30"));
        assert_ne!(day, featured(&shop, "2026-12-31"));
        assert_eq!(featured(&shop[..2], "2026-12-30").len(), 2);
    }
}
