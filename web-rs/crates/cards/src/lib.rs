//! The share pictures of pages (`lib/og`): `/api/og/**`, drawn with Takumi as Node draws them, in the same sizes and
//! with the same headers and limits. They are endpoints of the API (`endpoints`), so every check is the API's own.
//!
//! `rmh-web` gives `Env` its `Host`: how a page is drawn and how other addresses are read.

pub mod ai;
pub mod chrome;
pub mod collage;
pub mod data;
pub mod deadlock;
pub mod deeplink;
pub mod documents;
pub mod draw;
pub mod elections;
pub mod emoji;
pub mod endpoints;
pub mod facts;
pub mod globe;
pub mod html;
pub mod med;
pub mod media;
pub mod page_card;
pub mod post;
pub mod profile;
pub mod research;
pub mod theme;
pub mod trade;
pub mod words;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::header;
use site_api::limit::Limit;
use site_api::reply::Reply;

pub use data::Data;
pub use draw::Size;

pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What a card needs of the server it is in.
pub trait Host: Send + Sync {
    /// The HTML of the page at `path` as a signed-out visitor gets it, in English. None when that is no page.
    fn page<'a>(&'a self, path: &'a str) -> Boxed<'a, Option<String>>;
    /// The body of a `GET` of one of the site's own `/api/` addresses, signed out, if it answered 200.
    fn own<'a>(&'a self, path: &'a str) -> Boxed<'a, Option<Vec<u8>>>;
    /// The body of an address on another host, at most `most` bytes, through the guard against requests into our own
    /// network. None where that cannot be done.
    fn remote<'a>(&'a self, url: &'a str, most: usize) -> Boxed<'a, Option<Vec<u8>>>;
}

/// One limit for every card, so that going from one kind to the next does not multiply it (`OG_RATE_LIMIT`).
pub const OG_LIMIT: Limit = Limit::new("og-render", 120.0, 60_000);

/// Why there is no picture.
#[derive(Clone, Debug)]
pub enum Undrawn {
    /// Too many are being drawn. A moment, not a fault.
    Busy,
    Failed(String),
}

type Flight = Arc<tokio::sync::Mutex<Option<(Instant, Bytes)>>>;

pub struct Env {
    pub host: Box<dyn Host>,
    pub data: Data,
    /// The folder `public/` as it is served.
    pub public: PathBuf,
    /// The favicon as a `data:` address (`chrome::favicon`).
    pub mark: String,
    painter: Arc<draw::Painter>,
    gate: Arc<tokio::sync::Semaphore>,
    waiting: AtomicUsize,
    most_waiting: usize,
    /// Pictures by their key, and the order they came in.
    kept: Mutex<(HashMap<String, Flight>, VecDeque<String>)>,
}

const MOST_KEPT: usize = 160;

fn number(name: &str, fallback: usize, most: usize) -> usize {
    std::env::var(name).ok().and_then(|n| n.parse::<usize>().ok()).map_or(fallback, |n| n.clamp(1, most))
}

impl Env {
    pub fn open(host: Box<dyn Host>, data: Data, public: PathBuf) -> Result<Arc<Env>, String> {
        let painter = draw::Painter::open(&public)?;
        let favicon = public.join("favicon.svg");
        let mark = std::fs::read_to_string(&favicon).map_err(|why| format!("{}: {why}", favicon.display()))?;
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        Ok(Arc::new(Env {
            host,
            data,
            public,
            mark: chrome::favicon(&mark),
            painter: Arc::new(painter),
            gate: Arc::new(tokio::sync::Semaphore::new(number("RMH_CPU_GATE_LIMIT", cores.clamp(2, 4) - 1, 16))),
            waiting: AtomicUsize::new(0),
            most_waiting: number("RMH_CPU_GATE_QUEUE", 64, 4096),
            kept: Mutex::default(),
        }))
    }

    /// Draws `html`, when there is a turn for it.
    pub async fn draw(&self, html: String, size: Size) -> Result<Bytes, Undrawn> {
        let emoji = emoji::pictures(self, &html).await;
        let turn = match self.gate.clone().try_acquire_owned() {
            Ok(turn) => turn,
            Err(_) => {
                if self.waiting.fetch_add(1, Ordering::Relaxed) >= self.most_waiting {
                    self.waiting.fetch_sub(1, Ordering::Relaxed);
                    return Err(Undrawn::Busy);
                }
                let turn = self.gate.clone().acquire_owned().await;
                self.waiting.fetch_sub(1, Ordering::Relaxed);
                turn.map_err(|why| Undrawn::Failed(why.to_string()))?
            }
        };
        let painter = self.painter.clone();
        tokio::task::spawn_blocking(move || {
            let _turn = turn;
            painter.png(&html, size, &emoji)
        })
        .await
        .map_err(|why| Undrawn::Failed(why.to_string()))?
        .map(Bytes::from)
        .map_err(Undrawn::Failed)
    }

    /// The picture kept under `key` if it is younger than `ttl`, else what `draw` makes, once for all who ask at once.
    /// A failure is not kept.
    pub async fn kept(
        &self,
        key: String,
        ttl: Duration,
        draw: impl Future<Output = Result<Bytes, Undrawn>>,
    ) -> Result<Bytes, Undrawn> {
        let flight = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let (map, order) = &mut *kept;
            if !map.contains_key(&key) {
                if map.len() >= MOST_KEPT
                    && let Some(oldest) = order.pop_front()
                {
                    map.remove(&oldest);
                }
                order.push_back(key.clone());
            }
            map.entry(key).or_default().clone()
        };
        let mut slot = flight.lock().await;
        if let Some((at, png)) = &*slot
            && at.elapsed() < ttl
        {
            return Ok(png.clone());
        }
        let png = draw.await?;
        *slot = Some((Instant::now(), png.clone()));
        Ok(png)
    }
}

/// A card as it is answered.
pub fn png(body: Bytes, cache: &str) -> Reply {
    Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body }
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, cache)
}

/// `Response(null, { status: 302 })`.
pub fn redirect(location: &str, cache: &str) -> Reply {
    Reply { status: http::StatusCode::FOUND, headers: http::HeaderMap::new(), body: Bytes::new() }
        .header(header::LOCATION, location)
        .header(header::CACHE_CONTROL, cache)
}

/// `new Response('Not found', { status: 404 })`.
pub fn not_found() -> Reply {
    Reply { status: http::StatusCode::NOT_FOUND, headers: http::HeaderMap::new(), body: "Not found".into() }
        .header(header::CONTENT_TYPE, "text/plain;charset=UTF-8")
}

/// What a card that could not be drawn answers where its route catches nothing: 503 when busy, else a 500.
pub fn undrawn(why: Undrawn) -> site_api::fail::Fail {
    match why {
        Undrawn::Busy => {
            #[derive(serde::Serialize)]
            struct Body {
                error: &'static str,
            }
            match Reply::json(&Body { error: "Image service busy, retry shortly" }) {
                Ok(reply) => reply
                    .status(http::StatusCode::SERVICE_UNAVAILABLE)
                    .header(header::RETRY_AFTER, "2")
                    .header(header::CACHE_CONTROL, "no-store")
                    .into(),
                Err(fail) => fail,
            }
        }
        Undrawn::Failed(why) => site_api::fail::Fail::broke(why),
    }
}

pub const HOUR_DAY_WEEK: &str = "public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800";
pub const TEN_MINUTES_HOUR_DAY: &str = "public, max-age=600, s-maxage=3600, stale-while-revalidate=86400";
