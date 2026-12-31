//! One open bingo set: what is on the page, what the account (or this device) holds, and what goes between them
//! (`lib/toolbox/bingo-sync.ts`). Nothing here waits or sends: the browser asks what to do next and tells it what came
//! back.
//!
//! Every change shows at once and is saved a moment after the last one. A save names the version it was made from, so
//! when someone else saved first the server refuses it; their set is read, what changed here is put on top and the save
//! goes again.

use serde::{Deserialize, Serialize};

use super::{Setup, merge, same, saved};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Owner {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub username: Option<String>,
    pub image: Option<String>,
}

impl Owner {
    pub fn shown(&self) -> &str {
        [&self.name, &self.handle, &self.username]
            .into_iter()
            .flatten()
            .find(|n| !n.is_empty())
            .map_or("", String::as_str)
    }
}

/// `BingoSetView`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub setup: Setup,
    pub visibility: String,
    pub role: String,
    /// Names what a save was made from.
    pub version: String,
    /// Changes with anything here, for `since`.
    pub tag: String,
    #[serde(default)]
    pub owner: Option<Owner>,
    #[serde(default)]
    pub member: bool,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub hidden: bool,
}

impl View {
    pub fn viewer(&self) -> bool {
        self.role == "viewer"
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Loading,
    /// Private, deleted or never there.
    Missing,
    /// No answer.
    Failed,
    Open,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Saving {
    #[default]
    Saved,
    Saving,
    /// The last save got no answer and goes again by itself.
    Trying,
    /// The set can no longer be saved to.
    Closed,
}

/// What a change asks of the timer.
#[derive(Debug, PartialEq)]
pub enum Timer {
    /// Save in this many milliseconds.
    Set(u32),
    /// Nothing to save: stop the timer.
    Stop,
}

/// What a refused save asks for.
#[derive(Debug, PartialEq)]
pub enum Then {
    /// Someone saved first: read their set, then give it to [`Sync::reread`].
    Reread,
    /// Try again in this many milliseconds.
    Retry(u32),
    /// Give up.
    Stop,
}

const RETRY_MS: [u32; 3] = [3000, 8000, 20_000];

#[derive(Default)]
pub struct Sync {
    pub status: Status,
    pub saving: Saving,
    pub setup: Setup,
    pub view: Option<View>,
    /// The set as last read or saved: what `setup` is compared with and merged against.
    base: Setup,
    version: String,
    sent: Option<Setup>,
    tries: usize,
    pub running: bool,
    delay: u32,
}

impl Sync {
    pub fn new(delay: u32) -> Sync {
        Sync { delay, ..Sync::default() }
    }

    pub fn dirty(&self) -> bool {
        !same(&self.base, &self.setup)
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn tag(&self) -> &str {
        self.view.as_ref().map_or("", |view| &view.tag)
    }

    /// The first read. An error is the answer's status.
    pub fn opened(&mut self, answer: Result<View, u16>) {
        match answer {
            Ok(view) => self.take(view),
            Err(status) => self.status = if status == 404 { Status::Missing } else { Status::Failed },
        }
    }

    /// Someone's latest: theirs, with whatever changed here since the last one on top.
    pub fn take(&mut self, view: View) {
        let first = self.status != Status::Open;
        self.setup =
            if first || view.viewer() { view.setup.clone() } else { merge(&self.base, &self.setup, &view.setup) };
        self.base = view.setup.clone();
        self.version.clone_from(&view.version);
        self.view = Some(view);
        self.status = Status::Open;
    }

    pub fn change(&mut self, edit: impl FnOnce(&mut Setup)) -> Option<Timer> {
        edit(&mut self.setup);
        if self.saving == Saving::Closed {
            return None;
        }
        Some(self.schedule())
    }

    pub fn schedule(&mut self) -> Timer {
        if !self.dirty() {
            if !self.running {
                self.saving = Saving::Saved;
            }
            return Timer::Stop;
        }
        if self.saving != Saving::Trying {
            self.saving = Saving::Saving;
        }
        Timer::Set(self.delay)
    }

    /// What to send now, if anything. After [`Sync::accepted`] ask again: more may have been typed meanwhile.
    pub fn to_send(&mut self) -> Option<(Setup, String)> {
        if self.status != Status::Open || self.saving == Saving::Closed {
            return None;
        }
        if !self.dirty() {
            self.saving = Saving::Saved;
            self.running = false;
            return None;
        }
        self.running = true;
        self.sent = Some(self.setup.clone());
        Some((self.setup.clone(), self.version.clone()))
    }

    pub fn accepted(&mut self, version: String) {
        self.version = version;
        if let Some(sent) = self.sent.take() {
            self.base = saved(&sent);
        }
        self.tries = 0;
    }

    pub fn refused(&mut self, status: u16) -> Then {
        if status == 409 {
            return Then::Reread;
        }
        self.running = false;
        if matches!(status, 401 | 403 | 404) {
            self.saving = Saving::Closed;
            return Then::Stop;
        }
        self.saving = Saving::Trying;
        let wait = RETRY_MS[self.tries.min(RETRY_MS.len() - 1)];
        self.tries += 1;
        Then::Retry(wait)
    }

    /// The set read after a 409. None when it has not changed.
    pub fn reread(&mut self, answer: Result<Option<View>, u16>) -> Option<Then> {
        match answer {
            Ok(Some(view)) => {
                let viewer = view.viewer();
                self.take(view);
                if viewer {
                    self.saving = Saving::Saved;
                    self.running = false;
                    return Some(Then::Stop);
                }
                None
            }
            Ok(None) => None,
            Err(status) => Some(self.refused(if status == 409 { 0 } else { status })),
        }
    }

    /// Whether to read the set again, for a page that may be watching someone else edit.
    pub fn may_check(&self) -> bool {
        self.status == Status::Open && !self.running && self.saving != Saving::Closed
    }

    /// What a check read, begun at `version`. Quiet about one that got no answer: the next may.
    pub fn checked(&mut self, version: &str, answer: Result<Option<View>, u16>) -> Option<Timer> {
        match answer {
            Ok(Some(view)) => {
                // A save went out meanwhile, and it has met this change or is about to.
                if self.running || version != self.version {
                    return None;
                }
                self.take(view);
                Some(self.schedule())
            }
            Err(404) => {
                if self.view.as_ref().is_some_and(View::viewer) {
                    self.status = Status::Missing;
                } else {
                    self.saving = Saving::Closed;
                }
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
