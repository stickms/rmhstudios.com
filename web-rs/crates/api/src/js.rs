//! What JavaScript does, where an answer or a check depends on it. The JSON an endpoint sends must be the bytes Node
//! sends, and a limit on a text's length must stop the same texts.

use std::fmt;
use std::io;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

/// `JSON.stringify(value)`.
pub fn stringify<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
    let mut out = Vec::with_capacity(256);
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut out, Numbers))?;
    Ok(out)
}

/// Serde writes `1.0` and `1e+21` its own way.
struct Numbers;

impl serde_json::ser::Formatter for Numbers {
    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(ryu_js::Buffer::new().format_finite(value).as_bytes())
    }
}

/// The largest integer a JavaScript number holds exactly.
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// A `BIGINT` column: a number while JavaScript can hold it, then a string (`lib/db.server.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Big(pub i64);

impl Serialize for Big {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        if self.0.unsigned_abs() <= MAX_SAFE_INTEGER as u64 {
            to.serialize_i64(self.0)
        } else {
            to.collect_str(&self.0)
        }
    }
}

/// Any JSON value, as `JSON.parse` would hold it: a number is a double, keys that are array indexes come first and in
/// order, and the last of two equal keys wins at the first one's place.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Json {
    #[default]
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// `JSON.parse`. Half of a character of two units, `"\ud83d"`, is U+FFFD, which is what Node writes for it into the
    /// database, and a number that is too large is infinity. None for what is no JSON, and for more than 128 lists and
    /// objects in one another, which JavaScript would read: a text of `[` alone must not end the process.
    pub fn parse(text: &[u8]) -> Option<Json> {
        let mut reader = Reader { text: std::str::from_utf8(text).ok()?, at: 0 };
        let value = reader.value(DEEPEST)?;
        reader.space();
        (reader.at == text.len()).then_some(value)
    }

    /// The fields of an object as JavaScript keeps them: keys that are array indexes first and in order, and the last of
    /// two equal keys at the first one's place.
    pub(crate) fn object(all: Vec<(String, Json)>) -> Json {
        let mut fields: Vec<(String, Json)> = Vec::with_capacity(all.len());
        let mut places = std::collections::HashMap::with_capacity(all.len());
        for (key, value) in all {
            match places.get(&key) {
                Some(&at) => {
                    let field: &mut (String, Json) = &mut fields[at];
                    field.1 = value;
                }
                None => {
                    places.insert(key.clone(), fields.len());
                    fields.push((key, value));
                }
            }
        }
        if fields.iter().any(|(key, _)| array_index(key).is_some()) {
            // Stable, so the other keys keep their order behind the indexes.
            fields.sort_by_key(|(key, _)| array_index(key).map_or(u64::MAX, u64::from));
        }
        Json::Object(fields)
    }

    /// A field of an object. None as well for one that is not there.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let Json::String(text) = self { Some(text) } else { None }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let Json::Bool(value) = self { Some(*value) } else { None }
    }

    pub fn as_f64(&self) -> Option<f64> {
        if let Json::Number(value) = self { Some(*value) } else { None }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        if let Json::Array(items) = self { Some(items) } else { None }
    }

    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        if let Json::Object(fields) = self { Some(fields) } else { None }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }
}

