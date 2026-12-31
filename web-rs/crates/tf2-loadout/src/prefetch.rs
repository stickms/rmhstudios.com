//! Files the player is likely to ask for next (what is under the pointer, another class's body), fetched before they
//! are, so that the browser has them. The viewer asks for the same addresses, so nothing is fetched twice.
//!
//! Never on a connection where that costs something, never while the page is hidden, two at a time, and only the latest
//! few wishes: a new one matters more than an old one that has not begun.

const MOST_AT_ONCE: usize = 2;
const MOST_WAITING: usize = 6;

/// `effective_type` as `navigator.connection` says it, empty where the browser says nothing.
pub fn may_prefetch(hidden: bool, save_data: bool, effective_type: &str) -> bool {
    !hidden && !save_data && !matches!(effective_type, "2g" | "slow-2g")
}

/// Say what is wanted with `ask`, then fetch what `take` gives until it gives nothing, and say `done` for each.
#[derive(Debug, Default)]
pub struct Prefetch {
    /// Those asked for before, on their way or here. Each is fetched once in a page's life.
    seen: Vec<String>,
    waiting: Vec<String>,
    running: usize,
}

impl Prefetch {
    pub fn ask(&mut self, urls: impl IntoIterator<Item = String>) {
        for url in urls {
            if !self.seen.contains(&url) {
                self.seen.push(url.clone());
                self.waiting.push(url);
            }
        }
        let over = self.waiting.len().saturating_sub(MOST_WAITING);
        for url in self.waiting.drain(..over) {
            self.seen.retain(|had| *had != url);
        }
    }

    pub fn take(&mut self) -> Option<String> {
        if self.running >= MOST_AT_ONCE || self.waiting.is_empty() {
            return None;
        }
        self.running += 1;
        Some(self.waiting.remove(0))
    }

    /// One that failed may be asked for again.
    pub fn done(&mut self, url: &str, came: bool) {
        self.running = self.running.saturating_sub(1);
        if !came {
            self.seen.retain(|had| had != url);
        }
    }
}
