//! A picture made smaller on demand (`lib/images/variants.server.ts`, `variant-params.ts`, `cpu-gate.server.ts`): the
//! sizes are snapped to a ladder, a made one is kept, two who ask at once share the work, and no more wait for it than
//! Node lets wait. The source is read only once a place is free, so that a flood of addresses cannot hold as many
//! sources in memory.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::header;
use tokio::sync::Semaphore;

use crate::cache::Lru;
use crate::endpoint::Query;
use crate::js;
use crate::picture::{self, Format, Want};
use crate::reply::Reply;

const WIDTHS: [u32; 27] = [
    16, 24, 32, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 480, 512, 640, 768, 800, 960, 1024, 1280,
    1600, 1920, 2048,
];
const COVER_WIDTHS: [u32; 8] = [32, 320, 480, 640, 800, 1024, 1280, 1600];

/// The four of the address that ask for a picture made anew.
pub struct Asked<'a> {
    w: Option<&'a str>,
    h: Option<&'a str>,
    q: Option<&'a str>,
    f: Option<&'a str>,
}

impl<'a> Asked<'a> {
    /// None when none of the four says anything.
    pub fn of(query: &'a Query) -> Option<Asked<'a>> {
        let of = |name: &str| query.first(name);
        let asked = Asked { w: of("w"), h: of("h"), q: of("q"), f: of("f") };
        let any = [asked.w, asked.h, asked.q, asked.f].iter().any(|value| value.is_some_and(|text| !text.is_empty()));
        any.then_some(asked)
    }

    /// `parseFormat` and `negotiateFormat`. AVIF is answered with WebP, which `picture` writes instead.
    fn format(&self, accept: Option<&str>) -> Format {
        match self.f.map(str::to_lowercase).as_deref() {
            Some("webp" | "avif") => Format::Webp,
            Some("jpeg" | "jpg") => Format::Jpeg,
            Some("png") => Format::Png,
            _ => Format::negotiate(accept),
        }
    }

    pub fn want(&self, accept: Option<&str>) -> Want {
        Want {
            width: dimension(self.w),
            height: dimension(self.h),
            quality: quality(self.q),
            format: self.format(accept),
            ..Want::default()
        }
    }

    /// `snapCoverVariant`: one side only, of a few sizes, and one of two qualities.
    pub fn cover(&self, accept: Option<&str>) -> Want {
        let pick = |raw| dimension(raw).map(|n| COVER_WIDTHS.into_iter().find(|rung| *rung >= n).unwrap_or(1600));
        let width = pick(self.w);
        let height = if width.is_none() { pick(self.h) } else { None };
        let quality = if quality(self.q) <= 65 { 50 } else { 80 };
        Want { width, height, quality, format: self.format(accept), ..Want::default() }
    }
}

/// `snapDimension`.
fn dimension(raw: Option<&str>) -> Option<u32> {
    let n = js::parse_int(raw?)?;
    if !n.is_finite() || n <= 0.0 {
        return None;
    }
    let capped = n.min(2048.0) as u32;
    Some(WIDTHS.into_iter().find(|rung| *rung >= capped).unwrap_or(2048))
}

/// `snapQuality`.
fn quality(raw: Option<&str>) -> u8 {
    let Some(n) = raw.and_then(js::parse_int).filter(|n| n.is_finite()) else { return 80 };
    ((n.clamp(1.0, 100.0) / 5.0 + 0.5).floor() * 5.0).clamp(5.0, 100.0) as u8
}

#[derive(Clone)]
pub struct Made {
    pub data: Bytes,
    pub content_type: &'static str,
}

pub enum Failed {
    /// Too many wait already.
    Busy,
    /// The source could not be read, or is no picture.
    Broke(String),
}

/// `busyResponse`.
pub fn busy() -> Reply {
    Reply::error(503, "Image service busy, retry shortly")
        .header(header::RETRY_AFTER, "2")
        .header(header::CACHE_CONTROL, "no-store")
}

fn setting(name: &str, fallback: usize, most: usize) -> usize {
    let set = std::env::var(name).ok().and_then(|value| js::parse_int(&value));
    set.map_or(fallback, |n| (n.max(1.0) as usize).min(most))
}

struct Gate {
    turns: Semaphore,
    waiting: AtomicUsize,
    queue: usize,
}

static GATE: LazyLock<Gate> = LazyLock::new(|| Gate {
    turns: Semaphore::new(setting("RMH_CPU_GATE_LIMIT", 3, 16)),
    waiting: AtomicUsize::new(0),
    queue: setting("RMH_CPU_GATE_QUEUE", 64, 4096),
});

/// One who waits, counted until they have their turn or give up.
struct Waiting;

impl Drop for Waiting {
    fn drop(&mut self) {
        GATE.waiting.fetch_sub(1, Ordering::Relaxed);
    }
}

static KEPT: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(10_000, 64 << 20)));
type Flight = Arc<tokio::sync::Mutex<()>>;
static FLIGHTS: LazyLock<Mutex<HashMap<String, Flight>>> = LazyLock::new(Mutex::default);