/// Lists and objects in one another, as many as `serde_json` reads.
const DEEPEST: usize = 128;

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    /// Whether `c` comes next, past any space. It is then behind us.
    fn next_is(&mut self, c: u8) -> bool {
        self.space();
        let is = self.peek() == Some(c);
        self.at += usize::from(is);
        is
    }

    fn word(&mut self, word: &str, value: Json) -> Option<Json> {
        self.text[self.at..].starts_with(word).then(|| {
            self.at += word.len();
            value
        })
    }

    fn value(&mut self, deeper: usize) -> Option<Json> {
        self.space();
        match self.peek()? {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::String),
            b'[' => {
                let deeper = deeper.checked_sub(1)?;
                self.at += 1;
                let mut items = Vec::new();
                if self.next_is(b']') {
                    return Some(Json::Array(items));
                }
                loop {
                    items.push(self.value(deeper)?);
                    if self.next_is(b']') {
                        return Some(Json::Array(items));
                    }
                    self.next_is(b',').then_some(())?;
                }
            }
            b'{' => {
                let deeper = deeper.checked_sub(1)?;
                self.at += 1;
                let mut fields = Vec::new();
                if self.next_is(b'}') {
                    return Some(Json::Object(fields));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    self.next_is(b':').then_some(())?;
                    fields.push((key, self.value(deeper)?));
                    if self.next_is(b'}') {
                        return Some(Json::object(fields));
                    }
                    self.next_is(b',').then_some(())?;
                }
            }
            _ => self.number(),
        }
    }

    fn digits(&mut self) -> Option<()> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        (self.at > from).then_some(())
    }

    fn number(&mut self) -> Option<Json> {
        let from = self.at;
        self.at += usize::from(self.peek() == Some(b'-'));
        if self.peek() == Some(b'0') {
            self.at += 1
        } else {
            self.digits()?
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += usize::from(matches!(self.peek(), Some(b'+' | b'-')));
            self.digits()?;
        }
        self.text[from..self.at].parse().ok().map(Json::Number)
    }

    fn string(&mut self) -> Option<String> {
        (self.peek()? == b'"').then_some(())?;
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let end = rest.find(|c: char| c == '"' || c == '\\' || c < ' ')?;
            out.push_str(&rest[..end]);
            self.at += end + 1;
            match rest.as_bytes()[end] {
                b'"' => return Some(out),
                b'\\' => {
                    let c = self.peek()?;
                    self.at += 1;
                    out.push(match c {
                        b'"' | b'\\' | b'/' => char::from(c),
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unit()?,
                        _ => return None,
                    });
                }
                _ => return None,
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.text.as_bytes().get(self.at..self.at + 4)?;
        let unit = digits.iter().try_fold(0, |unit, c| Some(unit * 16 + char::from(*c).to_digit(16)?))?;
        self.at += 4;
        Some(unit)
    }

    /// What `\u` is followed by: a character, or the first half of one with the second behind it.
    fn unit(&mut self) -> Option<char> {
        let first = self.hex()?;
        if (0xd800..0xdc00).contains(&first) && self.text.as_bytes()[self.at..].starts_with(b"\\u") {
            let at = self.at;
            self.at += 2;
            let second = self.hex()?;
            if (0xdc00..0xe000).contains(&second) {
                return char::from_u32(0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00));
            }
            // Of its own, and read next.
            self.at = at;
        }
        Some(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER))
    }
}

