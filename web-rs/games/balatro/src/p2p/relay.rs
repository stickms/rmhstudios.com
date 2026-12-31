//! The hub relay's frame header, and the channels that stand in for data channels on it (`RelayChannel`, which
//! `webrtc.ts` holds).
//!
//! ```text
//! byte 0  flags  (bit 0 = reliable; every other bit must be 0)
//! byte 1  slot   (the member's relay slot, 1..127)
//! ...     payload
//! ```
//! The hub writes a member's slot as the last two characters of its peer id, in lowercase hex.

use std::cell::Cell;
use std::rc::Rc;

use super::channel::{ChannelLike, ChannelPair, Handlers, OnEvent, OnMessage, ReadyState, SendError};

pub const RELAY_HEADER_BYTES: usize = 2;
pub const RELAY_FLAG_RELIABLE: u8 = 1;
pub const RELAY_MAX_SLOT: u8 = 127;

pub fn encode_relay(slot: u8, reliable: bool, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(RELAY_HEADER_BYTES + payload.len());
    out.push(if reliable { RELAY_FLAG_RELIABLE } else { 0 });
    out.push(slot & 0x7f);
    out.extend_from_slice(payload);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelayFrame<'a> {
    pub slot: u8,
    pub reliable: bool,
    pub payload: &'a [u8],
}

/// None for an empty payload or an unknown flag bit.
pub fn decode_relay(bytes: &[u8]) -> Option<RelayFrame<'_>> {
    match bytes {
        [flags, slot, payload @ ..] if !payload.is_empty() && flags & !RELAY_FLAG_RELIABLE == 0 => {
            Some(RelayFrame { slot: slot & 0x7f, reliable: flags & RELAY_FLAG_RELIABLE != 0, payload })
        }
        _ => None,
    }
}

/// The relay slot in a hub-issued peer id, or None when it carries none.
pub fn relay_slot_of(peer_id: &str) -> Option<u8> {
    let [_, .., high, low] = peer_id.as_bytes() else {
        return None;
    };
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let slot = digit(*high)? * 16 + digit(*low)?;
    (1..=RELAY_MAX_SLOT).contains(&slot).then_some(slot)
}

pub type SendRelay = Rc<dyn Fn(Vec<u8>, bool) -> bool>;

/// One channel over the relay: sends go out as relay frames; whoever owns the pair hands incoming payloads to
/// [`RelayChannel::deliver`].
pub struct RelayChannel {
    slot: u8,
    reliable: bool,
    send_relay: SendRelay,
    state: Cell<ReadyState>,
    low: Cell<usize>,
    on: Handlers,
}

impl RelayChannel {
    pub fn new(slot: u8, reliable: bool, send_relay: SendRelay) -> Self {
        let state = Cell::new(ReadyState::Connecting);
        Self { slot, reliable, send_relay, state, low: Cell::new(0), on: Handlers::default() }
    }

    pub fn open(&self) {
        if self.state.get() != ReadyState::Connecting {
            return;
        }
        self.state.set(ReadyState::Open);
        Handlers::fire(&self.on.open);
    }

    pub fn deliver(&self, data: &[u8]) {
        if self.state.get() == ReadyState::Open {
            self.on.deliver(data);
        }
    }
}

impl ChannelLike for RelayChannel {
    fn ready_state(&self) -> ReadyState {
        self.state.get()
    }
    fn buffered_amount(&self) -> usize {
        0
    }
    fn buffered_amount_low_threshold(&self) -> usize {
        self.low.get()
    }
    fn set_buffered_amount_low_threshold(&self, bytes: usize) {
        self.low.set(bytes);
    }
    fn send(&self, data: &[u8]) -> Result<(), SendError> {
        if self.state.get() != ReadyState::Open {
            return Err(SendError);
        }
        (self.send_relay)(encode_relay(self.slot, self.reliable, data), self.reliable);
        Ok(())
    }
    fn set_on_message(&self, f: OnMessage) {
        *self.on.message.borrow_mut() = f;
    }
    fn set_on_open(&self, f: OnEvent) {
        *self.on.open.borrow_mut() = f;
    }
    fn set_on_close(&self, f: OnEvent) {
        *self.on.close.borrow_mut() = f;
    }
    fn set_on_buffered_amount_low(&self, f: OnEvent) {
        *self.on.buffered_amount_low.borrow_mut() = f;
    }
    fn close(&self) {
        if self.state.get() == ReadyState::Closed {
            return;
        }
        self.state.set(ReadyState::Closed);
        Handlers::fire(&self.on.close);
    }
}

#[derive(Clone)]
pub struct RelayPair {
    pub unreliable: Rc<RelayChannel>,
    pub reliable: Rc<RelayChannel>,
}

impl RelayPair {
    pub fn channels(&self) -> ChannelPair {
        ChannelPair { unreliable: self.unreliable.clone(), reliable: self.reliable.clone() }
    }

    pub fn deliver(&self, reliable: bool, payload: &[u8]) {
        if reliable { &self.reliable } else { &self.unreliable }.deliver(payload);
    }

    pub fn open(&self) {
        self.unreliable.open();
        self.reliable.open();
    }

    pub fn close(&self) {
        self.unreliable.close();
        self.reliable.close();
    }
}

pub fn relay_pair(slot: u8, send_relay: SendRelay) -> RelayPair {
    RelayPair {
        unreliable: Rc::new(RelayChannel::new(slot, false, send_relay.clone())),
        reliable: Rc::new(RelayChannel::new(slot, true, send_relay)),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn frames_and_slots() {
        let frame = encode_relay(5, true, &[9, 8]);
        assert_eq!(decode_relay(&frame), Some(RelayFrame { slot: 5, reliable: true, payload: &[9, 8] }));
        assert_eq!(decode_relay(&encode_relay(127, false, &[1])).unwrap().slot, 127);
        assert_eq!(decode_relay(&[1, 2]), None);
        assert_eq!(decode_relay(&[2, 1, 0]), None);
        assert_eq!(decode_relay(&[]), None);
        assert_eq!(relay_slot_of("ABCDEFGHIJ0f"), Some(15));
        assert_eq!(relay_slot_of("ABCDEFGHIJ7f"), Some(127));
        for none in ["ABCDEFGHIJ00", "ABCDEFGHIJ80", "ABCDEFGHIJzz", "ABCDEFGHIJ0F", "01", "", "é"] {
            assert_eq!(relay_slot_of(none), None, "{none}");
        }
    }

    #[test]
    fn channels_send_only_when_open_and_deliver_only_while_open() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let log = sent.clone();
        let pair = relay_pair(
            9,
            Rc::new(move |packet, reliable| {
                log.borrow_mut().push((packet, reliable));
                true
            }),
        );
        assert_eq!(pair.reliable.send(&[1]), Err(SendError));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let got = seen.clone();
        pair.reliable.set_on_message(Some(Rc::new(move |m: &[u8]| got.borrow_mut().push(m.to_vec()))));
        pair.deliver(true, &[5]);
        assert!(seen.borrow().is_empty());
        pair.open();
        pair.reliable.send(&[1, 2]).unwrap();
        pair.unreliable.send(&[3]).unwrap();
        assert_eq!(*sent.borrow(), [(vec![1, 9, 1, 2], true), (vec![0, 9, 3], false)]);
        pair.deliver(true, &[5]);
        assert_eq!(*seen.borrow(), [vec![5]]);
        let closes = Rc::new(Cell::new(0));
        let count = closes.clone();
        pair.reliable.set_on_close(Some(Rc::new(move || count.set(count.get() + 1))));
        pair.close();
        pair.close();
        assert_eq!(closes.get(), 1);
    }
}
