//! `net/event-codec.ts`: one self-describing codec for every event — its type and its own keys, each
//! identifier as a string-table id. An event on the wire is a [`WireEvent`]: keys in the order written.

use super::bitbuf::{BitReader, BitWriter, COORD_FRACTIONAL_BITS, MAX_COORD};
use super::string_table::{ServerStringTable, is_internable};
use crate::Vec3;

const T_FALSE: u32 = 0;
const T_TRUE: u32 = 1;
const T_INT: u32 = 2;
const T_F32: u32 = 3;
const T_STR_ID: u32 = 4;
const T_STR_INLINE: u32 = 5;
const T_VEC_COORD: u32 = 6;
const T_VEC_F32: u32 = 7;
const T_ARRAY: u32 = 8;
const T_OBJECT: u32 = 9;
const T_NULL: u32 = 10;
const TAG_BITS: u32 = 4;
const MAX_DEPTH: u32 = 4;
const MAX_ITEMS: usize = 256;
const MAX_INLINE: usize = 512;

/// A value of an event. `Null` is the TypeScript's `null` or `undefined` inside an array.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Vec(Vec3),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Num(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Num(f64::from(v))
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Str(v.to_owned())
    }
}
impl From<Vec3> for Value {
    fn from(v: Vec3) -> Self {
        Value::Vec(v)
    }
}

/// An event as it crosses the wire: `type` and the rest of its keys, recipients included on the
/// server's side (they are never written).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WireEvent {
    pub kind: String,
    pub fields: Vec<(String, Value)>,
}

impl WireEvent {
    pub fn new(kind: &str) -> Self {
        Self { kind: kind.to_owned(), fields: Vec::new() }
    }

    #[must_use]
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.fields.push((key.to_owned(), value.into()));
        self
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields.iter().find(|f| f.0 == key).map(|f| &f.1)
    }

    fn number(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(Value::Num(n)) => Some(*n),
            _ => None,
        }
    }

    /// Event types whose `team` is who gets it rather than data.
    fn team_filtered(&self) -> bool {
        matches!(self.kind.as_str(), "sound" | "damage" | "hud" | "chat" | "cs_bomb")
    }

    /// Cosmetic events ride the next snapshot. Stopping a loop must arrive, or it plays forever.
    pub fn is_cosmetic(&self) -> bool {
        match self.kind.as_str() {
            "effect" => true,
            "sound" => self.get("stop") != Some(&Value::Bool(true)),
            _ => false,
        }
    }

    /// Whether a player receives this event.
    pub fn visible_to(&self, entity: i32, team: i32) -> bool {
        if self.number("to").is_some_and(|to| to != f64::from(entity)) {
            return false;
        }
        if self.number("notTo").is_some_and(|n| n == f64::from(entity)) {
            return false;
        }
        !(self.team_filtered() && self.number("team").is_some_and(|t| t != f64::from(team)))
    }

    fn skips(&self, key: &str) -> bool {
        key == "type" || key == "to" || key == "notTo" || (key == "team" && self.team_filtered())
    }
}

fn write_string(w: &mut BitWriter, s: &str, table: &mut ServerStringTable, used: &mut Vec<usize>) {
    let id = if is_internable(s) { table.id_for(s) } else { None };
    match id {
        Some(id) => {
            w.write_bits(T_STR_ID, TAG_BITS);
            w.write_var_uint(id as f64);
            if id > 0 {
                used.push(id);
            }
        }
        None => {
            w.write_bits(T_STR_INLINE, TAG_BITS);
            w.write_string(s, MAX_INLINE);
        }
    }
}

fn write_value(w: &mut BitWriter, v: &Value, table: &mut ServerStringTable, used: &mut Vec<usize>, depth: u32) {
    match v {
        Value::Null => w.write_bits(T_NULL, TAG_BITS),
        Value::Bool(b) => w.write_bits(if *b { T_TRUE } else { T_FALSE }, TAG_BITS),
        &Value::Num(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() <= f64::from(i32::MAX) {
                w.write_bits(T_INT, TAG_BITS);
                w.write_var_int(n);
            } else {
                w.write_bits(T_F32, TAG_BITS);
                w.write_float32(if n.is_finite() { n } else { 0.0 });
            }
        }
        Value::Str(s) => write_string(w, s, table, used),
        _ if depth >= MAX_DEPTH => w.write_bits(T_NULL, TAG_BITS),
        Value::Array(a) => {
            let n = a.len().min(MAX_ITEMS);
            w.write_bits(T_ARRAY, TAG_BITS);
            w.write_var_uint(n as f64);
            for item in &a[..n] {
                write_value(w, item, table, used, depth + 1);
            }
        }
        Value::Vec(v) => {
            if v.x.abs() < MAX_COORD && v.y.abs() < MAX_COORD && v.z.abs() < MAX_COORD {
                w.write_bits(T_VEC_COORD, TAG_BITS);
                for c in [v.x, v.y, v.z] {
                    w.write_coord(c, COORD_FRACTIONAL_BITS);
                }
            } else {
                w.write_bits(T_VEC_F32, TAG_BITS);
                for c in [v.x, v.y, v.z] {
                    w.write_float32(c);
                }
            }
        }
        Value::Object(o) => {
            w.write_bits(T_OBJECT, TAG_BITS);
            let fields: Vec<&(String, Value)> = o.iter().take(MAX_ITEMS).collect();
            w.write_var_uint(fields.len() as f64);
            for (k, v) in fields {
                write_key(w, k, table, used);
                write_value(w, v, table, used, depth + 1);
            }
        }
    }
}

