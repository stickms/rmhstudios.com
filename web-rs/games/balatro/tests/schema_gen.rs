//! `src/mp/schema_gen.rs` is `bridge-schema.gen.ts` as Rust. After `pnpm balatro:gen-protocol`, rewrite it with
//! `BALATRO_GEN=1 cargo test -p balatro --test schema_gen`.

use std::fmt::Write as _;

use balatro::mp::value::{Record, Value};

const TS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../features/balatro/engine/mp/bridge-schema.gen.ts");
const RS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/mp/schema_gen.rs");

fn main_block<'a>(ts: &'a str, from: &str, to: &str) -> &'a str {
    let start = ts.find(from).unwrap_or_else(|| panic!("no {from}")) + from.len();
    &ts[start..start + ts[start..].find(to).unwrap()]
}

/// `{ "name": 1, other: 2, }` as pairs.
fn names(block: &str) -> Vec<(String, u64)> {
    block
        .split([',', '\n'])
        .filter_map(|line| {
            let (name, n) = line.rsplit_once(':')?;
            Some((name.trim().trim_matches('"').to_owned(), n.trim().parse().ok()?))
        })
        .collect()
}

fn s(v: &str) -> String {
    format!("{v:?}")
}

fn num(o: &Record<Value>, key: &str) -> Option<f64> {
    o.get(key).map(|v| v.as_f64().unwrap())
}

fn opt_u32(o: &Record<Value>, key: &str) -> String {
    num(o, key).map_or("None".into(), |n| format!("Some({n})"))
}

fn opt_f64(o: &Record<Value>, key: &str) -> String {
    num(o, key).map_or("None".into(), |n| format!("Some({n}.0)"))
}

fn lit(v: &Value) -> String {
    match v {
        Value::Str(v) => format!("L::Str({})", s(v)),
        Value::Num(n) => format!("L::Num({n}.0)"),
        Value::Bool(b) => format!("L::Bool({b})"),
        _ => panic!("literal"),
    }
}

fn pat(source: &str) -> &'static str {
    match source {
        r"^(-?inf|-?\d+(\.\d+)?(e[+-]\d+)?)$" => "Score",
        "^[A-Za-z][A-Za-z0-9_]{0,63}$" => "Key",
        "^[ABCDEFGHJKLMNPQRSTUVWXYZ23456789]{6}$" => "Code",
        "^ruleset_mp_[a-z0-9_]{1,40}$" => "Ruleset",
        "^[A-Z0-9]{1,8}$" => "Seed",
        "^[a-z][a-z0-9_]{0,39}$" => "Layer",
        r"^[0-9a-f]{24}-v\d+$" => "ContentHash",
        r"^(stun|stuns|turn|turns):[^\s]{1,250}$" => "IceUrl",
        other => panic!("a new pattern, write it in schema.rs: {other}"),
    }
}

fn desc(v: &Value) -> String {
    let o = v.as_object().unwrap();
    let list = |key: &str| o.get(key).and_then(Value::as_array).unwrap_or(&[]).to_vec();
    let pairs = |key: &str| {
        let all = o.get(key).and_then(Value::as_object).unwrap();
        all.iter().map(|(k, v)| format!("({}, {})", s(k), v.as_f64().unwrap())).collect::<Vec<_>>().join(", ")
    };
    let known = |keys: &[&str]| {
        for k in o.keys() {
            assert!(k == "T" || k == "n" || keys.contains(&k.as_str()), "unhandled field {k} in {}", v.to_json());
        }
    };
    let t = o.get("T").and_then(Value::as_str).unwrap();
    let kind = match t {
        "any" | "null" | "boolean" => {
            known(&[]);
            format!("K::{}{}", t[..1].to_uppercase(), &t[1..])
        }
        "string" => {
            known(&["min", "max", "pat"]);
            let p = o.get("pat").map_or("None".into(), |p| format!("Some(Pat::{})", pat(p.as_str().unwrap())));
            format!("K::Str {{ min: {}, max: {}, pat: {p} }}", opt_u32(o, "min"), opt_u32(o, "max"))
        }
        "number" | "integer" => {
            known(&["min", "max"]);
            let int = t == "integer";
            format!("K::Num {{ int: {int}, min: {}, max: {} }}", opt_f64(o, "min"), opt_f64(o, "max"))
        }
        "const" => {
            known(&["v"]);
            format!("K::Const({})", lit(o.get("v").unwrap()))
        }
        "enum" => {
            known(&["v"]);
            format!("K::Enum(&[{}])", list("v").iter().map(lit).collect::<Vec<_>>().join(", "))
        }
        "array" => {
            known(&["i", "min", "max"]);
            let i = num(o, "i").unwrap();
            format!("K::Array {{ i: {i}, min: {}, max: {} }}", opt_u32(o, "min"), opt_u32(o, "max"))
        }
        "object" => {
            known(&["p", "r", "ap", "pn"]);
            let r = list("r").iter().map(|v| s(v.as_str().unwrap())).collect::<Vec<_>>().join(", ");
            let ap = match o.get("ap") {
                None => "Ap::Strip".into(),
                Some(Value::Bool(false)) => "Ap::Deny".into(),
                Some(v) => format!("Ap::Values({})", v.as_f64().unwrap()),
            };
            format!("K::Object {{ p: &[{}], r: &[{r}], ap: {ap}, pn: {} }}", pairs("p"), opt_u32(o, "pn"))
        }
        "any_of" => {
            known(&["o"]);
            let all = list("o").iter().map(|v| v.as_f64().unwrap().to_string()).collect::<Vec<_>>().join(", ");
            format!("K::AnyOf(&[{all}])")
        }
        "union" => {
            known(&["key", "m"]);
            let key = s(o.get("key").and_then(Value::as_str).unwrap());
            format!("K::Union {{ key: {key}, m: &[{}] }}", pairs("m"))
        }
        other => panic!("a new kind of descriptor: {other}"),
    };
    let n = o.get("n") == Some(&Value::Bool(true));
    format!("Desc {{ n: {n}, k: {kind} }}")
}

