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
    move |value| value.as_str().filter(|text| length.contains(&js::points(text))).ok_or(No)
}

/// `z.string().trim().min(…).max(…)`.
pub fn trimmed(length: RangeInclusive<usize>) -> impl Fn(&Json) -> Result<&str, No> {
    move |value| value.as_str().map(js::trim).filter(|text| length.contains(&js::points(text))).ok_or(No)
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

/// A `query` schema's fields. Each is optional: `None` when it is not in the address.
impl Query {
    /// `z.string().min(…).max(…).optional()`.
    pub fn text(&self, name: &str, length: RangeInclusive<usize>) -> Result<Option<&str>, Invalid> {
        self.checked(name, |text| Some(text).filter(|text| length.contains(&js::points(text))))
    }

    /// `z.string().trim().min(…).max(…).optional()`.
    pub fn trimmed(&self, name: &str, length: RangeInclusive<usize>) -> Result<Option<&str>, Invalid> {
        self.checked(name, |text| Some(js::trim(text)).filter(|text| length.contains(&js::points(text))))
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

/// `z.string().datetime()`: a day that there is, a time with its seconds, and `Z`.
pub fn is_datetime(text: &str) -> bool {
    let Some((day, time)) = text.strip_suffix('Z').and_then(|text| text.split_once('T')) else { return false };
    let (clock, fraction) = time.split_once('.').map_or((time, None), |(clock, rest)| (clock, Some(rest)));
    clock.len() == 8
        && !clock.starts_with("24")
        && fraction.is_none_or(|rest| !rest.is_empty())
        && At::parse(text).is_some()
        && At::parse(day).is_some_and(|at| at.to_string().starts_with(day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Json {
        Json::parse(text.as_bytes()).unwrap()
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
        // Characters are counted, as this version of Zod does: one emoji does not pass for two.
        let value = json(r#"{"e":"👍"}"#);
        let emoji = object(&value).unwrap();
        assert_eq!((emoji.must("e", text(1..=1)), emoji.must("e", trimmed(2..=9))), (Ok("👍"), Err(No)));
        assert_eq!(fields.must("l", array(1..=1, one_of(&["x"]))), Ok(vec!["x"]));
        assert!(fields.only(&["a"]).is_err() && object(&json("[]")).is_err() && object(&Json::Null).is_err());
    }

    #[test]
    fn a_day_there_is_not_is_no_date() {
        for good in ["2024-02-29T00:00:00Z", "2026-12-31T23:59:59.123456789Z"] {
            assert!(is_datetime(good), "{good}");
        }
        for bad in [
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:00+00:00Z",
            "2026-01-01 00:00:00Z",
            "2026-01-01T00:00:00z",
            "2026-01-01",
        ] {
            assert!(!is_datetime(bad), "{bad}");
        }
    }
}
