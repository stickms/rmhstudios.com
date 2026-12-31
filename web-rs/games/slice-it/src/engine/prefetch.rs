//! O5: which songs' audio is warm in the browser's cache (`prefetch.ts`, its bookkeeping). The screen does the fetching:
//! ask `begin`, fetch the song and then its audio, and say `done`.

#[derive(Clone, Debug, Default)]
pub struct Prefetch {
    warmed: Vec<String>,
    in_flight: Vec<String>,
}

impl Prefetch {
    /// True when a fetch should start now: not for no song, one already warm or one under way.
    pub fn begin(&mut self, song_id: &str) -> bool {
        if song_id.is_empty() || self.is_prefetched(song_id) || self.in_flight.iter().any(|id| id == song_id) {
            return false;
        }
        self.in_flight.push(song_id.to_owned());
        true
    }

    /// `warm` only when the whole body of the audio arrived. A failure is not reported anywhere.
    pub fn done(&mut self, song_id: &str, warm: bool) {
        let before = self.in_flight.len();
        self.in_flight.retain(|id| id != song_id);
        if warm && self.in_flight.len() < before {
            self.warmed.push(song_id.to_owned());
        }
    }

    pub fn is_prefetched(&self, song_id: &str) -> bool {
        self.warmed.iter().any(|id| id == song_id)
    }

    pub fn clear(&mut self) {
        self.warmed.clear();
        self.in_flight.clear();
    }
}
