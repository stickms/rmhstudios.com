//! What the HUD says of a match (`compare/state.ts`).

mod common;
#[path = "common/hud.rs"]
mod hud;

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;

use common::{compare, json};
use hud::{list, num, text, yes};
use serde_json::{Value, json};
use source_formats::math::{QAngle, Vec3};
use source_sim::events::*;
use source_sim::game::data::{UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS};
use source_sim::game::items::attributes::{Attribute, AttributeSet};
use source_sim::net::snapshot::NetValue;
use tf2_client::hud::project::Lens;
use tf2_client::hud::{
    self as h, Around, Entity, Held, Items, Log, Name, Record, Score, Source, View, Worn, adapt, meters, state,
};

struct Fields(HashMap<String, NetValue>);
impl Record for Fields {
    fn field(&self, name: &str) -> Option<&NetValue> {
        self.0.get(name)
    }
}
fn fields(of: &Value) -> Fields {
    let value = |value: &Value| match value {
        Value::Bool(on) => NetValue::Bool(*on),
        Value::String(text) => NetValue::Str(text.as_str().into()),
        other => NetValue::Num(num(other)),
    };
    Fields(of.as_object().into_iter().flatten().map(|(key, it)| (key.clone(), value(it))).collect())
}

struct Known<'a>(&'a Value);
fn attributes(of: &Value) -> AttributeSet {
    let one = |one: &Value| Attribute { class: text(&one[0]).into(), value: num(&one[1]), op: num(&one[2]) as i32 };
    AttributeSet { all: list(of).iter().map(one).collect() }
}
impl Items for Known<'_> {
    fn held(&self, defindex: i32, class: i32) -> Option<Held> {
        let of = self.0["held"].get(format!("{defindex}:{class}"))?;
        let name = text(&of[0]);
        let script = WEAPON_SCRIPTS.get(name).or_else(|| UNLOCK_WEAPON_SCRIPTS.get(name)).unwrap();
        let max_clip = of[1].as_f64().unwrap_or(script.clip_size);
        Some(Held { script, max_clip, attributes: Cow::Owned(attributes(&of[2])) })
    }
    fn name(&self, defindex: i32) -> Option<Cow<'_, str>> {
        self.0["names"].get(defindex.to_string())?.as_str().map(Cow::Borrowed)
    }
    fn worn(&self, items: &str, class: i32) -> Vec<Worn> {
        let of = self.0["worn"].get(format!("{items}:{class}")).and_then(Value::as_array);
        let one = |one: &Value| Worn { class: text(&one[0]).into(), attributes: attributes(&one[1]) };
        of.into_iter().flatten().map(one).collect()
    }
    fn primary(&self, items: &str) -> Option<i32> {
        self.0["primary"].get(items)?.as_i64().map(|id| id as i32)
    }
}

