//! The language models, asked as the TypeScript asks them: the `openai` client pointed at DeepSeek
//! (`lib/rmhark-ai/generate.server.ts`) and at xAI (`lib/rmhark-ai/image.server.ts`), with `meteredAiFetch`'s row of
//! `ai_usage` for every chat attempt and the daily cap of pictures (`lib/rmhark-ai/image-budget.server.ts`).
//!
//! The request's JSON is the client's, byte for byte, so a prompt that is the same text is the same cached prefix.
//!
//! A test names a fake in `RMH_FAKE_DEEPSEEK` and `RMH_FAKE_XAI`. Only an address on this machine is taken, so no
//! setting can send a key or a member's words anywhere else.

use std::time::Duration;

use bytes::Bytes;
use http::{Request, StatusCode, header};
use http_body_util::Full;
use serde::Serialize;
use serde_json::Value;

use crate::db::Db;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::{outbound, safe_fetch};

const DEEPSEEK: &str = "https://api.deepseek.com/v1";
const XAI: &str = "https://api.x.ai/v1";
/// The client's own: ten minutes an attempt, and one retry (`maxRetries: 1`).
const PATIENCE: Duration = Duration::from_secs(600);
const RETRIES: u32 = 1;
const MOST_ANSWER: usize = 4 << 20;
/// `validateImageBuffer`'s `COVER_MAX_BYTES`.
pub const MOST_PICTURE: usize = 10 * 1024 * 1024;
/// `DEEPSEEK_FLASH_DEFAULT`.
const FLASH: &str = "deepseek-flash";
const PRO: &str = "deepseek-v4-pro";

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// A test's stand-in for a place outside, on this machine only.
pub fn fake(name: &str) -> Option<String> {
    set(name).filter(|url| url.starts_with("http://127.0.0.1:"))
}

/// `DEEPSEEK_FLASH.model`.
pub fn flash_model() -> String {
    let named = std::env::var("DEEPSEEK_FLASH_MODEL").unwrap_or_default();
    let named = js::trim(&named);
    if named.is_empty() { FLASH.to_owned() } else { named.to_owned() }
}

/// `isRmharkAIConfigured`.
pub fn is_configured() -> bool {
    set("DEEPSEEK_API_KEY").is_some()
}

/// `isImageGenConfigured`: a key, and the kill switch not engaged.
pub fn images_configured() -> bool {
    set("XAI_API_KEY").is_some() && std::env::var("XAI_IMAGE_ENABLED").as_deref() != Ok("false")
}

#[derive(Serialize)]
struct Thinking {
    r#type: &'static str,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
struct Asked<'a> {
    model: &'a str,
    thinking: Thinking,
    messages: [Message<'a>; 2],
    max_tokens: u32,
    temperature: f64,
    stream: bool,
}

/// One system and one user message, thinking off.
pub struct Chat<'a> {
    /// The ledger's label (`MeteredFeature`).
    pub feature: &'static str,
    pub model: &'a str,
    pub system: &'a str,
    pub user: &'a str,
    pub max_tokens: u32,
    pub temperature: f64,
    /// Who the spend is (`withAiUser`); None for the platform's own.
    pub billed: Option<&'a str>,
}

/// `costMicros`: micro-dollars, by the list prices of `lib/ai/provider.server.ts`.
fn cost(model: &str, input: u64, output: u64, hits: u64) -> u64 {
    let (miss, out, hit) = match model {
        FLASH | "deepseek-v4-flash" | "deepseek-chat" | "deepseek-reasoner" => (300_000, 1_200_000, 6_000),
        PRO => (1_320_000, 3_960_000, 44_000),
        _ => (500_000, 2_000_000, 50_000),
    };
    let hits = hits.min(input);
    ((input - hits) * miss + hits * hit + output * out).div_ceil(1_000_000)
}

