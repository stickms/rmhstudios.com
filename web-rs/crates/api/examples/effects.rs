//! Runs what an endpoint would call, for `testing/integration/rust-effects.test.ts`, which does the same with the
//! TypeScript and compares the rows. Takes `{ notices, steps }` on standard input: the calls of one step run at once.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use site_api::coins::{self, Kind, Move};
use site_api::notify::{self, Category, Notice, Param, Preview, Type};
use site_api::{Api, App, Build, Security};
use site_api::{mail, push, webhooks};

type Headers = std::collections::BTreeMap<String, String>;

fn text<'a>(call: &'a Value, name: &str) -> Option<&'a str> {
    call.get(name).and_then(Value::as_str)
}

fn number(call: &Value, name: &str) -> i64 {
    call.get(name).and_then(Value::as_i64).unwrap_or(0)
}

fn kind(name: &str) -> Kind {
    [Kind::Tip, Kind::Gift, Kind::Purchase, Kind::Reward, Kind::Admin, Kind::Membership, Kind::Market, Kind::Wager]
        .into_iter()
        .find(|kind| kind.name() == name)
        .expect("a kind of the ledger")
}

fn said(moved: Result<coins::Moved, coins::Error>) -> Value {
    match moved {
        Ok(moved) => json!({ "applied": moved.applied, "replayed": moved.replayed }),
        Err(coins::Error::Insufficient { .. }) => json!({ "error": "INSUFFICIENT_FUNDS" }),
        Err(coins::Error::Invalid(_)) => json!({ "error": "INVALID_AMOUNT" }),
        Err(coins::Error::Fail(site_api::fail::Fail::Thrown(reply))) => {
            let body: Value = serde_json::from_slice(&reply.body).expect("json");
            json!({ "error": body["code"] })
        }
        Err(coins::Error::Fail(fail)) => json!({ "error": format!("{fail:?}") }),
    }
}

