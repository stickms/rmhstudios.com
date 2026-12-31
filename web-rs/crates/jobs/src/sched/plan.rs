//! What the Node workers do to the queues and schedules as they start (`server/jobs/index.ts` and the ladder and Med
//! Schools workers), for this environment. `plan.json` is their calls with everything switched on and nothing set;
//! `rust-jobs-scheduler.test.ts` holds both to what Node calls.

use serde_json::{Value, json};

/// One call Node makes of pg-boss.
pub enum Call {
    Create { queue: String, options: Value },
    Schedule { queue: String, cron: String, options: Value },
    Unschedule(String),
    Delete(String),
}

impl Call {
    pub fn as_json(&self) -> Value {
        match self {
            Call::Create { queue, options } => json!(["create", queue, options]),
            Call::Schedule { queue, cron, options } => json!(["schedule", queue, cron, {}, options]),
            Call::Unschedule(queue) => json!(["unschedule", queue]),
            Call::Delete(queue) => json!(["delete", queue]),
        }
    }
}

/// Crons whose feature was deleted (`RETIRED_QUEUES`).
const RETIRED: [&str; 1] = ["pf2ecal.reminder"];

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

fn set(env: Env, name: &str) -> Option<String> {
    env(name).filter(|value| !value.is_empty())
}

/// Go's `ParseDuration`, in milliseconds (`server/discord-bot/config.ts`).
fn duration(text: &str) -> Option<f64> {
    let text = text.trim();
    let (sign, mut rest) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    if rest == "0" {
        return Some(0.0);
    }
    if rest.is_empty() {
        return None;
    }
    let mut total = 0.0;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        let (number, after) = rest.split_at(digits);
        let units =
            [("ns", 1e-6), ("us", 1e-3), ("µs", 1e-3), ("μs", 1e-3), ("ms", 1.0), ("s", 1e3), ("m", 6e4), ("h", 3.6e6)];
        let (unit, ms) = units.into_iter().find(|(unit, _)| after.starts_with(unit))?;
        total += number.parse::<f64>().ok()? * ms;
        rest = after.strip_prefix(unit)?;
    }
    Some(sign * total)
}

/// `cronEvery` of the Discord bot.
fn every(env: Env, name: &str, fallback: f64, offset: i64) -> String {
    let ms = set(env, name).and_then(|text| duration(&text)).unwrap_or(fallback);
    let ms = if ms > 0.0 { ms } else { fallback };
    #[allow(clippy::cast_possible_truncation)]
    let minutes = ((ms / 60_000.0).round() as i64).max(1);
    if minutes < 60 {
        let mut step = minutes;
        while 60 % step != 0 {
            step -= 1;
        }
        return match (step, offset % step) {
            (1, _) => "* * * * *".to_owned(),
            (_, 0) => format!("*/{step} * * * *"),
            (_, off) => format!("{off}-59/{step} * * * *"),
        };
    }
    let mut hours = ((minutes + 30) / 60).max(1);
    while 24 % hours != 0 && hours > 1 {
        hours -= 1;
    }
    match hours {
        1 => format!("{} * * * *", offset % 60),
        _ => format!("{} */{hours} * * *", offset % 60),
    }
}

/// `envMillis` of the bot worker: a whole number of milliseconds above zero.
fn millis(env: Env, name: &str) -> Option<i64> {
    let text = set(env, name)?;
    let digits = text.trim();
    let digits = digits.strip_prefix('+').unwrap_or(digits);
    digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse().ok()).flatten().filter(|n| *n > 0)
}

/// `cronForInterval`.
fn for_interval(ms: i64) -> String {
    let minutes = ((ms.saturating_add(30_000)) / 60_000).max(1);
    let hours = ((minutes.saturating_add(30)) / 60).min(24);
    match (minutes, hours) {
        (1, _) => "* * * * *".to_owned(),
        (..60, _) => format!("*/{minutes} * * * *"),
        (_, 24..) => "0 0 * * *".to_owned(),
        (_, 1) => "0 * * * *".to_owned(),
        _ => format!("0 */{hours} * * *"),
    }
}

