//! The models (`lib/ai`): one way to ask (`complete`, `stream`), the ledger row for every call, the member's month and
//! the site's ceilings. The words the site asks with are in `text.rs`.
//!
//! **A route that spends for a member asks `assert_budget` first**, and bills the call to them (`Call::user`).

pub mod text;

use std::time::Duration;

use bytes::{Bytes, BytesMut};
use http::{Request, header};
use http_body_util::{BodyExt, Full};
use serde_json::{Value, json};

use crate::App;
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::outbound;
use crate::reply::Reply;

/// Where the models are. `DEEPSEEK_BASE_URL` points a test at a stand-in of its own.
#[derive(Clone)]
pub struct Provider {
    base: String,
    key: String,
}

impl Provider {
    pub fn new(base: &str, key: &str) -> Provider {
        Provider { base: base.trim_end_matches('/').to_owned(), key: key.to_owned() }
    }

    /// None without `DEEPSEEK_API_KEY` (`isAITextConfigured`).
    pub fn from_env() -> Option<Provider> {
        let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let base = set("DEEPSEEK_BASE_URL").unwrap_or_else(|| "https://api.deepseek.com/v1".to_owned());
        Some(Provider::new(&base, &set("DEEPSEEK_API_KEY")?))
    }
}

/// `AI_UNAVAILABLE`.
pub fn unavailable() -> Fail {
    Fail::thrown(503, "AI_UNAVAILABLE", "AI features are offline")
}

/// One call.
#[derive(Clone)]
pub struct Call<'a> {
    /// The system turn, earlier turns if any, and the member's.
    pub messages: Vec<(&'static str, String)>,
    pub max_tokens: u32,
    pub temperature: f64,
    /// The ledger's label: a task of `runTask` or a `MeteredFeature`.
    pub task: &'a str,
    /// Who is billed. None for the site's own work.
    pub user: Option<&'a str>,
    /// `promptId` and `promptVer`.
    pub prompt: Option<(&'a str, i32)>,
    pub timeout: Duration,
    /// Tries after the first that failed.
    pub retries: u32,
    /// Asks for a JSON object (`json` of `runTask`).
    pub json: bool,
    /// DeepSeek's reasoning (`thinking` of `runTask`): its own model, and no temperature.
    pub thinking: bool,
}

impl<'a> Call<'a> {
    /// `aiChat` of `text.server.ts`: a system turn and the member's, billed to nobody.
    pub fn new(system: String, user: String, max_tokens: u32, temperature: f64) -> Call<'a> {
        Call {
            messages: vec![("system", system), ("user", user)],
            max_tokens,
            temperature,
            task: "text-assist",
            user: None,
            prompt: None,
            timeout: Duration::from_secs(20),
            retries: 1,
            json: false,
            thinking: false,
        }
    }

    /// The body, as the SDK sends it: DeepSeek's fast model and thinking off, unless it is said.
    fn body(&self, stream: bool) -> Value {
        let name = if self.thinking { "DEEPSEEK_REASONING_MODEL" } else { "DEEPSEEK_FLASH_MODEL" };
        let model = std::env::var(name).ok().map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
        let messages: Vec<Value> =
            self.messages.iter().map(|(role, content)| json!({ "role": role, "content": content })).collect();
        let mut body = json!({
            "model": model.as_deref().unwrap_or("deepseek-flash"),
            "thinking": { "type": if self.thinking { "enabled" } else { "disabled" } },
            "messages": messages,
            "max_tokens": self.max_tokens,
            "temperature": self.temperature,
            "stream": stream,
        });
        if self.thinking
            && let Some(fields) = body.as_object_mut()
        {
            fields.remove("temperature");
        }
        if self.json {
            body["response_format"] = json!({ "type": "json_object" });
        }
        if stream {
            body["stream_options"] = json!({ "include_usage": true });
        }
        body
    }
}

/// What a call used.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub input: i64,
    pub output: i64,
    pub cached: i64,
}

fn usage_of(value: &Value) -> Option<Usage> {
    let usage = value.get("usage").filter(|usage| usage.is_object())?;
    let count = |name: &str| usage.get(name).and_then(Value::as_i64).unwrap_or(0).max(0);
    Some(Usage {
        input: count("prompt_tokens"),
        output: count("completion_tokens"),
        cached: count("prompt_cache_hit_tokens"),
    })
}

