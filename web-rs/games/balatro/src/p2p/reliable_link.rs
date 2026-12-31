//! One host and member connection whose traffic is all reliable messages (`reliable-link.ts`): ping and pong on the
//! unreliable channel, every message on the ordered one, queued while the channel is backed up. A link that hears
//! nothing for its timeout closes.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use super::channel::{ChannelLike, ReadyState};
use super::connector::Scheduler;
use super::wire::{
    RELIABLE_MESSAGE_MAX_BYTES, ReliableAssembler, TAG_PING, TAG_PONG, decode_ping, encode_control, encode_ping,
    encode_pong, frame_reliable,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Timeout,
    Closed,
    Congested,
    Protocol,
    Local,
}

impl CloseReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Closed => "closed",
            Self::Congested => "congested",
            Self::Protocol => "protocol",
            Self::Local => "local",
        }
    }
}

/// Reliable frames go to the channel only while it buffers less than this...
pub const RELIABLE_HIGH_WATER: usize = 256 * 1024;
/// ...and resume when it drains below this.
pub const RELIABLE_LOW_WATER: usize = 64 * 1024;
/// A peer that lets this much pile up in the link is too slow to keep.
pub const RELIABLE_QUEUE_MAX: usize = 4 * 1024 * 1024;
/// No message for this long: the other side is gone.
pub const LINK_TIMEOUT_MS: f64 = 10_000.0;
pub const PING_BURST: u32 = 5;
pub const PING_BURST_INTERVAL_MS: f64 = 200.0;
pub const PING_INTERVAL_MS: f64 = 1_000.0;
const LOSS_WINDOW: usize = 60;
const LOSS_AFTER_MS: f64 = 2_000.0;
const RTT_WINDOW: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReliableLinkStats {
    /// Best of the recent round trips, None before the first pong.
    pub rtt_ms: Option<f64>,
    pub jitter_ms: f64,
    /// Fraction of recent pings that went unanswered.
    pub loss: f64,
    pub sent_bytes: u64,
    pub received_bytes: u64,
    /// Messages whose every frame left.
    pub sent_messages: u64,
    pub received_messages: u64,
    /// Bytes waiting in the link.
    pub queued_bytes: usize,
}

pub type MessageSink = Box<dyn Fn(&[u8])>;

pub struct ReliableLinkOptions {
    pub unreliable: Rc<dyn ChannelLike>,
    pub reliable: Rc<dyn ChannelLike>,
    /// Its `mono` is the link's clock (the TS `now`); its `soon` stands for `queueMicrotask`.
    pub sched: Rc<dyn Scheduler>,
    pub timeout_ms: Option<f64>,
    /// Largest message this side sends or accepts (at most the framing's own cap).
    pub max_message_bytes: Option<usize>,
    pub on_message: Option<MessageSink>,
    pub on_open: Option<Box<dyn Fn()>>,
    pub on_close: Option<Box<dyn Fn(CloseReason)>>,
}

struct SentPing {
    seq: u32,
    sent_at: f64,
    answered: bool,
}

#[derive(Default)]
struct State {
    stats: ReliableLinkStats,
    assembler: ReliableAssembler,
    /// Frames waiting for the channel; the flag marks the last frame of a message.
    queue: VecDeque<(Vec<u8>, bool)>,
    next_message_id: u32,
    ping_seq: u32,
    pings_sent: u32,
    next_ping_at: f64,
    pings: VecDeque<SentPing>,
    rtts: VecDeque<f64>,
    last_rtt: Option<f64>,
    last_heard: f64,
}

pub struct ReliableLink {
    opts: ReliableLinkOptions,
    state: RefCell<State>,
    opened: Cell<bool>,
    closed: Cell<Option<CloseReason>>,
}

