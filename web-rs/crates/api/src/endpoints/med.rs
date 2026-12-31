//! What the Med Schools files share: the rules of `features/medschools/engine` that both the private reads and the
//! saved lists check, and the lock of a member's writes.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::db::Tx;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::valid::No;

/// The catalogues and data files of the school pages, as the build has them (`med` in `scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogue {
    /// The kinds of the report facts, then of the curriculum facts, each in the page's order.
    pub fact_kinds: Vec<String>,
    pub curriculum_kinds: Vec<String>,
    /// The kinds of a class profile's figures.
    pub profile_kinds: Vec<String>,
    /// The name of each report, by its id.
    pub msar_reports: HashMap<String, String>,
    pub msar_page_url: String,
    /// The themes of a secondary prompt, in the order they are shown.
    pub theme_ids: Vec<String>,
    /// A school's own pages, by its slug.
    pub links: HashMap<String, Links>,
    /// The clock a school of each state keeps.
    pub state_zones: HashMap<String, String>,
}

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Links {
    pub website_url: Option<String>,
    pub admissions_url: Option<String>,
    pub mdphd_url: Option<String>,
}

pub const LIST_NAME: usize = 60;
pub const NOTE: usize = 500;
pub const LISTS: usize = 20;
pub const ITEMS_PER_LIST: usize = 200;

/// `HOME_STATE_CODES`.
const HOME_STATES: [&str; 56] = [
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS", "KY", "LA", "ME",
    "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY", "NC", "ND", "OH", "OK", "OR", "PA",
    "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV", "WI", "WY", "DC", "PR", "GU", "VI", "AS", "MP",
];

/// `SCHOOL_SLUG_RE`.
pub fn is_slug(text: &str) -> bool {
    (1..=80).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `cleanText`: NFC, no control character but the newline, trimmed, counted in code points.
pub fn clean_text(text: &str, most: usize) -> Option<String> {
    let text: String = text.nfc().collect();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text: String = text.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    let text = js::trim(&text);
    (!text.is_empty() && text.chars().count() <= most).then(|| text.to_owned())
}

/// `normalizeHomeState`: `Ok(None)` for nothing, `Err` for what is no state.
pub fn home_state(text: Option<&str>) -> Result<Option<String>, No> {
    let Some(text) = text else { return Ok(None) };
    let code = js::trim(text).to_uppercase();
    if code.is_empty() {
        return Ok(None);
    }
    if HOME_STATES.contains(&code.as_str()) { Ok(Some(code)) } else { Err(No) }
}

/// `cycleYearOf(now, 'SECONDARY')`: the entry year, which turns on the 1st of June.
pub fn current_cycle(now: At) -> i64 {
    let (year, month, _) = now.date();
    if month < 6 { year } else { year + 1 }
}

/// The key of `pg_advisory_xact_lock`, so that two tabs, on either server, write one after the other.
pub async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    let sql = "select pg_advisory_xact_lock(hashtextextended($1, 0))";
    tx.all("medschools.lock", sql, &[&key]).await?;
    Ok(())
}
