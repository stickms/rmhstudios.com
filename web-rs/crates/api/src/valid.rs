//! Reading what a request was given, as the site's Zod schemas read it. A value of the wrong kind is refused and never
//! mended: what a schema does not say (`coerce`, `trim`, `default`), these do not do either.

use std::ops::RangeInclusive;

use crate::endpoint::{Invalid, Query};
use crate::js::{self, At, Json};

/// The schema says no.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct No;

/// In a body, which is where a `?` on one of these usually is. For the query, `Query`'s own methods say so.
impl From<No> for Invalid {
    fn from(_: No) -> Invalid {
        Invalid::Body
    }
}

/// `z.object({ … })`. Fields nobody asks for are ignored, as Zod drops them, unless `only` is said.
#[derive(Clone, Copy, Debug)]
pub struct Fields<'a>(&'a [(String, Json)]);

pub fn object(value: &Json) -> Result<Fields<'_>, No> {
    value.as_object().map(Fields).ok_or(No)
}

impl<'a> Fields<'a> {
    /// `.strict()`.
    pub fn only(self, names: &[&str]) -> Result<Self, No> {
        if self.0.iter().all(|(name, _)| names.contains(&name.as_str())) { Ok(self) } else { Err(No) }
    }

    /// The field as it came. None when it is not there, which `null` is not.
    pub fn get(self, name: &str) -> Option<&'a Json> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }

    /// `.optional()`: `read` it if it is there.
    pub fn maybe<T>(self, name: &str, read: impl FnOnce(&'a Json) -> Result<T, No>) -> Result<Option<T>, No> {
        self.get(name).map(read).transpose()
    }

    /// `.nullable().optional()`: the outer None when it is not there, the inner one for `null`.
    pub fn nullable<T>(
        self,
        name: &str,
        read: impl FnOnce(&'a Json) -> Result<T, No>,
    ) -> Result<Option<Option<T>>, No> {
        self.maybe(name, |value| if value.is_null() { Ok(None) } else { read(value).map(Some) })
    }

    pub fn must<T>(self, name: &str, read: impl FnOnce(&'a Json) -> Result<T, No>) -> Result<T, No> {
        read(self.get(name).ok_or(No)?)
    }
}

/// `z.boolean()`.
pub fn boolean(value: &Json) -> Result<bool, No> {
    value.as_bool().ok_or(No)
}

/// `z.string().min(…).max(…)`, in UTF-16 units.
pub fn text(length: RangeInclusive<usize>) -> impl Fn(&Json) -> Result<&str, No> {
    move |value| value.as_str().filter(|text| length.contains(&js::len(text))).ok_or(No)
}

/// `z.string().trim().min(…).max(…)`.
pub fn trimmed(length: RangeInclusive<usize>) -> impl Fn(&Json) -> Result<&str, No> {
    move |value| value.as_str().map(js::trim).filter(|text| length.contains(&js::len(text))).ok_or(No)
}

/// `z.enum([…])`.
pub fn one_of(names: &'static [&'static str]) -> impl Fn(&Json) -> Result<&'static str, No> {
    move |value| names.iter().find(|name| value.as_str() == Some(**name)).copied().ok_or(No)
}

/// `z.number().int().min(…).max(…)`.
pub fn integer(range: RangeInclusive<i64>) -> impl Fn(&Json) -> Result<i64, No> {
    move |value| whole(value.as_f64().ok_or(No)?, &range)
}

/// `z.array(…).min(…).max(…)`.
pub fn array<'a, T>(
    length: RangeInclusive<usize>,
    read: impl Fn(&'a Json) -> Result<T, No>,
) -> impl Fn(&'a Json) -> Result<Vec<T>, No> {
    move |value| value.as_array().filter(|items| length.contains(&items.len())).ok_or(No)?.iter().map(&read).collect()
}

fn whole(value: f64, range: &RangeInclusive<i64>) -> Result<i64, No> {
    let is_safe = value.fract() == 0.0 && value.abs() <= js::MAX_SAFE_INTEGER as f64;
    Some(value as i64).filter(|value| is_safe && range.contains(value)).ok_or(No)
}

/// `z.string().datetime()`: a date there is, `T`, a time with seconds, and `Z`, or an offset where `offset` is said.
pub fn datetime(text: &str, offset: bool) -> Option<At> {
    let shaped = |part: &[u8], shape: &str| {
        part.len() == shape.len()
            && part.iter().zip(shape.bytes()).all(|(c, s)| if s == b'0' { c.is_ascii_digit() } else { *c == s })
    };
    let bytes = text.as_bytes();
    if !bytes.get(..19).is_some_and(|start| shaped(start, "0000-00-00T00:00:00")) {
        return None;
    }
    let mut rest = &text[19..];
    let mut fraction = "";
    if let Some(after) = rest.strip_prefix('.') {
        let end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        if end == 0 {
            return None;
        }
        (fraction, rest) = after.split_at(end);
    }
    let zone = rest.as_bytes();
    let hours = |from: usize| text_number(&rest[from..from + 2]);
    let is_offset = || {
        offset
            && zone.len() == 6
            && matches!(zone[0], b'+' | b'-')
            && shaped(&zone[1..], "00:00")
            && hours(1) <= 23
            && hours(4) <= 59
    };
    if rest != "Z" && !is_offset() {
        return None;
    }
    let (hour, minute, second) = (text_number(&text[11..13]), text_number(&text[14..16]), text_number(&text[17..19]));
    let day = At::parse(&text[..10])?;
    // `At::parse` takes the 31st of a short month for the next one's 1st, which Zod does not.
    if day.to_string()[..10] != text[..10] || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let fraction: String = fraction.chars().take(3).collect();
    At::parse(&format!("{}.{fraction:0<3}{rest}", &text[..19]))
}

fn text_number(digits: &str) -> u32 {
    digits.parse().unwrap_or(u32::MAX)
}

/// A `query` schema's fields. Each is optional: `None` when it is not in the address.
impl Query {
    /// `z.string().min(…).max(…).optional()`.
    pub fn text(&self, name: &str, length: RangeInclusive<usize>) -> Result<Option<&str>, Invalid> {
        self.checked(name, |text| Some(text).filter(|text| length.contains(&js::len(text))))
    }