/// A row of `ai_usage`. It never fails the call it counts.
async fn meter(db: &Db, chat: &Chat<'_>, usage: Option<&Value>, ok: bool) {
    let tokens = |name: &str| {
        let said = usage.and_then(|usage| usage.get(name)).and_then(Value::as_f64).unwrap_or(0.0);
        said.round().clamp(0.0, f64::from(i32::MAX)) as u64
    };
    let (input, output, hits) =
        (tokens("prompt_tokens"), tokens("completion_tokens"), tokens("prompt_cache_hit_tokens"));
    let model = js::head(chat.model, 60);
    let kept = db
        .all(
            "llm.meter",
            r#"insert into ai_usage ("userId", task, provider, model, "inTokens", "outTokens", "cacheHitTokens",
                 "costMicros", ok) values ($1, $2, 'deepseek', $3, $4, $5, $6, $7, $8)"#,
            &[
                &chat.billed,
                &chat.feature,
                &model,
                &(input as i32),
                &(output as i32),
                &(hits as i32),
                &(cost(model, input, output, hits).min(i32::MAX as u64) as i32),
                &ok,
            ],
        )
        .await;
    if let Err(why) = kept {
        eprintln!("[ai] usage metering failed: {why:?}");
    }
}

struct Answer {
    status: StatusCode,
    headers: http::HeaderMap,
    body: Bytes,
}

async fn once(url: &str, key: &str, body: &Bytes) -> Result<Answer, Fail> {
    let request = Request::post(url)
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .body(Full::new(body.clone()))
        .map_err(Fail::broke)?;
    let response = outbound::send(request, PATIENCE).await?;
    let (parts, body) = response.into_parts();
    let body = outbound::read(body, MOST_ANSWER, PATIENCE).await?;
    Ok(Answer { status: parts.status, headers: parts.headers, body })
}

/// How long to wait before the retry, or None when the client would not retry.
fn retry_after(answer: &Result<Answer, Fail>) -> Option<Duration> {
    let header = |name: &str| answer.as_ref().ok()?.headers.get(name)?.to_str().ok().map(str::to_owned);
    if let Ok(answer) = answer {
        let again = match header("x-should-retry").as_deref() {
            Some("true") => true,
            Some("false") => false,
            _ => matches!(answer.status.as_u16(), 408 | 409 | 429 | 500..),
        };
        if !again {
            return None;
        }
    }
    let said = header("retry-after-ms")
        .and_then(|ms| ms.parse::<f64>().ok())
        .or_else(|| header("retry-after").and_then(|s| s.parse::<f64>().ok()).map(|s| s * 1000.0));
    let ms = said.filter(|ms| (0.0..60_000.0).contains(ms)).unwrap_or_else(|| {
        // Half a second, less up to a quarter.
        let [byte, ..] = crate::id::uuid_v4().into_bytes()[..] else { return 500.0 };
        500.0 * (1.0 - f64::from(byte % 16) / 64.0)
    });
    Some(Duration::from_millis(ms as u64))
}