fn generate(ts: &str) -> String {
    let table: Vec<Value> = main_block(ts, "export const D: readonly SchemaDesc[] = [\n", "\n];")
        .lines()
        .map(|line| Value::parse(line.trim().trim_end_matches(',')).expect(line))
        .collect();
    let schema = main_block(ts, "export const SCHEMA:", "\n};");
    let l2j = names(main_block(schema, "l2j: {", "},"));
    let j2l = names(main_block(schema, "j2l: {", "},"));
    let wire = names(main_block(ts, "export const WIRE: Readonly<Record<string, number>> = {", "\n};"));
    let s2c = names(main_block(ts, "export const S2C: Readonly<Record<string, number>> = {", "\n};"));
    let types = names(main_block(ts, "export const TYPES = {", "}"));
    let envelope = main_block(ts, "export const ENVELOPE = ", ";");

    let of = |all: &[(String, u64)], name: &str| all.iter().find(|(n, _)| n == name).unwrap().1;
    let prop = |i: u64, name: &str| table[i as usize].get("p").unwrap().get(name).unwrap().as_f64().unwrap() as u64;
    let field = |i: u64, name: &str| table[i as usize].get(name).unwrap().as_f64().unwrap() as u64;

    let mut out = String::from(
        "// Generated from features/balatro/engine/mp/bridge-schema.gen.ts by tests/schema_gen.rs. Do not edit.\n\n\
         use super::schema::{Ap, Desc, Kind as K, Lit as L, Pat};\n\n",
    );
    for (name, all) in [("L2J", &l2j), ("J2L", &j2l), ("WIRE", &wire), ("S2C", &s2c)] {
        writeln!(out, "#[rustfmt::skip]\npub const {name}: &[(&str, u16)] = &[").unwrap();
        for (n, i) in all {
            writeln!(out, "    ({}, {i}),", s(n)).unwrap();
        }
        out.push_str("];\n\n");
    }
    let named = [
        ("ENVELOPE", envelope.parse().unwrap()),
        ("GAME_EVENT", prop(of(&wire, "game"), "e")),
        ("REF_MSG", prop(of(&wire, "outcome"), "o")),
        ("STARTED_MATCH", of(&wire, "start_game")),
        ("LOBBY_STATE", prop(of(&wire, "lobby"), "state")),
        ("LOBBY_OPTIONS", of(&types, "lobbyOptions")),
        ("RESOLVED_RULESET", of(&types, "resolvedRuleset")),
        ("REF_CHECKPOINT", of(&types, "refCheckpoint")),
        ("ICE_SERVERS", of(&types, "iceServers")),
        ("SETUP_VIEW", prop(of(&wire, "setup"), "step")),
        ("SAFE_CARD", prop(of(&wire, "trap_plant"), "card")),
        ("REPLAY_EVENT", field(prop(of(&wire, "log"), "batch"), "i")),
        ("HAND_RESULT", field(field(prop(of(&wire, "welcome"), "tail"), "ap"), "i")),
        ("PLAYER_RESULT", of(&wire, "player_result")),
    ];
    for (name, i) in named {
        writeln!(out, "pub const {name}: u16 = {i};").unwrap();
    }
    out.push_str("\n#[rustfmt::skip]\npub static D: &[Desc] = &[\n");
    for v in &table {
        writeln!(out, "    {},", desc(v)).unwrap();
    }
    out.push_str("];\n");
    out
}

#[test]
fn the_tables_are_the_typescript_ones() {
    let ts = std::fs::read_to_string(TS).unwrap();
    let want = generate(&ts);
    if std::env::var_os("BALATRO_GEN").is_some() {
        std::fs::write(RS, &want).unwrap();
    }
    let have = std::fs::read_to_string(RS).unwrap();
    assert!(have == want, "schema_gen.rs is stale: BALATRO_GEN=1 cargo test -p balatro --test schema_gen");
}