/// `"12"`, but not `"012"` nor `"4294967295"`.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Json::Null => to.serialize_unit(),
            Json::Bool(value) => to.serialize_bool(*value),
            Json::Number(value) => to.serialize_f64(*value),
            Json::String(text) => to.serialize_str(text),
            Json::Array(items) => {
                let mut list = to.serialize_seq(Some(items.len()))?;
                for item in items {
                    list.serialize_element(item)?;
                }
                list.end()
            }
            Json::Object(fields) => {
                let mut map = to.serialize_map(Some(fields.len()))?;
                for (key, value) in fields {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Json;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<Json, E> {
                Ok(Json::Null)
            }
            fn visit_bool<E>(self, value: bool) -> Result<Json, E> {
                Ok(Json::Bool(value))
            }
            fn visit_i64<E>(self, value: i64) -> Result<Json, E> {
                Ok(Json::Number(value as f64))
            }
            fn visit_u64<E>(self, value: u64) -> Result<Json, E> {
                Ok(Json::Number(value as f64))
            }
            fn visit_f64<E>(self, value: f64) -> Result<Json, E> {
                Ok(Json::Number(value))
            }
            fn visit_str<E>(self, text: &str) -> Result<Json, E> {
                Ok(Json::String(text.to_owned()))
            }
            fn visit_string<E>(self, text: String) -> Result<Json, E> {
                Ok(Json::String(text))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Json, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = list.next_element()? {
                    items.push(item);
                }
                Ok(Json::Array(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
                let mut fields = Vec::new();
                while let Some(field) = map.next_entry()? {
                    fields.push(field);
                }
                Ok(Json::object(fields))
            }
        }
        from.deserialize_any(Any)
    }
}

/// A moment, as a JavaScript `Date` holds it: milliseconds since 1970, in UTC. In JSON it is `toISOString()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At(pub i64);

impl At {
    pub fn now() -> At {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        At(since.as_millis() as i64)
    }

    pub fn plus(self, ms: i64) -> At {
        At(self.0 + ms)
    }

    /// `new Date(text)` for the ISO forms: a year, a month, a day, or a day and a time with or without an offset (the site's servers run
    /// in UTC). JavaScript reads more than these; what this does not read is refused.
    pub fn parse(text: &str) -> Option<At> {
        let digits = |part: &str| -> Option<i64> {
            (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse().ok())?
        };
        let (day, time) = match text.split_once(['T', ' ']) {
            Some((day, time)) => (day, Some(time)),
            None => (text, None),
        };
        let mut parts = day.split('-');
        let (year, month, date) = (parts.next()?, parts.next(), parts.next());
        if time.is_some() && date.is_none() {
            return None;
        }
        let (month, date) = (month.unwrap_or("01"), date.unwrap_or("01"));
        if parts.next().is_some() || year.len() != 4 || month.len() != 2 || date.len() != 2 {
            return None;
        }
        let (year, month, date) = (digits(year)?, digits(month)?, digits(date)?);
        // JavaScript takes the 31st of a month with 30 days for the 1st of the next, and refuses the 32nd.
        if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
            return None;
        }
        let mut ms = days_from_civil(year, month, 1) * DAY + (date - 1) * DAY;
        let Some(time) = time else { return Some(At(ms)) };
        let (time, offset) = if let Some(time) = time.strip_suffix(['Z', 'z']) {
            (time, 0)
        } else if let Some(at) = time.rfind(['+', '-']) {
            let (hours, minutes) = time[at + 1..].split_once(':')?;
            if hours.len() != 2 || minutes.len() != 2 {
                return None;
            }
            let (hours, minutes) = (digits(hours)?, digits(minutes)?);
            if hours > 23 || minutes > 59 {
                return None;
            }
            let ahead = (hours * 60 + minutes) * 60_000;
            (&time[..at], if time.as_bytes()[at] == b'-' { -ahead } else { ahead })
        } else {
            (time, 0)
        };
        let (clock, fraction) = time.split_once('.').map_or((time, None), |(clock, rest)| (clock, Some(rest)));
        let mut parts = clock.split(':');
        let (hour, minute, second) = (parts.next()?, parts.next()?, parts.next());
        if parts.next().is_some() || hour.len() != 2 || minute.len() != 2 || second.is_some_and(|s| s.len() != 2) {
            return None;
        }
        let (hour, minute, second) = (digits(hour)?, digits(minute)?, second.map_or(Some(0), digits)?);
        if minute > 59 || second > 59 || hour > 24 || (hour == 24 && (minute, second) != (0, 0)) {
            return None;
        }
        ms += ((hour * 60 + minute) * 60 + second) * 1000;
        if let Some(fraction) = fraction {
            digits(fraction)?;
            ms += digits(&format!("{fraction:0<3}")[..3])?;
        }
        Some(At(ms - offset))
    }

    /// `date.setUTCMonth(date.getUTCMonth() + months)`: the 31st of a month without one is in the next.
    pub fn plus_months(self, months: i64) -> At {
        let (year, month, day) = self.date();
        let months = year * 12 + month - 1 + months;
        let first = days_from_civil(months.div_euclid(12), months.rem_euclid(12) + 1, 1);
        At((first + day - 1) * DAY + self.0.rem_euclid(DAY))
    }

    /// Year, month from 1 and day of the month, in UTC.
    pub fn date(self) -> (i64, i64, i64) {
        civil_from_days(self.0.div_euclid(DAY))
    }
}

pub const DAY: i64 = 86_400_000;

/// Howard Hinnant's algorithms for the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// `toISOString()`.
impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (year, month, day) = self.date();
        let ms = self.0.rem_euclid(DAY);
        match year {
            0..=9999 => write!(f, "{year:04}")?,
            _ => write!(f, "{}{:06}", if year < 0 { '-' } else { '+' }, year.abs())?,
        }
        let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
        write!(f, "-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z", ms % 1000)
    }
}

