//! The three files of STATUS_DATA_DIR (persist.go), in go-services' own format.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{Bucket, Counters, Sample, nz};

pub const HISTORY_FILE: &str = "status-history.json";
pub const EXTENDED_FILE: &str = "status-extended.json";
pub const INCIDENTS_FILE: &str = "status-incidents.json";

/// What the history file has no room for.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Extended {
    #[serde(deserialize_with = "nz")]
    pub version: i64,
    #[serde(deserialize_with = "nz")]
    pub daily: BTreeMap<String, Option<Vec<Bucket>>>,
    #[serde(deserialize_with = "nz")]
    pub recent: BTreeMap<String, Option<Vec<Sample>>>,
    #[serde(deserialize_with = "nz")]
    pub counters: BTreeMap<String, Option<Counters>>,
}

/// STATUS_DATA_DIR, else `/app/db` when it is there, else `./db`.
pub fn resolve_history_path(data_dir: &str) -> PathBuf {
    let dir = if !data_dir.is_empty() {
        data_dir
    } else if Path::new("/app/db").is_dir() {
        "/app/db"
    } else {
        "db"
    };
    Path::new(dir).join(HISTORY_FILE)
}

/// A temporary file and a rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}
