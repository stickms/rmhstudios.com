//! The engine is the TypeScript one: `pnpm games:traces rmhcharacters 2000` plays that many games in both.

use std::fmt;
use std::path::Path;

use rmhcharacters::engine::types::*;
use rmhcharacters::engine::value::Value;
use rmhcharacters::engine::{
    dnd5e as d5, factory, formats, party, party_summary, pending, pf2e as p2, recommend, rest, rolls, summary,
};
use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! obj {
    ($($name:literal : $value:expr),* $(,)?) => {
        Value::Obj(vec![$(($name.to_owned(), Value::from($value))),*])
    };
}

/// Any JSON, read by `serde_json` (the trace) and by `kit::json` (the last state again).
struct Doc(Value);

impl<'de> Deserialize<'de> for Doc {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Doc;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_str<E>(self, text: &str) -> Result<Doc, E> {
                Ok(Doc(Value::parse(text).expect("JSON")))
            }
            fn visit_newtype_struct<D: Deserializer<'de>>(self, from: D) -> Result<Doc, D::Error> {
                let value = serde_json::Value::deserialize(from)?;
                Ok(Doc(Value::parse(&value.to_string()).expect("JSON")))
            }
        }
        from.deserialize_newtype_struct("$kit::json::Raw", Either)
    }
}

impl Serialize for Doc {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(to)
    }
}

impl fmt::Debug for Doc {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0.text())
    }
}

/// The clock, ids and dice of one act, as `trace.ts` fixes them.
struct Fixed {
    seed: u64,
    ids: u32,
    state: u32,
}

impl Fixed {
    fn new(seed: u64) -> Self {
        Self { seed, ids: 0, state: (seed as u32).max(1) }
    }
}

impl Env for Fixed {
    fn now(&self) -> f64 {
        1_700_000_000_000.0 + self.seed as f64
    }
    fn word(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }
    fn new_id(&mut self) -> String {
        self.ids += 1;
        format!("id-{}-{}", self.seed, self.ids - 1)
    }
}

fn of(value: &impl Serialize) -> Value {
    Value::parse(&kit::json::write(value).expect("JSON")).expect("JSON")
}

