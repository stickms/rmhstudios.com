//! The account's copy: `cloud.ts`'s `CloudSave` and `cas-transport.ts`. What decides is `engine::cloud`; this asks.
//!
//! A write says which copy it expects, so a stale tab is refused (409) and nothing is written over unseen. One write is
//! under way at a time. A visitor makes no request.

use kit::Cx;
use kit::json::Raw;
use serde::{Deserialize, Serialize};

use crate::engine::cloud::{
    Choice, Device, Local, MOST_BYTES, PATH, ROOM_SYNC_MS, Save, Stamp, choose, parse_save, same_run,
};

use super::Msg;

/// What the menu says of where the run is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Guest,
    Account,
    Pending,
}

/// The row's `updatedAt` as last read or written. `None` is "the account has no row".
type Row = Option<Option<String>>;

#[derive(Default)]
pub struct Sync {
    pub identity: Option<String>,
    /// None until it is known: nothing is written over what was not seen.
    row: Row,
    pub stale: bool,
    /// The account holds what this build cannot read: it is left alone.
    unreadable: bool,
    last_sent: Option<Box<Save>>,
    pub in_flight: bool,
    queued: Option<Box<Save>>,
    account_resets: f64,
    last_room: Option<f64>,
    pub status: Status,
}

/// What resolving the two copies came to.
pub enum Resolved {
    /// The keys are as they should be; the store reads them again if `reload`.
    Ready {
        reload: bool,
        send: Option<Box<Save>>,
    },
    Conflict {
        local: Box<Save>,
        cloud: Box<Save>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body<'a> {
    save_data: &'a Save,
    expected_updated_at: &'a Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Read {
    save_data: Option<Raw>,
    updated_at: Option<Raw>,
}

/// A time as the server writes one; anything else is no time.
fn time(raw: Option<&Raw>) -> Option<String> {
    let text: String = kit::json::read(&raw?.0)?;
    let digits = text.bytes().take(4).filter(u8::is_ascii_digit).count();
    (digits == 4 && text.as_bytes().get(10) == Some(&b'T')).then_some(text)
}

impl Sync {
    pub fn new(identity: Option<String>) -> Self {
        let status = if identity.is_some() { Status::Pending } else { Status::Guest };
        Self { identity, status, ..Self::default() }
    }

    pub fn read(&self, cx: &mut Cx<Msg>) {
        cx.get(PATH, Msg::Loaded);
    }

    /// The account's copy out of the answer.
    fn learn(&mut self, answer: kit::Answer) -> Option<Box<Save>> {
        let Some(read) = answer.found::<Read>() else {
            self.row = None;
            return None;
        };
        self.stale = false;
        let data = read.save_data.filter(|raw| raw.0 != "null");
        let Some(data) = data else {
            self.row = Some(None);
            return None;
        };
        self.row = time(read.updated_at.as_ref()).map(Some);
        let parsed = parse_save(&data.0).map(Box::new);
        match &parsed {
            Some(save) => self.account_resets = self.account_resets.max(save.resets),
            None => self.unreadable = true,
        }
        parsed
    }

    pub fn resolve(&mut self, answer: kit::Answer, device: &mut Device, at: f64, cx: &mut Cx<Msg>) -> Resolved {
        let identity = self.identity.clone();
        let local = device.run(identity.as_deref());
        let cloud = self.learn(answer);
        let mut reload = false;
        // Another account's run is neither offered nor sent, and does not carry on into this one.
        if local == Local::Foreign && cloud.is_none() {
            super::clear(device, cx);
            reload = true;
        }
        let local = match local {
            Local::Run(save) => Some(save),
            _ => None,
        };
        let ready = |reload, send| Resolved::Ready { reload, send };
        match choose(local.as_deref(), cloud.as_deref()) {
            Choice::None => {
                self.status = Status::Pending;
                ready(reload, None)
            }
            Choice::Conflict => match (local, cloud) {
                (Some(local), Some(cloud)) => Resolved::Conflict { local, cloud },
                _ => ready(reload, None),
            },
            Choice::Cloud => {
                let Some(cloud) = cloud else { return ready(reload, None) };
                if !local.as_deref().is_some_and(|local| same_run(local, &cloud)) {
                    let when = if cloud.saved_at > 0.0 { cloud.saved_at } else { at };
                    super::write_local(device, &cloud, identity.clone(), when, cx);
                    reload = true;
                }
                self.last_sent = Some(cloud);
                self.status = Status::Account;
                ready(reload, None)
            }
            Choice::Local => {
                let Some(local) = local else { return ready(reload, None) };
                if cloud.as_deref().is_some_and(|cloud| same_run(cloud, &local)) {
                    self.last_sent = Some(local);
                    self.status = Status::Account;
                    ready(reload, None)
                } else {
                    self.status = Status::Pending;
                    ready(reload, Some(local))
                }
            }
        }
    }