/// Posts JSON as the client does. Every attempt at a chat that was answered is a row of the ledger.
async fn post(url: &str, key: &str, body: Vec<u8>, counted: Option<(&Db, &Chat<'_>)>) -> Result<Bytes, Fail> {
    let body = Bytes::from(body);
    let mut tried = 0;
    loop {
        let answer = once(url, key, &body).await;
        if let Ok(answer) = &answer {
            if let Some((db, chat)) = counted {
                let ok = answer.status.is_success();
                let read: Option<Value> = if ok { serde_json::from_slice(&answer.body).ok() } else { None };
                meter(db, chat, read.as_ref().and_then(|read| read.get("usage")), ok).await;
            }
            if answer.status.is_success() {
                return Ok(answer.body.clone());
            }
        }
        match retry_after(&answer) {
            Some(wait) if tried < RETRIES => {
                tried += 1;
                tokio::time::sleep(wait).await;
            }
            _ => {
                return Err(match answer {
                    Ok(answer) => Fail::broke(format_args!("the model answered {}", answer.status.as_u16())),
                    Err(why) => why,
                });
            }
        }
    }
}

/// `chat` of `generate.server.ts`: the model's words, which are never empty.
pub async fn chat(db: &Db, chat: Chat<'_>) -> Result<String, Fail> {
    let key = set("DEEPSEEK_API_KEY").ok_or_else(|| Fail::broke("DEEPSEEK_API_KEY is not configured"))?;
    let base = fake("RMH_FAKE_DEEPSEEK").unwrap_or_else(|| DEEPSEEK.to_owned());
    let body = js::stringify(&Asked {
        model: chat.model,
        thinking: Thinking { r#type: "disabled" },
        messages: [Message { role: "system", content: chat.system }, Message { role: "user", content: chat.user }],
        max_tokens: chat.max_tokens,
        temperature: chat.temperature,
        stream: false,
    })?;
    let answer = post(&format!("{base}/chat/completions"), &key, body, Some((db, &chat))).await?;
    let read: Value = serde_json::from_slice(&answer)?;
    let text = read.pointer("/choices/0/message/content").and_then(Value::as_str).unwrap_or_default();
    if js::trim(text).is_empty() {
        return Err(Fail::broke("Empty response from model"));
    }
    Ok(text.to_owned())
}

/// `xai.images.generate`: the address of the picture made, if the answer has one. **Take from the day's budget first.**
pub async fn image(prompt: &str) -> Result<Option<String>, Fail> {
    #[derive(Serialize)]
    struct Asked<'a> {
        model: &'a str,
        prompt: &'a str,
        n: u8,
    }
    let key = set("XAI_API_KEY").ok_or_else(|| Fail::broke("XAI_API_KEY is not configured"))?;
    let base = fake("RMH_FAKE_XAI").unwrap_or_else(|| XAI.to_owned());
    let model = set("XAI_IMAGE_MODEL").unwrap_or_else(|| "grok-imagine-image".to_owned());
    let body = js::stringify(&Asked { model: &model, prompt, n: 1 })?;
    let answer = post(&format!("{base}/images/generations"), &key, body, None).await?;
    let read: Value = serde_json::from_slice(&answer)?;
    Ok(read.pointer("/data/0/url").and_then(Value::as_str).filter(|url| !url.is_empty()).map(str::to_owned))
}

/// The bytes of a picture xAI made. Stricter than Node's plain `fetch`: only a public address, and no more than the
/// largest picture that is kept.
pub async fn download(url: &str) -> Result<Bytes, Fail> {
    let too_long = || Fail::broke("the picture is too large");
    if fake("RMH_FAKE_XAI").is_some() && url.starts_with("http://127.0.0.1:") {
        let request = Request::get(url).body(Full::new(Bytes::new())).map_err(Fail::broke)?;
        let response = outbound::send(request, PATIENCE).await?;
        if !response.status().is_success() {
            return Err(Fail::broke("the picture could not be had"));
        }
        return outbound::read(response.into_body(), MOST_PICTURE, PATIENCE).await;
    }
    let options = safe_fetch::Options { timeout: Duration::from_secs(60), ..Default::default() };
    let answer = safe_fetch::fetch(url, options).await?;
    if !answer.status.is_success() {
        return Err(Fail::broke("the picture could not be had"));
    }
    answer.bytes(MOST_PICTURE).await?.ok_or_else(too_long)
}

/// `imageDailyCap`.
pub fn image_daily_cap() -> i32 {
    let raw = set("XAI_IMAGE_DAILY_CAP").map_or(f64::NAN, |raw| js::number(&raw));
    if raw.is_finite() && raw > 0.0 { raw.floor().min(f64::from(i32::MAX)) as i32 } else { 50 }
}

/// `tryConsumeImageBudget`: one picture of today's, taken. Any failure is a no.
pub async fn take_image_budget(db: &Db, now: At) -> bool {
    let (year, month, date) = now.date();
    let day = format!("{year:04}-{month:02}-{date:02}");
    let taken = async {
        db.all(
            "llm.budget.row",
            "insert into image_gen_budget (day, count) values ($1, 0) on conflict (day) do nothing",
            &[&day],
        )
        .await?;
        db.all(
            "llm.budget.take",
            "update image_gen_budget set count = count + 1 where day = $1 and count < $2 returning 1",
            &[&day, &image_daily_cap()],
        )
        .await
    };
    match taken.await {
        Ok(rows) => rows.len() == 1,
        Err(why) => {
            eprintln!("image budget check failed (failing closed): {why:?}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_is_the_clients() {
        let body = js::stringify(&Asked {
            model: FLASH,
            thinking: Thinking { r#type: "disabled" },
            messages: [Message { role: "system", content: "a" }, Message { role: "user", content: "b\n" }],
            max_tokens: 200,
            temperature: 1.0,
            stream: false,
        })
        .unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            r#"{"model":"deepseek-flash","thinking":{"type":"disabled"},"messages":[{"role":"system","content":"a"},{"role":"user","content":"b\n"}],"max_tokens":200,"temperature":1,"stream":false}"#
        );
    }

    #[test]
    fn a_call_costs_what_node_says() {
        assert_eq!(cost(FLASH, 1000, 100, 400), 303);
        assert_eq!(cost("other", 10, 10, 20), 21);
    }
}