fn derived(c: &Character) -> Value {
    let mut out: Vec<(&str, Value)> =
        vec![("pending", of(&pending::pending(c))), ("summary", of(&party_summary::party_summary(c)))];
    match c {
        Character::Dnd5e(c) => {
            let data = rmhcharacters::engine::data::dnd5e();
            let casters: Vec<Value> = d5::casters(c)
                .iter()
                .map(|k| {
                    obj! {
                        "classId": k.class_id.clone(), "name": k.name.clone(), "level": k.level,
                        "ability": k.ability.word(), "saveDc": k.save_dc, "attack": k.attack,
                        "cantrips": k.cantrips, "prepared": k.prepared, "list": k.casting.list.0,
                    }
                })
                .collect();
            out.extend([
                ("scores", Json::write(&d5::ability_scores(c)).unwrap_or_default()),
                ("level", d5::total_level(c).into()),
                ("cost", of(&d5::point_buy_cost(&c.base_abilities))),
                ("saves", of(&d5::save_proficiencies(c))),
                ("skills", of(&d5::skill_lines(c))),
                ("hp", d5::max_hp(c).into()),
                ("hitDice", of(&d5::hit_dice(c))),
                ("ac", of(&d5::armor_class(c))),
                ("speed", d5::speed(c).into()),
                ("initiative", d5::initiative(c).into()),
                ("casters", Value::Arr(casters)),
                ("slots", of(&d5::spell_slots(c))),
                ("pact", of(&d5::pact_slots(c))),
                ("maxSpell", d5::max_spell_level(c).into()),
                ("always", of(&d5::always_prepared_spells(c))),
                ("attacks", of(&d5::attacks(c))),
                ("features", of(&d5::features(c))),
                ("resources", of(&d5::resources(c))),
                ("tracked", of(&rest::trackable_resources(c))),
                ("used", of(&Json::write(&rest::clamp_resources_used(c)).unwrap_or_default())),
                ("left", of(&rest::hit_dice_left(c))),
                ("previews", Value::Arr(data.classes.iter().map(|k| of(&d5::preview_level_up(c, &k.id))).collect())),
                (
                    "multi",
                    data.classes
                        .iter()
                        .filter(|k| d5::meets_multiclass(c, k))
                        .map(|k| k.id.0)
                        .collect::<Vec<_>>()
                        .into(),
                ),
                (
                    "feats",
                    d5::eligible_feats(c, &["general", "epic-boon", "origin"])
                        .iter()
                        .map(|f| f.id.0)
                        .collect::<Vec<_>>()
                        .into(),
                ),
                ("asiSlots", of(&d5::asi_slots(c))),
                ("issues", of(&d5::validate(c))),
            ]);
        }
        Character::Pf2e(c) => {
            let slots = p2::feat_slots(c, c.level);
            let eligible: Vec<Value> = slots
                .iter()
                .map(|s| p2::eligible_feats(c, s).iter().map(|f| f.id.0).collect::<Vec<_>>().into())
                .collect();
            out.extend([
                ("mods", Json::write(&p2::attribute_mods(c)).unwrap_or_default()),
                ("partial", of(&p2::partial_boosts(c))),
                ("skills", of(&p2::skill_lines(c))),
                ("hp", p2::max_hp(c).into()),
                ("fortitude", of(&p2::save(c, "fortitude"))),
                ("reflex", of(&p2::save(c, "reflex"))),
                ("will", of(&p2::save(c, "will"))),
                ("perception", of(&p2::perception(c))),
                ("classDc", of(&p2::class_dc(c))),
                ("ac", of(&p2::armor_class(c))),
                ("speed", p2::speed(c).into()),
                ("bulk", of(&p2::bulk(c))),
                ("strikes", of(&p2::strikes(c))),
                ("casting", of(&p2::spellcasting(c))),
                ("focus", p2::focus_points_max(c).into()),
                ("slots", of(&slots)),
                ("increases", of(&p2::skill_increase_levels(c, c.level))),
                ("eligible", Value::Arr(eligible)),
                ("preview", of(&p2::preview_level_up(c))),
                ("issues", of(&p2::validate(c))),
            ]);
        }
    }
    Value::Obj(out.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn export(c: &Character, format: &Value, env: &mut Fixed) -> Result<formats::ExportFile, &'static str> {
    let format = kit::json::read(&format.text()).expect("a format");
    formats::export_character(c, format, env)
}

fn error(message: &str) -> Value {
    obj! { "error": message }
}

fn after(state: &Doc, act: &Doc) -> Option<Doc> {
    let act = &act.0;
    let env = &mut Fixed::new(act.get("seed").num().expect("a seed") as u64);
    let c = Character::read(state.0.get("c"));
    let kept = state.0.get("c").clone();
    let done = |out: Value, c: Value| Some(Doc(obj! { "c": c, "out": out }));
    let keep = |out: Value| done(out, kept.clone());
    let has = |name: &str| act.has(name);
    if has("new") {
        let system = GameSystem::from_word(act.get("new").str()?)?;
        return done(Value::Null, factory::new_character(system, env).to_value());
    }
    if has("normalize") {
        let next = factory::normalize_character(act.get("normalize"), env)?;
        return done(Value::Null, next.to_value());
    }
    if has("import") {
        return match formats::import_text(act.get("import").str()?, env) {
            Ok(result) => {
                let existing: Vec<Character> = c.into_iter().collect();
                let all = formats::dedupe_ids(result.characters, &existing, env);
                let first = all.first()?.to_value();
                let all: Vec<Value> = all.iter().map(Character::to_value).collect();
                done(obj! { "source": result.source, "all": Value::Arr(all) }, first)
            }
            Err(message) => keep(error(message)),
        };
    }
    if has("free") {
        return match rolls::roll_free(act.get("free").str()?, &mut || env.word()) {
            Ok(o) => keep(obj! { "outcome": of(&o), "text": rolls::format_outcome(&o, "tired") }),
            Err(e) => keep(error(e.word())),
        };
    }
    if has("d20") {
        let opts: rolls::D20Options = kit::json::read(&act.get("d20").text())?;
        let o = rolls::roll_d20(opts, &mut || env.word());
        return keep(obj! { "outcome": of(&o), "text": rolls::format_outcome(&o, "tired") });
    }
    if has("damage") {
        let d = act.get("damage");
        let (critical, double) = (d.get("critical").bool()?, d.get("double").bool()?);
        let o = rolls::roll_damage(d.get("text").str()?, critical, double, &mut || env.word())?;
        return keep(obj! { "outcome": of(&o), "text": rolls::format_outcome(&o, "") });
    }
    let c = c?;
    if has("derive") {
        return keep(derived(&c));
    }
    if has("export") {
        return match export(&c, act.get("export"), env) {
            Ok(f) => {
                let body =
                    if f.mime == "application/json" { Value::parse(&f.body).expect("JSON") } else { f.body.into() };
                keep(obj! { "filename": f.filename, "mime": f.mime, "body": body })
            }
            Err(message) => keep(error(message)),
        };
    }
    if has("back") {
        let f = match export(&c, act.get("back"), env) {
            Ok(f) => f,
            Err(message) => return keep(error(message)),
        };
        let mut body = f.body;
        if act.get("bare").bool() == Some(true)
            && f.mime == "application/json"
            && let Some(Value::Obj(mut json)) = Value::parse(&body)
        {
            json.retain(|(k, _)| k != "flags");
            body = Value::Obj(json).text();
        }
        return match formats::import_text(&body, env) {
            Ok(result) => done(obj! { "source": result.source }, result.characters.first()?.to_value()),
            Err(message) => keep(error(message)),
        };
    }
    if has("bundle") {
        return keep(Value::parse(&formats::roster_bundle(&[c.clone(), c]).body).expect("JSON"));
    }
    if has("sheet") {
        return keep(summary::advisor_sheet(&c).into());
    }
    if has("ask") {
        let req: party::SheetRequest = kit::json::read(&act.get("ask").text())?;
        let label = party::label_for(&req);
        let parsed = of(&party::parse_label(&label));
        return keep(obj! {
            "modifier": party::modifier_for(&c, &req),
            "damage": party::damage_text_for(&c, &req),
            "label": label,
            "parsed": parsed,
        });
    }
    if has("advice") {
        let rec: recommend::Recommendation = kit::json::read(&act.get("advice").text())?;
        let found = recommend::resolve_recommendation(&rec, &c);
        let next = if found.action.is_some() { recommend::apply(&rec, &c, env) } else { c };
        return done(of(&found), next.to_value());
    }
    let Character::Dnd5e(c) = c else { return None };
    if has("long") {
        return done(Value::Null, Character::from(rest::apply_long_rest(&c)).to_value());
    }
    if has("short") {
        let input = act.get("short");
        let spent: Vec<(i32, i32)> = input
            .get("spent")
            .arr()
            .iter()
            .map(|p| Some((p.arr().first()?.num()? as i32, p.arr().get(1)?.num()? as i32)))
            .collect::<Option<_>>()?;
        let healing = input.get("healing").num()? as i32;
        let chosen =
            Value::Obj(rest::spendable(&c, &spent).iter().map(|(die, n)| (die.to_string(), (*n).into())).collect());
        let next = rest::apply_short_rest(&c, &rest::ShortRestInput { spent, healing });
        return done(chosen, Character::from(next).to_value());
    }
    if has("uses") {
        let at = act.get("uses").get("at").num()? as usize;
        let left = act.get("uses").get("left").num()? as i32;
        let r = rest::trackable_resources(&c).into_iter().nth(at)?;
        let next = rest::set_uses_left(&c, &r, left);
        return done(rest::uses_left(&next, &r).into(), Character::from(next).to_value());
    }
    None
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, after);
}

/// What the server stored is written as it was read, names this program does not know included.
#[test]
fn a_character_keeps_what_it_does_not_know() {
    let text = r#"{"system":"pf2e","id":"a","newThing":{"b":[1,null,"x"]},"boosts":{"class":null,"later":2},"inventory":[{"id":"i","quantity":1.5,"charm":true}]}"#;
    let c: Character = kit::json::read(text).expect("a character");
    let again = Value::parse(&kit::json::write(&c).expect("JSON")).expect("JSON");
    assert_eq!(again.get("newThing").text(), r#"{"b":[1,null,"x"]}"#);
    assert_eq!(again.get("boosts").get("later").num(), Some(2.0));
    assert!(again.get("boosts").has("class"));
    assert_eq!(again.get("inventory").arr()[0].get("charm").bool(), Some(true));
    assert!(!again.has("portrait"));
}