fn vec3(of: &Value) -> Vec3 {
    Vec3 { x: num(&of["x"]), y: num(&of["y"]), z: num(&of["z"]) }
}
fn word(of: &Value) -> &'static str {
    const ALL: &[&str] = &[
        "captured",
        "blocked",
        "start",
        "pickup",
        "defended",
        "dropped",
        "returned",
        "text",
        "announce",
        "center",
        "alert",
        "training",
        "applied",
        "pending",
        "refused",
        "stalemate",
        "win",
        "destroyed",
        "built",
    ];
    ALL.iter().find(|one| **one == text(of)).unwrap()
}
fn event(of: &Value) -> SimEvent {
    let id = |key: &str| num(&of[key]) as i32;
    let maybe = |key: &str| of[key].as_i64().map(|id| id as i32);
    let words = |key: &str| of[key].as_str().map(str::to_owned);
    let recipients = Recipients { team: maybe("team"), ..Recipients::default() };
    match text(&of["type"]) {
        "death" => SimEvent::Death(DeathEvent {
            victim: id("victim"),
            attacker: id("attacker"),
            assister: id("assister"),
            weapon: words("weapon").unwrap(),
            weapon_def_index: id("weaponDefIndex"),
            crit: id("crit"),
            custom_kill: id("customKill"),
            damage_type: id("damageType") as u32,
            death_flags: id("deathFlags") as u32,
            ..DeathEvent::default()
        }),
        "damage" => SimEvent::Damage(DamageEvent {
            victim: id("victim"),
            attacker: id("attacker"),
            amount: num(&of["amount"]),
            crit: id("crit"),
            pos: vec3(&of["pos"]),
            ..DamageEvent::default()
        }),
        "object" => SimEvent::Object(ObjectEvent {
            kind: word(&of["kind"]),
            object: 5,
            object_type: id("objectType"),
            owner: id("owner"),
            attacker: maybe("attacker"),
            assister: maybe("assister"),
            weapon: words("weapon"),
        }),
        "capture" => SimEvent::Capture(CaptureEvent {
            kind: word(&of["kind"]),
            point: 1,
            point_name: words("pointName").unwrap(),
            team: id("team"),
            cappers: list(&of["cappers"]).iter().map(|id| num(id) as i32).collect(),
        }),
        "flag" => {
            SimEvent::Flag(FlagEvent { kind: word(&of["kind"]), player: id("player"), team: id("team"), flag: 61 })
        }
        "chat" => SimEvent::Chat(ChatEvent { recipients, from: id("from"), text: words("text").unwrap() }),
        "hud" => SimEvent::Hud(HudEvent {
            recipients,
            kind: word(&of["kind"]),
            key: words("key").unwrap(),
            params: of["params"].as_array().into_iter().flatten().map(|one| text(one).to_owned()).collect(),
            hold_time: of["holdTime"].as_f64(),
        }),
        "voice" => SimEvent::Voice { player: id("player"), line: words("line").unwrap() },
        "loadout" => SimEvent::Loadout(LoadoutEvent {
            recipients: Recipients::default(),
            player: id("player"),
            class: 3,
            status: word(&of["status"]),
            reason: words("reason"),
        }),
        "spawn" => SimEvent::Spawn { player: id("player"), team: 2, class: 1 },
        _ => SimEvent::Round(RoundEvent {
            kind: word(&of["kind"]),
            state: 4,
            reason: maybe("reason"),
            full_round: of["fullRound"].as_bool(),
            ..RoundEvent::default()
        }),
    }
}

/// As `bare` of `compare/state.ts`.
fn bare(of: Value) -> Value {
    match of {
        Value::Array(all) => all.into_iter().map(bare).collect(),
        Value::Object(all) => {
            let is = |value: &Value| {
                !matches!(value, Value::Null | Value::Bool(false)) && value.as_array().is_none_or(|all| !all.is_empty())
            };
            Value::Object(all.into_iter().filter(|(_, it)| is(it)).map(|(key, it)| (key, bare(it))).collect())
        }
        other => other,
    }
}