impl ReliableLink {
    /// The owner keeps the returned link: the channels hold it only weakly.
    pub fn new(opts: ReliableLinkOptions) -> Rc<Self> {
        let state = State { next_message_id: 1, last_heard: opts.sched.mono(), ..State::default() };
        let link =
            Rc::new(Self { opts, state: RefCell::new(state), opened: Cell::new(false), closed: Cell::new(None) });
        let on = |f: fn(&Self)| {
            let weak = Rc::downgrade(&link);
            Some(Rc::new(move || {
                if let Some(link) = weak.upgrade() {
                    f(&link);
                }
            }) as Rc<dyn Fn()>)
        };
        let data = |f: fn(&Self, &[u8])| {
            let weak = Rc::downgrade(&link);
            Some(Rc::new(move |bytes: &[u8]| {
                if let Some(link) = weak.upgrade() {
                    f(&link, bytes);
                }
            }) as Rc<dyn Fn(&[u8])>)
        };
        let (u, r) = (&link.opts.unreliable, &link.opts.reliable);
        r.set_buffered_amount_low_threshold(RELIABLE_LOW_WATER);
        u.set_on_message(data(Self::on_unreliable_data));
        r.set_on_message(data(Self::on_reliable_data));
        for c in [u, r] {
            c.set_on_open(on(Self::check_open));
            c.set_on_close(on(|link| link.close(CloseReason::Closed)));
        }
        r.set_on_buffered_amount_low(on(Self::flush));
        // Channels handed over already open report `on_open` later, never from inside this call.
        let weak = Rc::downgrade(&link);
        link.opts.sched.soon(Box::new(move || {
            if let Some(link) = weak.upgrade() {
                link.check_open();
            }
        }));
        link
    }

    pub fn is_open(&self) -> bool {
        self.opened.get() && self.closed.get().is_none()
    }

    pub fn closed(&self) -> Option<CloseReason> {
        self.closed.get()
    }

    pub fn stats(&self) -> ReliableLinkStats {
        self.state.borrow().stats
    }

    /// How long since anything arrived on either channel (ms).
    pub fn silent_for_ms(&self) -> f64 {
        (self.opts.sched.mono() - self.state.borrow().last_heard).max(0.0)
    }

    fn max_message_bytes(&self) -> usize {
        self.opts.max_message_bytes.unwrap_or(RELIABLE_MESSAGE_MAX_BYTES).min(RELIABLE_MESSAGE_MAX_BYTES)
    }

    /// One message, queued until the channel takes it (also before the link opens). False when it was refused: the
    /// link is closed, the message is empty or too large, or queueing it congested the link (which then closes).
    pub fn send(&self, message: &[u8]) -> bool {
        if self.closed.get().is_some() || message.is_empty() || message.len() > self.max_message_bytes() {
            return false;
        }
        let queued = {
            let state = &mut *self.state.borrow_mut();
            let frames = frame_reliable(message, state.next_message_id);
            state.next_message_id = state.next_message_id.wrapping_add(1);
            let count = frames.len();
            for (i, frame) in frames.into_iter().enumerate() {
                state.stats.queued_bytes += frame.len();
                state.queue.push_back((frame, i + 1 == count));
            }
            state.stats.queued_bytes
        };
        if queued > RELIABLE_QUEUE_MAX {
            self.close(CloseReason::Congested);
            return false;
        }
        self.flush();
        true
    }

    /// A CONTROL message from its JSON text.
    pub fn send_control(&self, json: &str) -> bool {
        self.send(&encode_control(json))
    }

    fn flush(&self) {
        let r = &self.opts.reliable;
        if !self.is_open() || r.ready_state() != ReadyState::Open {
            return;
        }
        while r.buffered_amount() < RELIABLE_HIGH_WATER {
            let next = {
                let state = &mut *self.state.borrow_mut();
                let next = state.queue.pop_front();
                if let Some((frame, _)) = &next {
                    state.stats.queued_bytes -= frame.len();
                }
                next
            };
            let Some((frame, last)) = next else { return };
            if r.send(&frame).is_err() {
                self.close(CloseReason::Closed);
                return;
            }
            let stats = &mut self.state.borrow_mut().stats;
            stats.sent_bytes += frame.len() as u64;
            stats.sent_messages += u64::from(last);
        }
    }

    fn send_unreliable(&self, message: &[u8]) {
        let u = &self.opts.unreliable;
        // A ping is worth nothing behind a backed-up channel; the timeout covers real silence.
        if !self.is_open() || u.ready_state() != ReadyState::Open || u.buffered_amount() > 16 * 1024 {
            return;
        }
        // A failure is a dying channel: its close event follows.
        if u.send(message).is_ok() {
            self.state.borrow_mut().stats.sent_bytes += message.len() as u64;
        }
    }

    fn heard(&self, bytes: usize) {
        let now = self.opts.sched.mono();
        let state = &mut *self.state.borrow_mut();
        state.last_heard = now;
        state.stats.received_bytes += bytes as u64;
    }

    fn on_unreliable_data(&self, data: &[u8]) {
        if self.closed.get().is_some() || data.is_empty() {
            return;
        }
        self.heard(data.len());
        // Nothing but ping and pong rides this channel.
        let Some(p) = decode_ping(data) else { return };
        match data[0] {
            TAG_PING => self.send_unreliable(&encode_pong(p.seq, p.sent_at, -1.0)),
            TAG_PONG => self.on_pong(p.seq, p.sent_at),
            _ => {}
        }
    }