impl Serialize for At {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for At {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = std::borrow::Cow::<str>::deserialize(from)?;
        At::parse(&text).ok_or_else(|| serde::de::Error::custom("not a date"))
    }
}

/// `text.length`: UTF-16 units.
pub fn len(text: &str) -> usize {
    if text.is_ascii() { text.len() } else { text.encode_utf16().count() }
}

/// What Zod's `min`, `max` and `length` count: characters. One emoji is one, where `text.length` says two.
pub fn points(text: &str) -> usize {
    text.chars().count()
}

/// `text.slice(0, most)`. JavaScript can cut a character of two units in half; what is left of it is dropped here.
pub fn head(text: &str, most: usize) -> &str {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > most {
            return &text[..at];
        }
    }
    text
}

/// `text.slice(0, most)` as it is stored: Node's driver writes what is left of a letter cut in half as U+FFFD. For what a
/// handler shortens after its schema, which counts otherwise (`points`), has let it through.
pub fn stored(text: &str, most: usize) -> String {
    let whole = head(text, most);
    let is_cut = whole.len() < text.len() && len(whole) < most;
    if is_cut { format!("{whole}\u{fffd}") } else { whole.to_owned() }
}

/// `a.localeCompare(b)` for ids, which are ASCII: signs before digits before letters, whose case counts only between
/// texts that are otherwise the same.
pub fn compare_ids(a: &str, b: &str) -> std::cmp::Ordering {
    // The order of ICU's root collation.
    const SIGNS: &[u8] = b"_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let place = |c: u8| match SIGNS.iter().position(|sign| *sign == c) {
        Some(at) => (0, at as u8),
        None => (1, c.to_ascii_lowercase()),
    };
    let small_first = |c: u8| c.is_ascii_uppercase();
    a.bytes()
        .map(place)
        .cmp(b.bytes().map(place))
        .then_with(|| a.bytes().map(small_first).cmp(b.bytes().map(small_first)))
}

/// `text.slice(0, most)` where JavaScript cuts a character of two units in half and sends the half that is left,
/// `"\ud83d"`. A Rust text cannot hold one, so this is the JSON, ready to be sent and to be read from the cache.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Cut(Box<serde_json::value::RawValue>);

impl Cut {
    /// The whole text.
    pub fn whole(text: &str) -> Result<Cut, serde_json::Error> {
        Cut::write(text, None, "")
    }

    /// What Zod's `min`, `max` and `length` count: characters. One emoji is one, where `text.length` says two.
    pub fn points(text: &str) -> usize {
        text.chars().count()
    }

    /// `text.slice(0, most)`.
    pub fn at(text: &str, most: usize) -> Result<Cut, serde_json::Error> {
        let kept = head(text, most);
        Cut::write(kept, half_after(text, kept, most), "")
    }

    /// `text.length > most ? text.slice(0, most - 1).trimEnd() + '…' : text`.
    pub fn shortened(text: &str, most: usize) -> Result<Cut, serde_json::Error> {
        if len(text) <= most {
            return Cut::whole(text);
        }
        let kept = head(text, most - 1);
        match half_after(text, kept, most - 1) {
            None => Cut::write(kept.trim_end_matches(is_space), None, "…"),
            half => Cut::write(kept, half, "…"),
        }
    }

    /// `text.length > most ? text.slice(0, kept) + '…' : text`.
    pub fn dotted(text: &str, most: usize, kept: usize) -> Result<Cut, serde_json::Error> {
        if len(text) <= most {
            return Cut::whole(text);
        }
        let head = head(text, kept);
        Cut::write(head, half_after(text, head, kept), "…")
    }

    fn write(kept: &str, half: Option<u16>, end: &str) -> Result<Cut, serde_json::Error> {
        let mut json = serde_json::to_string(kept)?;
        json.pop();
        if let Some(half) = half {
            json.push_str(&format!("\\u{half:04x}"));
        }
        json.push_str(end);
        json.push('"');
        serde_json::value::RawValue::from_string(json).map(Cut)
    }
}

/// The first half of the character after `kept`, when `most` units end inside it.
fn half_after(text: &str, kept: &str, most: usize) -> Option<u16> {
    let next = text[kept.len()..].chars().next()?;
    (len(kept) < most).then(|| next.encode_utf16(&mut [0; 2])[0])
}