/// `costMicros`: millionths of a dollar, at DeepSeek's peak prices.
pub fn cost(model: &str, used: Usage) -> i64 {
    let (input, output, hit) = match model {
        "deepseek-flash" | "deepseek-v4-flash" | "deepseek-chat" | "deepseek-reasoner" => {
            (300_000.0, 1_200_000.0, 6_000.0)
        }
        "deepseek-v4-pro" => (1_320_000.0, 3_960_000.0, 44_000.0),
        "kimi-k2.7-code" => (600_000.0, 2_500_000.0, 60_000.0),
        "kimi-k2.7-code-highspeed" => (2_400_000.0, 10_000_000.0, 240_000.0),
        _ => (500_000.0, 2_000_000.0, 50_000.0),
    };
    let hits = used.cached.clamp(0, used.input.max(0));
    (((used.input - hits) as f64 * input + hits as f64 * hit + used.output as f64 * output) / 1_000_000.0).ceil() as i64
}

/// The row in `ai_usage`. A failure to write it is only said: it must not turn an answer into an error.
pub async fn meter(app: &App, call: &Call<'_>, model: &str, used: Usage, ok: bool) {
    let sql = r#"insert into ai_usage ("userId", task, provider, model, "promptId", "promptVer", "inTokens", "outTokens",
        "cacheHitTokens", "costMicros", ok) values ($1, $2, 'deepseek', $3, $4, $5, $6, $7, $8, $9, $10)"#;
    let small = |n: i64| i32::try_from(n).unwrap_or(i32::MAX);
    let (id, version) = (call.prompt.map(|p| p.0), call.prompt.map(|p| p.1));
    let written = app
        .db
        .all(
            "ai.meter",
            sql,
            &[
                &call.user,
                &call.task,
                &model,
                &id,
                &version,
                &small(used.input),
                &small(used.output),
                &small(used.cached),
                &small(cost(model, used)),
                &ok,
            ],
        )
        .await;
    if let Err(error) = written {
        eprintln!("[ai] usage metering failed: {error:?}");
    }
}