fn round(ask: &Value) -> Value {
    let (mut log, mut beeps, items) = (Log::default(), meters::Beeps::default(), Known(ask));
    let local = num(&ask["local"]) as i32;
    let mut got = Vec::new();
    for step in list(&ask["steps"]) {
        let of = &step["source"];
        let own = of["localPlayer"].is_object().then(|| fields(&of["localPlayer"]));
        let rules = of["rules"].is_object().then(|| fields(&of["rules"]));
        let weapons: Vec<_> =
            list(&of["localWeapons"]).iter().map(|one| (num(&one["slot"]) as i32, fields(&one["record"]))).collect();
        let weapons: Vec<(i32, &dyn Record)> = weapons.iter().map(|(slot, of)| (*slot, of as &dyn Record)).collect();
        let records: Vec<_> = list(&of["entities"]).iter().map(|one| fields(&one["record"])).collect();
        let entities: Vec<_> = list(&of["entities"])
            .iter()
            .zip(&records)
            .map(|(one, record)| Entity { id: num(&one["id"]) as i32, kind: text(&one["type"]), record })
            .collect();
        let by_id = |of: &Value| of.as_object().unwrap().clone().into_iter().map(|(id, it)| (id.parse().unwrap(), it));
        let name = |of: Value| Name { name: text(&of["name"]).to_owned(), bot: yes(&of["bot"]) };
        let names = by_id(&of["names"]).map(|(id, it)| (id, name(it))).collect();
        let score = |of: Value| Score {
            score: num(&of["score"]),
            kills: num(&of["kills"]),
            deaths: num(&of["deaths"]),
            assists: num(&of["assists"]),
            ping_ms: num(&of["pingMs"]),
            dominating: of["dominating"].as_f64().unwrap_or(0.0),
            stats: of["stats"].as_array().map(|all| all.iter().map(num).collect()),
        };
        let scores = by_id(&of["scores"]).map(|(id, it)| (id, score(it))).collect();
        let source = Source {
            curtime: num(&of["curtime"]),
            local,
            player: own.as_ref().map(|own| own as &dyn Record),
            weapons: &weapons,
            rules: rules.as_ref().map(|rules| rules as &dyn Record),
            entities: &entities,
            names: &names,
            scores: &scores,
            map: "cp_x",
            server: of["server"].as_str(),
            map_ends_at: num(&of["mapEndsAt"]),
            view: of["view"]
                .is_object()
                .then(|| View { origin: vec3(&of["view"]["origin"]), yaw: num(&of["view"]["yaw"]) }),
            items: &items,
        };
        let now = num(&step["now"]);
        let count = Cell::new(0);
        // Where a player stands is asked of the whole record there, sent or not.
        let place = |id: i32| {
            let of = step["places"].get(id.to_string())?;
            Some(vec3(of))
        };
        let around = Around {
            now,
            local,
            who: &|id| adapt::someone(&source, id),
            place: &place,
            eye: step["eye"].is_object().then(|| vec3(&step["eye"])),
            sees: &|at| at.x + at.z > 0.0,
            chance: &|| {
                count.set(count.get() + 1);
                if count.get() % 2 == 0 { 0.9 } else { 0.2 }
            },
        };
        for one in list(&step["events"]) {
            log.on(&event(one), &around);
        }
        let state = h::state(&source, &mut log, now, true, 60.0);
        // It reads back as it was written.
        assert_eq!(serde_json::from_value::<h::State>(json(&state)).unwrap(), state);
        let calls: Vec<_> = log.calls.iter().map(|call| json!({ "player": call.player, "at": call.at })).collect();
        let heard = state.local.as_ref().map(|it| beeps.heard(it.id, it.alive, &it.meters.items)).unwrap_or_default();
        got.push(json!([bare(json(&state)), calls, heard]));
        if yes(&step["reset"]) {
            log.reset();
        }
    }
    json!(got)
}

fn sums(ask: &Value) -> Value {
    let angles = vec3(&ask["angles"]);
    let angles = QAngle { x: angles.x, y: angles.y, z: angles.z };
    let lens = Lens { eye: vec3(&ask["eye"]), angles, fov: 75.0, aspect: 1.6 };
    let (color, sfx) = h::caption_style(text(&ask["raw"]));
    let [seconds, health, most] = ["seconds", "health", "most"].map(|key| num(&ask[key]));
    json!([
        lens.spot(vec3(&ask["p"])),
        state::clock(seconds),
        state::is_low(health, most),
        state::max_buffed(most),
        { "color": color, "sfx": sfx },
        h::project::CALL_SECONDS,
    ])
}

#[test]
fn the_hud_says_what_the_typescript_says() {
    compare("state", |ask| if ask["steps"].is_array() { round(ask) } else { sums(ask) });
}