/// What `trim()` and `\s` call space.
pub fn is_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// `\p{L}`. Rust's own `is_alphabetic` takes marks too, which this does not.
pub fn is_letter(c: char) -> bool {
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    c.general_category_group() == GeneralCategoryGroup::Letter
}

/// `\p{N}`.
pub fn is_number(c: char) -> bool {
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    c.general_category_group() == GeneralCategoryGroup::Number
}

/// `pageSize(text, fallback, most)` (`lib/pagination.ts`): a whole number and nothing else, between 1 and `most`.
pub fn page_size(text: Option<&str>, fallback: i64, most: i64) -> i64 {
    let text = text.map(trim).unwrap_or_default();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let is_whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    let asked = is_whole.then(|| text.parse::<i64>().ok()).flatten().filter(|n| n.abs() <= MAX_SAFE_INTEGER);
    asked.unwrap_or(fallback).clamp(1, most)
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `Number(text)`. NaN for what is not a number.
pub fn number(text: &str) -> f64 {
    let text = trim(text);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if text.get(..2).is_some_and(|start| start.eq_ignore_ascii_case(prefix)) {
            let digits = &text[2..];
            let known = !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
            return if known {
                digits.chars().fold(0.0, |sum, c| sum * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0)))
            } else {
                f64::NAN
            };
        }
    }
    match text {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    // Rust reads `inf` and `nan` too.
    if text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')) {
        text.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `parseInt(text, 10)`: the whole number a text begins with.
pub fn parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(is_space);
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1.0, &text[1..]),
        Some(b'+') => (1.0, &text[1..]),
        _ => (1.0, text),
    };
    let end = digits.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    (end > 0).then(|| sign * digits[..end].parse::<f64>().unwrap_or(f64::INFINITY))
}

/// `text.replace(/\s+/g, ' ').trim()`.
pub fn one_line(text: &str) -> String {
    text.split(is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `encodeURIComponent(text)`.
pub fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte.into());
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `decodeURIComponent(text)`. None where JavaScript throws.
pub fn decode_component(text: &str) -> Option<String> {
    String::from_utf8(percent(text.as_bytes(), true)?).ok()
}

fn percent(text: &[u8], strict: bool) -> Option<Vec<u8>> {
    let hex = |b: Option<&u8>| b.and_then(|b| char::from(*b).to_digit(16));
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        if text[at] == b'%' {
            match (hex(text.get(at + 1)), hex(text.get(at + 2))) {
                (Some(high), Some(low)) => {
                    out.push((high * 16 + low) as u8);
                    at += 3;
                    continue;
                }
                _ if strict => return None,
                _ => {}
            }
        }
        out.push(text[at]);
        at += 1;
    }
    Some(out)
}