async fn post(
    provider: &Provider,
    body: &Value,
    call: &Call<'_>,
) -> Result<http::Response<hyper::body::Incoming>, Fail> {
    let sent = Bytes::from(body.to_string());
    for tried in 0.. {
        let request = Request::post(format!("{}/chat/completions", provider.base))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {}", provider.key))
            .body(Full::new(sent.clone()))
            .map_err(Fail::broke)?;
        let again = tried < call.retries;
        match outbound::send(request, call.timeout).await {
            Ok(response) if response.status().is_success() => return Ok(response),
            Ok(response) => {
                let status = response.status();
                if !(again && matches!(status.as_u16(), 408 | 409 | 429 | 500..)) {
                    return Err(Fail::broke(format!("the model answered {status}")));
                }
            }
            Err(error) if !again => return Err(error),
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(Fail::broke("unreachable"))
}

/// The answer's words, trimmed, and what it used. Not metered: `complete` is.
pub async fn ask(provider: &Provider, call: &Call<'_>) -> Result<(String, Usage, String), Fail> {
    let body = call.body(false);
    let model = body["model"].as_str().unwrap_or_default().to_owned();
    let response = post(provider, &body, call).await?;
    let whole = outbound::read(response.into_body(), 4 << 20, call.timeout).await?;
    let value: Value = serde_json::from_slice(&whole)?;
    let words = value["choices"][0]["message"]["content"].as_str().unwrap_or_default();
    Ok((js::trim(words).to_owned(), usage_of(&value).unwrap_or_default(), model))
}

/// A call and its ledger row. `AI_UNAVAILABLE` for any failure.
pub async fn complete(app: &App, call: Call<'_>) -> Result<String, Fail> {
    let provider = Provider::from_env().ok_or_else(unavailable)?;
    match ask(&provider, &call).await {
        Ok((words, used, model)) => {
            meter(app, &call, &model, used, true).await;
            Ok(words)
        }
        Err(error) => {
            eprintln!("[ai] {} failed: {error:?}", call.task);
            let model = call.body(false)["model"].as_str().unwrap_or_default().to_owned();
            meter(app, &call, &model, Usage::default(), false).await;
            Err(unavailable())
        }
    }
}

/// The words of a call as they come. `hear` gets each piece and says whether to go on. The ledger row is written at the
/// end, also when the reader left, since what was made was paid for: run it in `stream::open_to_the_end` or a task.
pub async fn stream(app: &App, call: Call<'_>, mut hear: impl FnMut(&str) -> bool) -> Result<(), Fail> {
    let provider = Provider::from_env().ok_or_else(unavailable)?;
    let body = call.body(true);
    let model = body["model"].as_str().unwrap_or_default().to_owned();
    let mut used = None;
    let mut said = 0usize;
    let done = pieces(&provider, &body, &call, |value| {
        used = usage_of(value).or(used);
        match value["choices"][0]["delta"]["content"].as_str().filter(|piece| !piece.is_empty()) {
            Some(piece) => {
                said += js::len(piece);
                hear(piece)
            }
            None => true,
        }
    })
    .await;
    // About four letters a token where the provider did not say.
    let guess = |letters: usize| letters.div_ceil(4) as i64;
    let asked: usize = call.messages.iter().map(|(_, content)| js::len(content)).sum();
    let used = used.unwrap_or(Usage { input: guess(asked), output: guess(said), cached: 0 });
    meter(app, &call, &model, used, done.is_ok()).await;
    done.map_err(|error| {
        eprintln!("[ai] {} stream failed: {error:?}", call.task);
        unavailable()
    })
}

/// Each `data:` line of a streamed answer.
async fn pieces(
    provider: &Provider,
    body: &Value,
    call: &Call<'_>,
    mut each: impl FnMut(&Value) -> bool,
) -> Result<(), Fail> {
    let mut answer = post(provider, body, call).await?.into_body();
    let mut waiting = BytesMut::new();
    loop {
        let frame = tokio::time::timeout(call.timeout, answer.frame()).await.map_err(Fail::broke)?;
        let Some(frame) = frame else { return Ok(()) };
        let Ok(data) = frame.map_err(Fail::broke)?.into_data() else { continue };
        waiting.extend_from_slice(&data);
        if waiting.len() > 1 << 20 {
            return Err(Fail::broke("a line without an end"));
        }
        while let Some(end) = waiting.iter().position(|byte| *byte == b'\n') {
            let line = waiting.split_to(end + 1);
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else { continue };
            if data == "[DONE]" {
                return Ok(());
            }
            if let Ok(value) = serde_json::from_str::<Value>(data)
                && !each(&value)
            {
                return Ok(());
            }
        }
    }
}

/// A member's month in millionths of a dollar (`MONTHLY_BUDGET_MICROS`).
pub fn monthly_budget(tier: Tier) -> i64 {
    match tier {
        Tier::Free => 250_000,
        Tier::Starter => 2_000_000,
        Tier::Pro => 10_000_000,
        Tier::Enterprise => 50_000_000,
    }
}

/// `assertAiBudget`: 402 once the month is spent. **Before the model is asked.** As in Node, it lets through when the
/// ledger cannot be read.
pub async fn assert_budget(app: &App, member: &str) -> Result<(), Fail> {
    let spent = async {
        let sql = r#"select coalesce(sum("costMicros"), 0)::bigint from ai_usage
            where "userId" = $1 and "createdAt" >= date_trunc('month', now()) and task not like 'vibe%'"#;
        let spent: i64 = app.db.one("ai.spent", sql, &[&member]).await?.map_or(0, |row| row.get(0));
        let month = String::from_utf8_lossy(&js::stringify(&At::now())?).trim_matches('"').get(..7).map(str::to_owned);
        let sql =
            r#"select coalesce(sum("aiMicros"), 0)::bigint from compute_grant where "userId" = $1 and month = $2"#;
        // What was bought counts for nothing while it cannot be read.
        let bought: i64 =
            app.db.one("ai.bought", sql, &[&member, &month]).await.ok().flatten().map_or(0, |row| row.get(0));
        let limit = monthly_budget(entitle::tier(app, member).await?) + bought;
        Ok::<_, Fail>((limit, spent))
    };
    match spent.await {
        Ok((limit, spent)) if spent >= limit => {
            let mut reply = Reply::empty(402).header(header::CONTENT_TYPE, "application/json");
            reply.body = format!(
                r#"{{"error":"You've used this month's AI allowance","code":"AI_BUDGET_EXCEEDED","detail":{{"limit":{limit},"spent":{spent}}}}}"#
            )
            .into();
            Err(Fail::Thrown(Box::new(reply)))
        }
        Ok(_) => Ok(()),
        Err(error) => {
            eprintln!("[ai] budget check failed, allowing through: {error:?}");
            Ok(())
        }
    }
}

/// Takes one of a bucket under Node's key `{prefix}:{rest}`, the number as it is. The seconds to wait if it is spent.
async fn take(app: &App, prefix: &'static str, rest: &str, most: f64, seconds: u64) -> Option<u64> {
    let limit = Limit::new(prefix, most, seconds * 1000).exact();
    let refused = app.limiter.check(&limit, rest).await?;
    let wait = refused.headers.get(header::RETRY_AFTER).and_then(|value| value.to_str().ok());
    Some(wait.and_then(|wait| wait.parse().ok()).unwrap_or(seconds).max(1))
}

/// `takeGlobalAiUnit`: one of the site's allowance for a feature that anybody can reach. The minute goes first, so that
/// a burst that is turned away spends none of the day. The seconds to wait if there is none.
pub async fn take_global(app: &App, prefix: &'static str, a_minute: f64, a_day: f64) -> Option<u64> {
    match take(app, prefix, "global:minute", a_minute, 60).await {
        Some(wait) => Some(wait),
        None => take(app, prefix, "global:day", a_day, 86_400).await,
    }
}

/// `aiQuotaExceeded`: the member's bucket and the site's two, taken together. The seconds to wait if one is spent.
pub async fn quota(
    app: &App,
    member: &str,
    prefix: &'static str,
    per_member: f64,
    a_minute: f64,
    a_day: f64,
) -> Option<u64> {
    let own = format!("user:{member}");
    let (own, minute, day) = tokio::join!(
        take(app, prefix, &own, per_member, 60),
        take(app, prefix, "global:minute", a_minute, 60),
        take(app, prefix, "global:day", a_day, 86_400)
    );
    own.into_iter().chain(minute).chain(day).max()
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// A model on this machine that says `reply` once.
    async fn fake(reply: &'static str) -> Provider {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = vec![0; 8192];
            let n = stream.read(&mut asked).await.unwrap();
            assert!(String::from_utf8_lossy(&asked[..n]).starts_with("POST /v1/chat/completions"));
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", reply.len());
            stream.write_all(format!("{head}{reply}").as_bytes()).await.unwrap();
        });
        Provider::new(&base, "k")
    }

    #[tokio::test]
    async fn an_answer_and_what_it_used() {
        let provider = fake(
            r#"{"choices":[{"message":{"content":" hi "}}],"usage":{"prompt_tokens":10,"completion_tokens":2,"prompt_cache_hit_tokens":4}}"#,
        )
        .await;
        let (words, used, model) = ask(&provider, &Call::new("s".into(), "u".into(), 5, 0.0)).await.unwrap();
        assert_eq!(
            (words.as_str(), used, model.as_str()),
            ("hi", Usage { input: 10, output: 2, cached: 4 }, "deepseek-flash")
        );
        assert_eq!(cost(&model, used), 5);
    }

    #[tokio::test]
    async fn a_streamed_answer_comes_in_pieces() {
        let provider = fake("data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"b\"}}]}\n\ndata: [DONE]\n\n").await;
        let call = Call::new("s".into(), "u".into(), 5, 0.0);
        let mut heard = String::new();
        pieces(&provider, &call.body(true), &call, |value| {
            heard.push_str(value["choices"][0]["delta"]["content"].as_str().unwrap_or_default());
            true
        })
        .await
        .unwrap();
        assert_eq!(heard, "ab");
    }
}