/// `streakCron`, with the minute of the cron in the plan.
fn streak(env: Env, hourly: &str) -> String {
    let minutes = set(env, "STREAK_REMINDER_INTERVAL_MINUTES")
        .and_then(|text| text.trim().parse::<f64>().ok())
        .filter(|n| n.fract() == 0.0 && *n > 0.0)
        .unwrap_or(60.0);
    let minute = hourly.split(' ').next().unwrap_or("0");
    if minutes < 60.0 {
        return format!("*/{minutes} * * * *");
    }
    let hours = (minutes / 60.0).round().min(24.0);
    if hours <= 1.0 { format!("{minute} * * * *") } else { format!("{minute} */{hours} * * *") }
}

/// `botDisabledReason`, the other way round.
fn discord_runs(env: Env) -> bool {
    let token = set(env, "DISCORD_BOT_TOKEN").or_else(|| set(env, "DISCORD_ACTIVITY_BOT_TOKEN"));
    let allowed = |name: &str| env(name).is_some_and(|list| list.split(',').any(|item| !item.trim().is_empty()));
    let production = env("NODE_ENV").as_deref() == Some("production");
    token.is_some()
        && (production || allowed("DISCORD_BOT_GUILD_ALLOWLIST") || allowed("DISCORD_BOT_CHANNEL_ALLOWLIST"))
}

/// The calls, in Node's order.
pub fn calls(env: Env) -> Result<Vec<Call>, String> {
    let entries: Vec<Value> =
        serde_json::from_str(include_str!("plan.json")).map_err(|why| format!("plan.json: {why}"))?;
    let bot = set(env, "DEEPSEEK_API_KEY").is_some();
    let exchange = bot && set(env, "RMX_INTERNAL_SECRET").is_some();
    let discord = discord_runs(env);
    let mut calls = Vec::new();
    for entry in &entries {
        let text = |key: &str| entry[key].as_str().map(str::to_owned);
        let queue = text("queue").ok_or("plan.json: an entry has no queue")?;
        let options = entry["options"].clone();
        let group = entry["group"].as_str().unwrap_or("");
        match group {
            "streak" if env("STREAK_REMINDER_ENABLED").as_deref() == Some("false") => continue,
            "bot" | "exchange" if (group == "bot" && !bot) || (group == "exchange" && !exchange) => {
                calls.push(Call::Create { queue: queue.clone(), options: json!({ "policy": "exclusive" }) });
                calls.push(Call::Unschedule(queue));
                continue;
            }
            "discord" if !discord => {
                calls.push(Call::Unschedule(queue));
                continue;
            }
            _ => {}
        }
        calls.push(Call::Create { queue: queue.clone(), options });
        let Some(mut cron) = text("cron") else { continue };
        let post = millis(env, "BOT_POST_TICK_MS").unwrap_or(5 * 60_000);
        match queue.as_str() {
            "streak.reminder-sweep" => cron = streak(env, &cron),
            "discord-bot.care-tick" => cron = every(env, "ALEX_TICK_INTERVAL", 600_000.0, 6),
            "discord-bot.watch-flush" => cron = every(env, "DISCORD_WATCH_FLUSH_INTERVAL", 60_000.0, 0),
            "bot-worker.post" => cron = for_interval(post),
            "bot-worker.reply" => cron = for_interval(millis(env, "BOT_REPLY_TICK_MS").unwrap_or(post)),
            "bot-worker.dm" => cron = for_interval(millis(env, "BOT_DM_TICK_MS").unwrap_or(60_000)),
            _ => {}
        }
        if let Some(name) = text("env")
            && let Some(asked) = env(&name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
        {
            cron = asked;
        }
        let options = match &entry["schedule"] {
            Value::Null => json!({ "tz": "UTC" }),
            given => given.clone(),
        };
        calls.push(Call::Schedule { queue, cron, options });
    }
    for queue in RETIRED {
        calls.push(Call::Unschedule(queue.to_owned()));
        calls.push(Call::Delete(queue.to_owned()));
    }
    Ok(calls)
}