fn write_key(w: &mut BitWriter, key: &str, table: &mut ServerStringTable, used: &mut Vec<usize>) {
    match table.id_for(key) {
        Some(id) if id > 0 => {
            w.write_bit(true);
            w.write_var_uint(id as f64);
            used.push(id);
        }
        _ => {
            w.write_bit(false);
            w.write_string(key, 64);
        }
    }
}

/// Encodes one event without its recipients. `used` receives the string ids the client must have been
/// sent before the packet that carries this.
pub fn write_event(w: &mut BitWriter, ev: &WireEvent, table: &mut ServerStringTable, used: &mut Vec<usize>) {
    write_key(w, &ev.kind, table, used);
    let fields: Vec<&(String, Value)> = ev.fields.iter().filter(|f| !ev.skips(&f.0)).take(MAX_ITEMS).collect();
    w.write_var_uint(fields.len() as f64);
    for (k, v) in fields {
        write_key(w, k, table, used);
        write_value(w, v, table, used, 1);
    }
}

/// Resolves string ids on the client.
pub type StringLookup<'a> = &'a dyn Fn(f64) -> Option<String>;

fn read_key(r: &mut BitReader, lookup: StringLookup) -> String {
    if r.read_bit() { lookup(r.read_var_uint()).unwrap_or_default() } else { r.read_string(64) }
}

fn read_coords(r: &mut BitReader) -> Vec3 {
    let x = r.read_coord(COORD_FRACTIONAL_BITS);
    let y = r.read_coord(COORD_FRACTIONAL_BITS);
    let z = r.read_coord(COORD_FRACTIONAL_BITS);
    Vec3::new(x, y, z)
}

/// `None` is `undefined`, which an object leaves out.
fn read_value(r: &mut BitReader, lookup: StringLookup, depth: u32) -> Option<Value> {
    Some(match r.read_bits(TAG_BITS) {
        T_FALSE => Value::Bool(false),
        T_TRUE => Value::Bool(true),
        T_INT => Value::Num(r.read_var_int()),
        T_F32 => Value::Num(r.read_float32()),
        T_STR_ID => Value::Str(lookup(r.read_var_uint()).unwrap_or_default()),
        T_STR_INLINE => Value::Str(r.read_string(MAX_INLINE)),
        T_VEC_COORD => Value::Vec(read_coords(r)),
        T_VEC_F32 => {
            let x = r.read_float32();
            let y = r.read_float32();
            let z = r.read_float32();
            Value::Vec(Vec3::new(x, y, z))
        }
        T_ARRAY => {
            let n = r.read_var_uint();
            if n > MAX_ITEMS as f64 || depth >= MAX_DEPTH {
                r.overflowed = true;
                return Some(Value::Array(Vec::new()));
            }
            let mut out = Vec::new();
            for _ in 0..n as usize {
                if r.overflowed {
                    break;
                }
                out.push(read_value(r, lookup, depth + 1).unwrap_or(Value::Null));
            }
            Value::Array(out)
        }
        T_OBJECT => {
            if depth >= MAX_DEPTH {
                r.overflowed = true;
                return Some(Value::Null);
            }
            Value::Object(read_object(r, lookup, depth + 1))
        }
        T_NULL => return None,
        _ => {
            r.overflowed = true;
            return None;
        }
    })
}

fn read_object(r: &mut BitReader, lookup: StringLookup, depth: u32) -> Vec<(String, Value)> {
    let n = r.read_var_uint();
    let mut out: Vec<(String, Value)> = Vec::new();
    if n > MAX_ITEMS as f64 {
        r.overflowed = true;
        return out;
    }
    for _ in 0..n as usize {
        if r.overflowed {
            break;
        }
        let k = read_key(r, lookup);
        if let Some(v) = read_value(r, lookup, depth)
            && !matches!(k.as_str(), "__proto__" | "constructor" | "prototype")
        {
            match out.iter_mut().find(|f| f.0 == k) {
                Some(f) => f.1 = v,
                None => out.push((k, v)),
            }
        }
    }
    out
}

/// Decodes one event: what the server had, without its recipients.
pub fn read_event(r: &mut BitReader, lookup: StringLookup) -> WireEvent {
    let kind = read_key(r, lookup);
    let mut fields = read_object(r, lookup, 1);
    fields.retain(|f| f.0 != "type");
    WireEvent { kind, fields }
}
