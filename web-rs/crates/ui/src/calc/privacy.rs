//! The sums of /settings/privacy: the muted words (`lib/feed/muted-import.ts`, `muted-expiry.ts`,
//! `MutedWordsPanel.tsx`).

/// `MAX_MUTED_WORDS`.
pub const MOST: usize = 100;
/// `MAX_MUTED_WORD_LEN`, in the UTF-16 units a browser counts.
const LONGEST: usize = 50;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// What a mute of this length lasts, or none for one that holds until it is removed (`MUTE_DURATIONS`).
pub fn lasts(choice: &str) -> Option<i64> {
    match choice {
        "day" => Some(DAY),
        "week" => Some(7 * DAY),
        "month" => Some(30 * DAY),
        _ => None,
    }
}

/// A word as it is kept: trimmed, in small letters, no longer than the server takes.
pub fn word(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    let mut units = 0;
    lower
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= LONGEST
        })
        .collect()
}

/// The words a file holds: one a line, commas or semicolons, or a JSON array of strings.
fn entries(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.starts_with('[')
        && let Ok(serde_json::Value::Array(listed)) = serde_json::from_str(text)
    {
        return listed.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    }
    text.split(['\n', '\r', ',', ';']).map(str::to_owned).collect()
}

/// The list with what the file adds after it, and how many that was.
pub fn merged(current: &[String], file: &str) -> (Vec<String>, usize) {
    let mut words = current.to_vec();
    let mut added = 0;
    for raw in entries(file) {
        if words.len() >= MOST {
            break;
        }
        let new = word(&raw);
        if new.is_empty() || words.contains(&new) {
            continue;
        }
        words.push(new);
        added += 1;
    }
    (words, added)
}

/// The file the list is saved as.
pub fn file(words: &[String]) -> String {
    let mut out = words.join("\n");
    if !words.is_empty() {
        out.push('\n');
    }
    out
}

/// `3d`, `5h` or `12m`: what is left of a timed mute.
pub fn left(at: i64, now: i64) -> String {
    let ms = (at - now).max(0);
    let up = |unit: i64| (ms + unit - 1) / unit;
    if ms >= DAY {
        format!("{}d", up(DAY))
    } else if ms >= 3_600_000 {
        format!("{}h", up(3_600_000))
    } else {
        format!("{}m", up(60_000).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_adds_what_is_new_as_the_server_keeps_it() {
        let had = vec!["spoiler".to_owned()];
        assert_eq!(
            merged(&had, " Spoiler;Ending,\nplot "),
            (vec!["spoiler".into(), "ending".into(), "plot".into()], 2)
        );
        assert_eq!(merged(&had, r#"["A", 1, "b"]"#).1, 2);
        assert_eq!(merged(&had, "  "), (had.clone(), 0));
        assert_eq!(word(&"é".repeat(60)).chars().count(), 50);
        assert_eq!(file(&had), "spoiler\n");
    }

    #[test]
    fn time_left_rounds_up() {
        assert_eq!(left(DAY + 1, 0), "2d");
        assert_eq!(left(3_600_000, 0), "1h");
        assert_eq!(left(0, 5), "1m");
    }
}
