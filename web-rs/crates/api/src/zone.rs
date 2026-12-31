//! Wall-clock time in a member's zone (`lib/calendar/tz.ts`). The zone rules are the database's; the arithmetic on them
//! is the TypeScript's, so a time that a change of clocks skips or repeats comes out as it does there.

use crate::App;
use crate::fail::Fail;
use crate::js::{At, DAY};

pub enum Zone {
    /// `+05:30`, in milliseconds east of UTC.
    Fixed(i64),
    Named(String),
}

/// `[+-]HH`, `[+-]HHMM` or `[+-]HH:MM`, which `Intl` takes for a zone.
fn offset(name: &str) -> Option<i64> {
    let (sign, rest) = match name.as_bytes().first()? {
        b'+' => (1, &name[1..]),
        b'-' => (-1, &name[1..]),
        _ => return None,
    };
    let digits: String = match rest.len() {
        2 => format!("{rest}00"),
        4 => rest.to_owned(),
        5 if rest.as_bytes()[2] == b':' => format!("{}{}", &rest[..2], &rest[3..]),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes): (i64, i64) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    (hours < 24 && minutes < 60).then_some(sign * (hours * 60 + minutes) * 60_000)
}

impl Zone {
    pub const UTC: Zone = Zone::Fixed(0);

    /// The zone of a name, when it is surely one that `Intl` knows too. None for every other text: the caller says
    /// whether that refuses, means UTC or goes to Node.
    pub async fn find(app: &App, name: &str) -> Result<Option<Zone>, Fail> {
        if name.eq_ignore_ascii_case("utc") {
            return Ok(Some(Zone::UTC));
        }
        if let Some(offset) = offset(name) {
            return Ok(Some(Zone::Fixed(offset)));
        }
        let sql = r#"select name from pg_timezone_names where lower(name) = lower($1)
            and name not like 'posix/%' and name not like 'right/%'
            and name not in ('Factory', 'localtime', 'posixrules') limit 1"#;
        let Some(row) = app.db.one("zone.byName", sql, &[&name.to_owned()]).await? else { return Ok(None) };
        Ok(Some(Zone::Named(row.try_get(0)?)))
    }

    /// The offset from UTC at each instant, to the whole minute as `zoneOffsetMs` has it.
    pub async fn offsets(&self, app: &App, at: &[i64]) -> Result<Vec<i64>, Fail> {
        match self {
            Zone::Fixed(offset) => Ok(vec![*offset; at.len()]),
            Zone::Named(name) => {
                let floored: Vec<At> = at.iter().map(|ms| At(ms.div_euclid(60_000) * 60_000)).collect();
                let sql = r#"select date_trunc('minute', (t at time zone 'UTC') at time zone $2)
                    from unnest($1::timestamp[]) with ordinality as x(t, n) order by n"#;
                let rows = app.db.all("zone.offsets", sql, &[&floored, name]).await?;
                rows.iter().zip(&floored).map(|(row, at)| Ok(row.try_get::<_, At>(0)?.0 - at.0)).collect()
            }
        }
    }

    pub async fn offset_at(&self, app: &App, ms: i64) -> Result<i64, Fail> {
        self.offsets(app, &[ms]).await?.first().copied().ok_or_else(|| Fail::broke("no offset"))
    }

    /// `dayOf`, as days since 1970.
    pub async fn day_of(&self, app: &App, at: At) -> Result<i64, Fail> {
        Ok((at.0 + self.offset_at(app, at.0).await?).div_euclid(DAY))
    }

    /// `wallToUtcMs`: `wall` is what the clocks read, written as if it were UTC.
    pub async fn wall_to_utc(&self, app: &App, wall: i64) -> Result<At, Fail> {
        let first_offset = self.offset_at(app, wall).await?;
        let first = wall - first_offset;
        let second_offset = self.offset_at(app, first).await?;
        Ok(At(if second_offset == first_offset { first } else { wall - second_offset }))
    }
}

/// `YYYY-MM-DD` of a day since 1970.
pub fn key(day: i64) -> String {
    let (year, month, date) = At(day * DAY).date();
    format!("{year:04}-{month:02}-{date:02}")
}

/// `parseDay`: a real day written `YYYY-MM-DD`, as days since 1970.
pub fn parse_key(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, b)| if at == 4 || at == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return None;
    }
    let day = At::parse(text)?.0.div_euclid(DAY);
    (key(day) == text).then_some(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_real_or_nothing() {
        assert_eq!(parse_key("1970-01-02"), Some(1));
        assert_eq!(parse_key("2026-02-30"), None);
        assert_eq!(parse_key("2026-2-03"), None);
        assert_eq!(key(0), "1970-01-01");
        assert_eq!(offset("+05:30"), Some(19_800_000));
        assert_eq!(offset("-0800"), Some(-28_800_000));
        assert_eq!(offset("+25"), None);
    }
}
