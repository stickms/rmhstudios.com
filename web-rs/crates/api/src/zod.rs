//! What Zod says of a value it refuses, for an endpoint with `verboseValidationErrors`: the first issue's message, in
//! Zod's English. Read the fields in the schema's order and stop at the first that fails.

use crate::endpoint::Invalid;
use crate::js::{self, At, Json};
use crate::reply::Reply;

/// The message of the first issue.
#[derive(Debug, PartialEq, Eq)]
pub struct Issue(pub String);

impl From<Issue> for Invalid {
    fn from(issue: Issue) -> Invalid {
        Invalid::Saying(Box::new(Reply::error(400, &issue.0)))
    }
}

fn received(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(value) if value.is_null() => "null",
        Some(value) if value.as_array().is_some() => "array",
        Some(value) if value.as_object().is_some() => "object",
        Some(value) if value.as_str().is_some() => "string",
        Some(value) if value.as_bool().is_some() => "boolean",
        Some(value) => match value.as_f64() {
            Some(number) if number == f64::INFINITY => "Infinity",
            Some(number) if number == f64::NEG_INFINITY => "-Infinity",
            _ => "number",
        },
    }
}

fn wrong(expected: &str, value: Option<&Json>) -> Issue {
    Issue(format!("Invalid input: expected {expected}, received {}", received(value)))
}

/// `z.object(…)`: the object to take fields of.
pub fn object(value: Option<&Json>) -> Result<&Json, Issue> {
    value.filter(|value| value.as_object().is_some()).ok_or_else(|| wrong("object", value))
}

fn sized(text: &str, least: usize, most: usize) -> Result<&str, Issue> {
    let length = js::points(text);
    if length < least {
        Err(Issue(format!("Too small: expected string to have >={least} characters")))
    } else if length > most {
        Err(Issue(format!("Too big: expected string to have <={most} characters")))
    } else {
        Ok(text)
    }
}

/// `z.string().trim().min(least).max(most)`.
pub fn trimmed(value: Option<&Json>, least: usize, most: usize) -> Result<&str, Issue> {
    let text = value.and_then(Json::as_str).ok_or_else(|| wrong("string", value))?;
    sized(js::trim(text), least, most)
}

/// `z.string().min(least).max(most)`.
pub fn text(value: Option<&Json>, least: usize, most: usize) -> Result<&str, Issue> {
    sized(value.and_then(Json::as_str).ok_or_else(|| wrong("string", value))?, least, most)
}

/// `z.array(item).min(least).max(most)`: the items are read before the length is looked at.
pub fn array<'a, T>(
    value: Option<&'a Json>,
    least: usize,
    most: usize,
    item: impl Fn(&'a Json) -> Result<T, Issue>,
) -> Result<Vec<T>, Issue> {
    let items = value.and_then(Json::as_array).ok_or_else(|| wrong("array", value))?;
    let read = items.iter().map(item).collect::<Result<Vec<T>, Issue>>()?;
    if read.len() < least {
        Err(Issue(format!("Too small: expected array to have >={least} items")))
    } else if read.len() > most {
        Err(Issue(format!("Too big: expected array to have <={most} items")))
    } else {
        Ok(read)
    }
}

/// `z.enum([…])`.
pub fn one_of(value: Option<&Json>, names: &'static [&'static str]) -> Result<&'static str, Issue> {
    names.iter().find(|name| value.and_then(Json::as_str) == Some(**name)).copied().ok_or_else(|| {
        let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        Issue(format!("Invalid option: expected one of {}", names.join("|")))
    })
}

/// The pattern of `z.string().datetime()`: a day that there is, a time with seconds, and `Z`.
pub fn moment(text: &str) -> Option<At> {
    let b = text.as_bytes();
    let shape = b"0000-00-00T00:00:00";
    let fits = b.len() > shape.len()
        && b.last() == Some(&b'Z')
        && shape.iter().zip(b).all(|(want, got)| if *want == b'0' { got.is_ascii_digit() } else { want == got });
    if !fits {
        return None;
    }
    let rest = &b[shape.len()..b.len() - 1];
    if !rest.is_empty() && !(rest.len() > 1 && rest[0] == b'.' && rest[1..].iter().all(u8::is_ascii_digit)) {
        return None;
    }
    let number = |from: usize, to: usize| text[from..to].parse::<u32>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => 0,
    };
    let clock = number(11, 13)? <= 23 && number(14, 16)? <= 59 && number(17, 19)? <= 59;
    // Past milliseconds, JavaScript drops the digits.
    let cut = text.len().min(shape.len() + 4);
    let kept = if rest.is_empty() { text.to_owned() } else { format!("{}Z", &text[..cut.min(text.len() - 1)]) };
    (day >= 1 && day <= days && clock).then(|| At::parse(&kept))?
}

/// `z.string().datetime()`.
pub fn datetime(value: Option<&Json>) -> Result<At, Issue> {
    let text = value.and_then(Json::as_str).ok_or_else(|| wrong("string", value))?;
    moment(text).ok_or_else(|| Issue("Invalid ISO datetime".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An emoji is one character to Zod and two units to `length`.
    #[test]
    fn a_text_is_as_long_as_zod_counts_it() {
        let emoji = |n: usize| Json::parse(format!("\"{}\"", "👍".repeat(n)).as_bytes()).expect("JSON");
        assert!(trimmed(Some(&emoji(120)), 1, 120).is_ok());
        assert!(text(Some(&emoji(64)), 1, 64).is_ok());
        let long = Issue("Too big: expected string to have <=120 characters".to_owned());
        assert_eq!(trimmed(Some(&emoji(121)), 1, 120), Err(long));
        let short = Issue("Too small: expected string to have >=2 characters".to_owned());
        assert_eq!(text(Some(&emoji(1)), 2, 60), Err(short));
    }

    #[test]
    fn a_moment_is_as_zod_takes_it() {
        for good in ["2026-01-02T03:04:05Z", "2024-02-29T23:59:59.123456Z"] {
            assert!(moment(good).is_some(), "{good}");
        }
        for bad in [
            "2026-01-02T03:04Z",
            "2026-02-29T00:00:00Z",
            "2026-01-02T24:00:00Z",
            "2026-01-02T03:04:05+00:00",
            "2026-01-02 03:04:05Z",
            "2026-01-02T03:04:05.Z",
            "2026-01-02",
            "é026-01-02T03:04:05Z",
        ] {
            assert!(moment(bad).is_none(), "{bad}");
        }
        assert_eq!(moment("2026-01-02T03:04:05.1239Z"), At::parse("2026-01-02T03:04:05.123Z"));
    }
}