    /// The player's answer to a conflict: this is the run in both places.
    pub fn keep(&self, mut save: Box<Save>) -> Box<Save> {
        save.resets = save.resets.max(self.account_resets);
        save
    }

    /// What may be sent, stamped with when: None when nothing is to be.
    fn payload(&mut self, save: &Save, at: f64) -> Option<Box<Save>> {
        if self.identity.is_none() || self.unreadable {
            return None;
        }
        let mut payload = save.clone();
        if payload.saved_at == 0.0 {
            payload.saved_at = at;
        }
        if kit::json::write(&payload).is_some_and(|text| text.len() > MOST_BYTES) {
            self.status = Status::Pending;
            return None;
        }
        if self.last_sent.as_deref().is_some_and(|sent| same_run(sent, &payload)) {
            return None;
        }
        Some(Box::new(payload))
    }

    pub fn write(&mut self, save: &Save, at: f64, cx: &mut Cx<Msg>) {
        let Some(payload) = self.payload(save, at) else { return };
        if self.in_flight {
            self.queued = Some(payload);
            return;
        }
        self.status = Status::Pending;
        // Refused until the account has been read again.
        let Some(expected) = self.row.as_ref().filter(|_| !self.stale) else { return };
        let body = Body { save_data: &payload, expected_updated_at: expected };
        cx.send("POST", PATH, Some(&body), Msg::Written);
        self.in_flight = true;
        self.last_sent = Some(payload);
    }

    /// As the page is left: it cannot wait for the write under way. The server refuses it if that one landed first.
    pub fn leaving(&mut self, save: &Save, at: f64, cx: &mut Cx<Msg>) {
        if !self.in_flight {
            return self.write(save, at, cx);
        }
        let Some(payload) = self.payload(save, at) else { return };
        let Some(expected) = self.row.as_ref().filter(|_| !self.stale) else { return };
        cx.tell("POST", PATH, Some(&Body { save_data: &payload, expected_updated_at: expected }));
        self.queued = None;
        self.last_sent = Some(payload);
    }

    pub fn written(&mut self, answer: kit::Answer, at: f64, cx: &mut Cx<Msg>) {
        self.in_flight = false;
        #[derive(Default, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        struct Wrote {
            updated_at: Option<Raw>,
        }
        if answer.status == 409 {
            self.stale = true;
            self.last_sent = None;
            self.queued = None;
            return;
        }
        if !answer.ok() {
            self.last_sent = None;
            self.status = Status::Pending;
        } else {
            // An accepted write whose answer cannot be read leaves the next expectation unknown.
            let wrote: Wrote = answer.found().unwrap_or_default();
            self.row = time(wrote.updated_at.as_ref()).map(Some);
            self.status = Status::Account;
        }
        if let Some(next) = self.queued.take() {
            self.write(&next, at, cx);
        }
    }

    /// `composeForUpload`: the run in the keys, stamped as this player's.
    pub fn compose(&self, device: &mut Device, at: f64, cx: &mut Cx<Msg>) -> Option<Box<Save>> {
        let Local::Run(mut save) = device.run(self.identity.as_deref()) else { return None };
        super::stamp(device, self.identity.clone(), at, save.resets, cx);
        save.saved_at = at;
        Some(save)
    }

    pub fn now(&mut self, device: &mut Device, at: f64, cx: &mut Cx<Msg>) {
        if self.identity.is_some()
            && let Some(save) = self.compose(device, at, cx)
        {
            self.write(&save, at, cx);
        }
    }

    /// "New run" threw the run away: the empty one outranks the one it replaced.
    pub fn mark_reset(&self, device: &mut Device, at: f64, cx: &mut Cx<Msg>) {
        let resets = match device.run(self.identity.as_deref()) {
            Local::Run(save) => save.resets,
            _ => Stamp::read(device.stamp.as_deref()).map_or(0.0, |stamp| stamp.resets),
        };
        super::stamp(device, self.identity.clone(), at, resets + 1.0, cx);
    }

    /// `startHawSync`: a save point, or a room at most every two minutes, or a run thrown away.
    pub fn happened(&mut self, what: &str, device: &mut Device, at: f64, cx: &mut Cx<Msg>) {
        if what == "reset" {
            self.mark_reset(device, at, cx);
        }
        if self.identity.is_none() {
            // Played signed out: the run is the guest's now, claimable by whoever signs in next.
            self.compose(device, at, cx);
            return;
        }
        if what == "room" && self.last_room.is_some_and(|last| at - last < ROOM_SYNC_MS) {
            return;
        }
        self.last_room = Some(at);
        self.now(device, at, cx);
    }
}