/// `new URLSearchParams(text)`, as pairs in order.
pub fn search_params(text: &str) -> Vec<(String, String)> {
    let decode = |part: &str| {
        let bytes = percent(part.replace('+', " ").as_bytes(), false).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(name), decode(value))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text<T: Serialize>(value: T) -> String {
        String::from_utf8(stringify(&value).unwrap()).unwrap()
    }

    #[test]
    fn what_is_left_of_half_a_letter_is_stored_as_node_stores_it() {
        assert_eq!((points("a👍"), len("a👍"), head("a👍", 2)), (2, 3, "a"));
        assert_eq!((stored("a👍", 2).as_str(), stored("a👍", 3).as_str()), ("a\u{fffd}", "a👍"));
        assert_eq!((stored("abc", 2).as_str(), stored("", 0).as_str()), ("ab", ""));
    }

    #[test]
    fn numbers_are_written_as_javascript_writes_them() {
        for (value, written) in [
            (1.0, "1"),
            (-0.0, "0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (f64::NAN, "null"),
        ] {
            assert_eq!(text(value), written);
        }
        assert_eq!(text(Big(MAX_SAFE_INTEGER)), "9007199254740991");
        assert_eq!(text(Big(MAX_SAFE_INTEGER + 1)), "\"9007199254740992\"");
    }

    #[test]
    fn a_text_is_cut_where_javascript_cuts_it() {
        let cut = |s: &str, most| text(Cut::at(s, most).unwrap());
        assert_eq!((cut("a👍b", 2), cut("a👍b", 3)), (r#""a\ud83d""#.to_owned(), r#""a👍""#.to_owned()));
        assert_eq!((cut("a\"\n", 9), cut("", 0)), (r#""a\"\n""#.to_owned(), r#""""#.to_owned()));
        let short = |s: &str, most| text(Cut::shortened(s, most).unwrap());
        assert_eq!((short("abc", 3), short("ab cd", 4)), (r#""abc""#.to_owned(), r#""ab…""#.to_owned()));
        assert_eq!(short("a👍👍", 3), r#""a\ud83d…""#);
        assert_eq!(text(Cut::dotted("ab cd", 4, 3).unwrap()), r#""ab …""#);
        let kept = r#""a\ud83d…""#;
        assert_eq!(text(serde_json::from_str::<Cut>(kept).unwrap()), kept);
        assert_eq!(
            (one_line(" a \n\u{a0}b "), encode_component("é/a-'b' ")),
            ("a b".into(), "%C3%A9%2Fa-'b'%20".into())
        );
    }

    #[test]
    fn months_go_back_as_a_javascript_date_does() {
        let back = |day: &str, months: i64| At::parse(day).unwrap().plus_months(-months).to_string();
        assert_eq!(back("2026-05-31T01:02:03.004Z", 3), "2026-03-03T01:02:03.004Z");
        assert_eq!(back("2026-01-15", 24), "2024-01-15T00:00:00.000Z");
        assert_eq!(back("2026-12-31", 12), "2025-12-31T00:00:00.000Z");
    }

    #[test]
    fn json_from_the_database_is_written_as_node_would() {
        let through = |from: &str| text(Json::parse(from.as_bytes()).unwrap());
        assert_eq!(through(r#"{"b": 1.10, "10": 2, "a": {"x": null}, "2": [1.0, "é\u0007"]}"#), {
            r#"{"2":[1,"é\u0007"],"10":2,"b":1.1,"a":{"x":null}}"#
        });
        assert_eq!(through(r#"{"a":1,"b":2,"a":3}"#), r#"{"a":3,"b":2}"#);
        assert_eq!(through("12345678901234567890"), "12345678901234567000");
    }

    #[test]
    fn a_moment_is_written_and_read_as_a_date_is() {
        for (iso, ms) in [
            ("1970-01-01T00:00:00.000Z", 0),
            ("2026-12-30T23:59:59.999Z", 1_798_675_199_999),
            ("2000-02-29T12:00:00.500Z", 951_825_600_500),
            ("1969-12-31T23:59:59.999Z", -1),
        ] {
            assert_eq!(At(ms).to_string(), iso);
            assert_eq!(At::parse(iso), Some(At(ms)));
        }
        assert_eq!(At::parse("2026-12-30"), Some(At(1_798_588_800_000)));
        assert_eq!(At::parse("2026-12-30T01:00+01:00"), Some(At(1_798_588_800_000)));
        assert_eq!(At::parse("2026-02-31"), At::parse("2026-03-03"));
        for wrong in ["", "x", "2026-13-01", "2026-01-32", "2026-01-01T25:00", "2026-01-01T00:00:00.x", "2026-1-1"] {
            assert_eq!(At::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_text_is_as_long_as_javascript_says() {
        assert_eq!((len("aé"), len("👍")), (2, 2));
        assert_eq!((head("a👍b", 2), head("a👍b", 3), head("ab", 5)), ("a", "a👍", "ab"));
        assert_eq!(trim("\u{feff} a\u{85}\u{a0}"), "a\u{85}");
    }

    #[test]
    fn a_number_is_read_as_number_reads_it() {
        for (from, to) in [("", 0.0), (" 12 ", 12.0), ("1e2", 100.0), ("0x1F", 31.0), (".5", 0.5), ("5.", 5.0)] {
            assert_eq!(number(from), to, "{from}");
        }
        for not in ["x", "1 2", "inf", "nan", "0x", "1_0", "--1", "1n"] {
            assert!(number(not).is_nan(), "{not}");
        }
        assert_eq!(
            (parse_int("12px"), parse_int(" -3.9"), parse_int("x"), parse_int("")),
            (Some(12.0), Some(-3.0), None, None)
        );
    }

    #[test]
    fn ids_are_in_the_order_of_locale_compare() {
        // node -e 'console.log(["b1","B1","a_","a-","a1","ab","aB","Ab","a","_a"].sort((a, b) => a.localeCompare(b)))'
        let mut ids = ["b1", "B1", "a_", "a-", "a1", "ab", "aB", "Ab", "a", "_a"];
        ids.sort_by(|a, b| compare_ids(a, b));
        assert_eq!(ids, ["_a", "a", "a_", "a-", "a1", "ab", "aB", "Ab", "b1", "B1"]);
    }

    #[test]
    fn a_body_is_read_as_javascript_reads_it() {
        let text = |json: &str| Json::parse(json.as_bytes()).and_then(|value| value.as_str().map(str::to_owned));
        for (json, is) in [
            (r#""\ud83d""#, "\u{fffd}"),
            (r#""\ud83dx""#, "\u{fffd}x"),
            (r#""\ude00\ud83d""#, "\u{fffd}\u{fffd}"),
            (r#""\ud83d\ud83d\ude00""#, "\u{fffd}😀"),
            (r#""\ud83d\u0041""#, "\u{fffd}A"),
            (r#" "\u00e9\n\/\"" "#, "é\n/\""),
        ] {
            assert_eq!(text(json).as_deref(), Some(is), "{json}");
        }
        let number = |json: &str| Json::parse(json.as_bytes()).and_then(|value| value.as_f64());
        assert_eq!((number("1e999"), number("-1e999")), (Some(f64::INFINITY), Some(f64::NEG_INFINITY)));
        assert_eq!((number("-0.5e+1"), number("0")), (Some(-5.0), Some(0.0)));
        for wrong in [
            "",
            "01",
            "1.",
            ".5",
            "+1",
            "1e",
            "-",
            "NaN",
            "nul",
            "[1,]",
            "[,]",
            "{\"a\"}",
            "{\"a\":1,}",
            "{a:1}",
            "'a'",
            "\"a",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\ud83d\\u1\"",
            "\"a\nb\"",
            "1 2",
            "[1",
            "{\"a\":1",
            "\u{a0}1",
            "truex",
        ] {
            assert_eq!(Json::parse(wrong.as_bytes()), None, "{wrong}");
        }
        let deep = |n: usize| ["[".repeat(n), "]".repeat(n)].concat();
        assert!(Json::parse(deep(128).as_bytes()).is_some() && Json::parse(deep(129).as_bytes()).is_none());
        assert!(Json::parse("[".repeat(1_000_000).as_bytes()).is_none());
        // Whatever both read, they read alike.
        for json in [r#"{"b":1,"2":[null,true],"1":{},"b":"x"}"#, " [ 1 , { \"a\" : [ ] } ] ", "\"\u{7f}é😀\""] {
            assert_eq!(Json::parse(json.as_bytes()), serde_json::from_str(json).ok(), "{json}");
        }
    }

    #[test]
    fn a_page_has_the_size_node_gives_it() {
        let of = |text| page_size(text, 20, 50);
        for (text, size) in [("10", 10), (" +7 ", 7), ("0", 1), ("-3", 1), ("99", 50), ("1.5", 20), ("", 20), ("x", 20)]
        {
            assert_eq!(of(Some(text)), size, "{text}");
        }
        assert_eq!((of(None), of(Some("99999999999999999999"))), (20, 20));
        assert!(is_letter('é') && is_letter('ع') && !is_letter('\u{93f}') && !is_letter('1'));
    }

    #[test]
    fn an_address_is_decoded_as_node_decodes_it() {
        assert_eq!(decode_component("a%20b+%C3%A9").as_deref(), Some("a b+é"));
        assert_eq!((decode_component("%zz"), decode_component("%ff")), (None, None));
        let pairs = search_params("a=1&b=x+y%26&&c&a=%zz");
        let pairs: Vec<_> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(pairs, [("a", "1"), ("b", "x y&"), ("c", ""), ("a", "%zz")]);
    }
}