    fn on_reliable_data(&self, data: &[u8]) {
        if self.closed.get().is_some() {
            return;
        }
        self.heard(data.len());
        let pushed = self.state.borrow_mut().assembler.push(data);
        let message = match pushed {
            Ok(None) => return,
            Ok(Some(m)) if m.len() <= self.max_message_bytes() => m,
            _ => return self.close(CloseReason::Protocol),
        };
        self.state.borrow_mut().stats.received_messages += 1;
        if let Some(f) = &self.opts.on_message {
            f(&message);
        }
    }

    fn on_pong(&self, seq: u32, sent_at: f64) {
        let now = self.opts.sched.mono();
        let state = &mut *self.state.borrow_mut();
        let Some(entry) = state.pings.iter_mut().find(|p| p.seq == seq) else {
            return;
        };
        if entry.answered || entry.sent_at != sent_at {
            return;
        }
        entry.answered = true;
        let rtt = now - sent_at;
        if rtt < 0.0 {
            return;
        }
        if let Some(last) = state.last_rtt {
            state.stats.jitter_ms += ((rtt - last).abs() - state.stats.jitter_ms) / 16.0;
        }
        state.last_rtt = Some(rtt);
        state.rtts.push_back(rtt);
        if state.rtts.len() > RTT_WINDOW {
            state.rtts.pop_front();
        }
        state.stats.rtt_ms = state.rtts.iter().copied().reduce(f64::min);
    }

    fn check_open(&self) {
        if self.opened.get() || self.closed.get().is_some() {
            return;
        }
        let open = |c: &Rc<dyn ChannelLike>| c.ready_state() == ReadyState::Open;
        if !open(&self.opts.unreliable) || !open(&self.opts.reliable) {
            return;
        }
        self.opened.set(true);
        let now = self.opts.sched.mono();
        {
            let state = &mut *self.state.borrow_mut();
            state.last_heard = now;
            state.next_ping_at = now;
        }
        if let Some(f) = &self.opts.on_open {
            f();
        }
        self.flush();
        self.update();
    }

    /// Pings, loss accounting and the timeout. Call a few times a second.
    pub fn update(&self) {
        if self.closed.get().is_some() || !self.opened.get() {
            return;
        }
        let now = self.opts.sched.mono();
        if now - self.state.borrow().last_heard > self.opts.timeout_ms.unwrap_or(LINK_TIMEOUT_MS) {
            return self.close(CloseReason::Timeout);
        }
        let ping = {
            let state = &mut *self.state.borrow_mut();
            (now >= state.next_ping_at).then(|| {
                state.ping_seq = state.ping_seq.wrapping_add(1);
                state.pings.push_back(SentPing { seq: state.ping_seq, sent_at: now, answered: false });
                while state.pings.len() > LOSS_WINDOW + 8 {
                    state.pings.pop_front();
                }
                state.ping_seq
            })
        };
        if let Some(seq) = ping {
            self.send_unreliable(&encode_ping(seq, now));
            let state = &mut *self.state.borrow_mut();
            state.pings_sent += 1;
            state.next_ping_at =
                now + if state.pings_sent < PING_BURST { PING_BURST_INTERVAL_MS } else { PING_INTERVAL_MS };
        }
        {
            let state = &mut *self.state.borrow_mut();
            let settled = state.pings.iter().rev().filter(|p| now - p.sent_at >= LOSS_AFTER_MS).take(LOSS_WINDOW);
            let (all, lost) = settled.fold((0u32, 0u32), |(all, lost), p| (all + 1, lost + u32::from(!p.answered)));
            state.stats.loss = if all > 0 { f64::from(lost) / f64::from(all) } else { 0.0 };
        }
        self.flush();
    }

    pub fn close(&self, reason: CloseReason) {
        if self.closed.get().is_some() {
            return;
        }
        self.closed.set(Some(reason));
        {
            let state = &mut *self.state.borrow_mut();
            state.queue.clear();
            state.stats.queued_bytes = 0;
        }
        for c in [&self.opts.unreliable, &self.opts.reliable] {
            c.set_on_message(None);
            c.set_on_open(None);
            c.set_on_close(None);
            c.set_on_buffered_amount_low(None);
            c.close();
        }
        if let Some(f) = &self.opts.on_close {
            f(reason);
        }
    }
}

#[cfg(test)]
mod tests;
