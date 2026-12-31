//! What `bridge.ts` asks Node's `Intl` for, from the committed `web-rs/data` (docs/no-react.md, task 2). Not yet used
//! by `bridge.rs`. `scripts/web-rs/snapshot.ts --check` holds the files to a build.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use site_ui::dates::DayWords;

fn read<T: DeserializeOwned>(name: &str, json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("web-rs/data/{name}.json: {e}"))
}

/// How each language writes a day, by its code. English has none.
pub fn days() -> Result<HashMap<String, DayWords>, String> {
    read("days", include_str!("../../../data/days.json"))
}

/// The time zones `Intl` knows by three letters, each as its place.
pub fn zones() -> Result<HashMap<String, String>, String> {
    read("api.zones", include_str!("../../../data/api.zones.json"))
}

/// `\p{Diacritic}`, by the first and last character of each run.
pub fn diacritics() -> Result<Vec<(u32, u32)>, String> {
    read("api.diacritics", include_str!("../../../data/api.diacritics.json"))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn the_tables_read_as_the_bridge_reads_them() -> Result<(), String> {
        let days = days()?;
        assert_eq!(days.len(), 8);
        assert!(
            days.values().all(|words| words
                .0
                .iter()
                .flatten()
                .all(|text| text.contains("{d}") || text.contains("{y}")))
        );
        assert!(zones()?.values().all(|place| !place.is_empty()));
        let runs = diacritics()?;
        assert!(runs.iter().all(|(first, last)| first <= last));
        assert!(runs.windows(2).all(|pair| pair[0].1 + 1 < pair[1].0));
        Ok(())
    }

    /// On a machine with a build, against what it wrote.
    #[test]
    fn the_tables_are_the_builds() -> Result<(), String> {
        let built = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.output/server/web-rs.json");
        let Ok(text) = std::fs::read(built) else { return Ok(()) };
        let built: Value = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
        let days: HashMap<_, _> = days()?.into_iter().map(|(code, words)| (code, words.0)).collect();
        assert_eq!(json!(days), built["days"]);
        assert_eq!(json!(zones()?), built["api"]["zones"]);
        assert_eq!(json!(diacritics()?), built["api"]["diacritics"]);
        Ok(())
    }
}