fn kept(key: &str) -> Option<Made> {
    let value = KEPT.lock().unwrap_or_else(PoisonError::into_inner).get(key)?;
    value.downcast::<Made>().ok().map(|made| (*made).clone())
}

/// `getOrEncodeVariant`. None when there is no source. `source` names the bytes, and `load` reads them.
pub async fn get<F>(source: &str, want: Want, load: impl FnOnce() -> F) -> Result<Option<Made>, Failed>
where
    F: Future<Output = Result<Option<Bytes>, String>>,
{
    let key =
        format!("{source}|w={:?}|h={:?}|q={}|f={}", want.width, want.height, want.quality, want.format.content_type());
    if let Some(made) = kept(&key) {
        return Ok(Some(made));
    }
    let flight = FLIGHTS.lock().unwrap_or_else(PoisonError::into_inner).entry(key.clone()).or_default().clone();
    let done = {
        let _first = flight.lock().await;
        match kept(&key) {
            Some(made) => Ok(Some(made)),
            None => encode(&key, want, load).await,
        }
    };
    let mut flights = FLIGHTS.lock().unwrap_or_else(PoisonError::into_inner);
    // Ours and the map's: nobody else waits for it.
    if Arc::strong_count(&flight) <= 2 {
        flights.remove(&key);
    }
    done
}

async fn encode<F>(key: &str, want: Want, load: impl FnOnce() -> F) -> Result<Option<Made>, Failed>
where
    F: Future<Output = Result<Option<Bytes>, String>>,
{
    let broke = |why: &dyn std::fmt::Display| Failed::Broke(why.to_string());
    let _turn = match GATE.turns.try_acquire() {
        Ok(turn) => turn,
        Err(_) => {
            let before = GATE.waiting.fetch_add(1, Ordering::Relaxed);
            let _waiting = Waiting;
            if before >= GATE.queue {
                return Err(Failed::Busy);
            }
            GATE.turns.acquire().await.map_err(|error| broke(&error))?
        }
    };
    let Some(source) = load().await.map_err(Failed::Broke)? else { return Ok(None) };
    let picture = picture::optimize(source, want).await.map_err(|why| broke(&why.0))?;
    let made = Made { data: picture.data, content_type: picture.content_type };
    let bytes = made.data.len() + 64;
    let hour = Duration::from_secs(3600);
    KEPT.lock().unwrap_or_else(PoisonError::into_inner).set(key, Arc::new(made.clone()), hour, bytes);
    Ok(Some(made))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_qualities_are_snapped_as_node_snaps_them() {
        assert_eq!(
            [None, Some(""), Some("x"), Some("-1"), Some("1"), Some("33px"), Some("9999")].map(dimension),
            [None, None, None, None, Some(16), Some(48), Some(2048)]
        );
        assert_eq!(
            [None, Some("x"), Some("0"), Some("2"), Some("63"), Some("500")].map(quality),
            [80, 80, 5, 5, 65, 100]
        );
    }
}