    /// `z.string().trim().min(…).max(…).optional()`.
    pub fn trimmed(&self, name: &str, length: RangeInclusive<usize>) -> Result<Option<&str>, Invalid> {
        self.checked(name, |text| Some(js::trim(text)).filter(|text| length.contains(&js::len(text))))
    }

    /// `z.enum([…]).optional()`.
    pub fn one_of(&self, name: &str, names: &'static [&'static str]) -> Result<Option<&'static str>, Invalid> {
        self.checked(name, |text| names.iter().find(|name| text == **name).copied())
    }

    /// `z.coerce.number().int().min(…).max(…).optional()`: an empty text is 0.
    pub fn integer(&self, name: &str, range: RangeInclusive<i64>) -> Result<Option<i64>, Invalid> {
        self.checked(name, |text| whole(js::number(text), &range).ok())
    }

    fn checked<'a, T>(&'a self, name: &str, read: impl FnOnce(&'a str) -> Option<T>) -> Result<Option<T>, Invalid> {
        self.last(name).map(|text| read(text).ok_or(Invalid::Query)).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Json {
        Json::parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn a_time_is_written_as_zod_wants_it() {
        for good in ["2026-01-31T00:00:00Z", "2028-02-29T23:59:59.123456Z"] {
            assert!(datetime(good, false).is_some(), "{good}");
        }
        assert_eq!(datetime("2026-01-01T01:00:00+01:00", true), datetime("2026-01-01T00:00:00Z", false));
        for bad in [
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-01T00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00:00",
            "2026-01-01t00:00:00Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00+01:00",
        ] {
            assert!(datetime(bad, false).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_field_is_there_or_not_and_null_is_neither() {
        let value = json(r#"{"a":true,"n":null,"s":" é ","i":3,"f":1.5,"l":["x"]}"#);
        let fields = object(&value).unwrap();
        assert_eq!(fields.must("a", boolean), Ok(true));
        assert_eq!((fields.maybe("n", boolean), fields.maybe("z", boolean)), (Err(No), Ok(None)));
        assert_eq!((fields.nullable("n", boolean), fields.nullable("z", boolean)), (Ok(Some(None)), Ok(None)));
        assert_eq!((fields.must("s", text(3..=3)), fields.must("s", trimmed(1..=1))), (Ok(" é "), Ok("é")));
        assert_eq!((fields.must("i", integer(0..=3)), fields.must("i", integer(0..=2))), (Ok(3), Err(No)));
        assert_eq!((fields.must("f", integer(0..=3)), fields.must("s", integer(0..=3))), (Err(No), Err(No)));
        assert_eq!(fields.must("l", array(1..=1, one_of(&["x"]))), Ok(vec!["x"]));
        assert!(fields.only(&["a"]).is_err() && object(&json("[]")).is_err() && object(&Json::Null).is_err());
    }
}