async fn call(app: Arc<App>, call: Value) -> Value {
    let user = text(&call, "user").unwrap_or_default();
    let amount = number(&call, "amount");
    let opts = Move {
        kind: text(&call, "type").filter(|_| text(&call, "do") != Some("remove")).map(kind),
        note: text(&call, "note"),
        entity_type: text(&call, "entityType"),
        entity_id: text(&call, "entityId"),
        key: text(&call, "key"),
        to_member: call["toMember"] == true,
    };
    let to = text(&call, "to").unwrap_or_default();
    match text(&call, "do").expect("what to do") {
        "award" => json!(coins::award(&app, user, amount, opts).await),
        "credit" => said(coins::credit_now(&app, user, amount, opts).await),
        "debit" => said(coins::debit_now(&app, user, amount, opts).await),
        "transfer" => said(coins::transfer_now(&app, user, to, amount, number(&call, "fee"), opts).await),
        "topUp" => said(coins::top_up(&app, user, amount, number(&call, "below"), opts).await),
        what @ ("notify" | "dispatch") => {
            let given = &call["notice"];
            let params: Vec<(&str, Param)> = given["params"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, value)| {
                    let value =
                        value.as_str().map_or_else(|| Param::Number(value.as_f64().unwrap_or(0.0)), Param::from);
                    (name.as_str(), value)
                })
                .collect();
            let preview = match (text(given, "key"), text(given, "preview")) {
                (Some(key), _) => Preview::key(key, params),
                (None, Some(words)) => Preview::Text(words),
                (None, None) => Preview::None,
            };
            let types =
                [Type::Like, Type::Comment, Type::Reply, Type::Follow, Type::Mention, Type::Repost, Type::System];
            let categories = [
                Category::Social,
                Category::Replies,
                Category::Follows,
                Category::Economy,
                Category::Events,
                Category::System,
                Category::Messages,
            ];
            let notice = Notice {
                actor: text(given, "actorId"),
                entity: text(given, "entityType").zip(text(given, "entityId")),
                preview,
                link: text(given, "link"),
                group_key: text(given, "groupKey"),
                category: text(given, "category").and_then(|name| categories.into_iter().find(|c| c.name() == name)),
                skip_push: given["skipPush"].as_bool(),
                dedupe_unread: given["dedupeUnread"] == true,
                dedupe_any_actor: given["dedupeAnyActor"] == true,
                conversation: text(given, "conversationKey"),
                addressed: given["addressed"].as_bool(),
                ..Notice::new(
                    text(given, "userId").expect("a recipient"),
                    types.into_iter().find(|t| Some(t.name()) == text(given, "type")).expect("a type"),
                )
            };
            if what == "notify" {
                json!(notify::create(&app, &notice).await)
            } else {
                notify::dispatch(&app, &notice, call["critical"] == true).await;
                Value::Null
            }
        }
        // What a device would get: the sealed body and the line that says who sends it.
        "seal" => {
            let said = |name| text(&call, name).unwrap_or_default();
            let vapid = push::Vapid::new(said("public"), said("private"), said("subject")).expect("a key pair");
            let body = push::seal(said("p256dh"), said("auth"), said("payload").as_bytes()).expect("sealed");
            let line = vapid.authorization(said("audience"), site_api::js::At::now()).expect("signed");
            json!({ "body": body, "authorization": line })
        }
        "mail" | "batch" => {
            let headers = |mail: &Value| serde_json::from_value::<Headers>(mail["headers"].clone()).ok();
            let mails = call["mails"].as_array().cloned().unwrap_or_default();
            let kept: Vec<Option<Headers>> = mails.iter().map(headers).collect();
            let built: Vec<mail::Mail<'_>> = mails
                .iter()
                .zip(&kept)
                .map(|(one, headers)| mail::Mail {
                    to: text(one, "to").unwrap_or_default(),
                    subject: text(one, "subject").unwrap_or_default(),
                    html: text(one, "html").unwrap_or_default(),
                    text: text(one, "text"),
                    headers: headers.as_ref(),
                })
                .collect();
            if call["do"] == "batch" {
                json!(mail::send_batch(&built).await)
            } else if let Some(dedupe) = text(&call, "dedupeKey") {
                let kind = match text(&call, "kind") {
                    Some("security") => mail::Delivery::Security,
                    Some("digest") => mail::Delivery::Digest,
                    Some("campaign") => mail::Delivery::Campaign,
                    _ => mail::Delivery::Service,
                };
                let sent = mail::send_once(&app, user, kind, dedupe, &built[0]).await;
                json!(format!("{sent:?}").to_lowercase())
            } else {
                json!(mail::send(&built[0]).await)
            }
        }
        "emit" => {
            webhooks::emit(&app, user, text(&call, "event").unwrap_or_default(), &call["data"]).await;
            Value::Null
        }
        "deliverTo" => {
            let of = |name| text(&call, name).unwrap_or_default();
            let sent = webhooks::deliver_to(&app, of("endpoint"), of("event"), &call["data"], None).await;
            json!(sent.expect("asked").is_some())
        }
        "remove" => {
            let types =
                [Type::Like, Type::Comment, Type::Reply, Type::Follow, Type::Mention, Type::Repost, Type::System];
            let kind = types.into_iter().find(|t| Some(t.name()) == text(&call, "type")).expect("a type");
            let of = |name| text(&call, name).unwrap_or_default();
            notify::remove(&app, user, of("actor"), kind, of("entityType"), of("entityId")).await;
            Value::Null
        }
        other => panic!("no call {other}"),
    }
}

#[tokio::main]
async fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("input");
    let mut input: Value = serde_json::from_str(&input).expect("json");
    let notices = serde_json::from_value(input["notices"].take()).expect("notices");
    let security = Security { enforced: String::new(), report_only: String::new(), reporting_endpoints: String::new() };
    let api = Api::open(Build { notices, ..Build::default() }, &security).expect("the API opens");
    api.start();
    // For Redis to be there, as it is in a server that has been up.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut results = Vec::new();
    for step in input["steps"].as_array().cloned().unwrap_or_default() {
        let calls = step.as_array().cloned().unwrap_or_default();
        let running: Vec<_> = calls.into_iter().map(|one| tokio::spawn(call(api.app().clone(), one))).collect();
        let mut said = Vec::new();
        for one in running {
            said.push(one.await.expect("no panic"));
        }
        results.push(Value::Array(said));
    }
    site_api::settled().await;
    println!("{}", Value::Array(results));
}
