//! One connection between a host and a member, over two channels. The link does what neither end should have to think of:
//!
//! - An unreliable message is dropped, and counted, when the channel holds much already: a stale snapshot is worth
//!   nothing. Reliable ones wait here until the channel has room, and somebody so slow that they pile up is let go.
//! - Messages stay under the MTU, or are cut up and put together again ([`crate::wire`]).
//! - Each side pings, and a link that hears nothing for ten seconds is over.
//! - The host answers pings with its match tick, which sets the member's clock. Both sides keep the round trip, its
//!   variation and what is lost.
//!
//! It holds no channel and no timer. The owner says what happened and when, and carries out what [`Out`] lists, in
//! order. [`Link::update`] is to be called some times a second.

use std::collections::VecDeque;

use source_sim::constants::TICK_INTERVAL;
use source_sim::net::clock::{ClockEstimate, ClockSample, TickClock};

use crate::meter::Meter;
use crate::wire::{self, Assembler, Sequence, TAG_INPUT, TAG_PING, TAG_PONG, TAG_SNAPSHOT, UNRELIABLE_MAX};

/// About ten snapshots. While more is waiting in the channel, unreliable messages are dropped.
pub const UNRELIABLE_HIGH_WATER: usize = 16 * 1024;
/// Reliable frames go to the channel while it holds less than this.
pub const RELIABLE_HIGH_WATER: usize = 256 * 1024;
/// When the channel should say that it has drained (`bufferedAmountLowThreshold`).
pub const RELIABLE_LOW_WATER: usize = 64 * 1024;
/// Whoever lets this much pile up is too slow to play.
pub const RELIABLE_QUEUE_MAX: usize = 4 * 1024 * 1024;
pub const TIMEOUT_MS: f64 = 10_000.0;
const PING_BURST: u32 = 5;
const PING_BURST_MS: f64 = 200.0;
const PING_MS: f64 = 1000.0;
/// Loss is of this many pings, each lost when it was not answered in two seconds.
const LOSS_WINDOW: usize = 60;
const LOSS_AFTER_MS: f64 = 2000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Unreliable,
    Reliable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkEnd {
    Timeout,
    /// The channel closed.
    Closed,
    Congested,
    /// The other side sent what is no frame.
    Protocol,
    /// We closed it.
    Local,
}

/// What the link wants done or has to say.
#[derive(Clone, Debug)]
pub enum Out {
    /// Both channels are open. The owner calls [`Link::update`] once it has said its first words.
    Open,
    Send(Channel, Vec<u8>),
    /// A message with its tag, and without the sequence header.
    Unreliable(Vec<u8>),
    Reliable(Vec<u8>),
    /// The host's clock is known better.
    Clock(ClockEstimate),
    /// Close both channels: it is over, and nothing follows.
    End(LinkEnd),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// The best of the latest round trips. None before the first answer.
    pub rtt_ms: Option<f64>,
    /// How much round trips differ, smoothed.
    pub jitter_ms: f64,
    /// The share of the latest pings that got no answer, 0 to 1.
    pub loss: f64,
    pub sent_bytes: f64,
    pub received_bytes: f64,
    pub sent_packets: u32,
    pub received_packets: u32,
    /// Unreliable messages dropped because the channel was full.
    pub dropped: u32,
    /// Unreliable messages over the MTU, which are never sent.
    pub oversize: u32,
    pub largest_unreliable: usize,
    pub reliable_waiting: usize,
    /// What the other side's input or snapshots say: the share lost on the way, the share it dropped itself, and how
    /// much their time on the way differs.
    pub traffic_loss: f64,
    pub traffic_choke: f64,
    pub traffic_jitter_ms: f64,
    pub traffic_received: u32,
    /// Input or snapshots that we dropped ourselves.
    pub choked: u32,
}

#[derive(Clone, Copy, Debug)]
struct Sent {
    number: u32,
    at: f64,
    answered: bool,
}

#[derive(Debug)]
pub struct Link {
    pub stats: Stats,
    traffic: Meter,
    clock: TickClock,
    is_open: [bool; 2],
    /// What each channel holds and has not sent yet.
    buffered: [usize; 2],
    /// Whether the channels hold back at all. The hub's relay takes everything at once.
    holds: bool,
    timeout_ms: f64,
    assembler: Assembler,
    waiting: VecDeque<Vec<u8>>,
    next_message: u32,
    sent: u16,
    choke_pending: u8,
    pings: VecDeque<Sent>,
    pings_sent: u32,
    next_ping: f64,
    last_rtt: Option<f64>,
    heard_at: f64,
    opened: bool,
    end: Option<LinkEnd>,
}

fn at(channel: Channel) -> usize {
    match channel {
        Channel::Unreliable => 0,
        Channel::Reliable => 1,
    }
}

impl Link {
    pub fn new(holds: bool, now: f64) -> Self {
        Self {
            stats: Stats::default(),
            traffic: Meter::default(),
            clock: TickClock::new(TICK_INTERVAL * 1000.0),
            is_open: [false; 2],
            buffered: [0; 2],
            holds,
            timeout_ms: TIMEOUT_MS,
            assembler: Assembler::default(),
            waiting: VecDeque::new(),
            next_message: 1,
            sent: 0,
            choke_pending: 0,
            pings: VecDeque::new(),
            pings_sent: 0,
            next_ping: 0.0,
            last_rtt: None,
            heard_at: now,
            opened: false,
            end: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.opened && self.end.is_none()
    }

    pub fn end(&self) -> Option<LinkEnd> {
        self.end
    }

    pub fn clock(&self) -> Option<ClockEstimate> {
        self.clock.estimate()
    }

    // ── Sending ─────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Whether it left.
    fn send_unreliable(&mut self, message: Vec<u8>, out: &mut Vec<Out>) -> bool {
        if !self.is_open() {
            return false;
        }
        if message.len() > UNRELIABLE_MAX {
            self.stats.oversize += 1;
            return false;
        }
        if self.buffered[0] > UNRELIABLE_HIGH_WATER {
            self.stats.dropped += 1;
            return false;
        }
        self.stats.largest_unreliable = self.stats.largest_unreliable.max(message.len());
        self.send(Channel::Unreliable, message, out);
        true
    }

    fn send(&mut self, channel: Channel, message: Vec<u8>, out: &mut Vec<Out>) {
        self.stats.sent_bytes += message.len() as f64;
        self.stats.sent_packets += 1;
        if self.holds {
            self.buffered[at(channel)] += message.len();
        }
        out.push(Out::Send(channel, message));
    }

    /// Input or a snapshot, with the header that the other side measures. What is dropped is reported in the next one
    /// that leaves.
    pub fn send_sequenced(&mut self, tag: u8, body: &[u8], now: f64, out: &mut Vec<Out>) -> bool {
        let sequence =
            Sequence { number: self.sent, sent_ms: wire::clock16(now), choke: self.choke_pending };
        let left = self.send_unreliable(wire::sequenced(tag, sequence, body), out);
        if left {
            self.sent = self.sent.wrapping_add(1);
            self.choke_pending = 0;
        } else if self.is_open() {
            self.choke_pending = self.choke_pending.saturating_add(1);
            self.stats.choked += 1;
        }
        left
    }

    /// Never dropped while the link lives. False for a message that the other side could not put together: it would end
    /// the link.
    pub fn send_reliable(&mut self, message: &[u8], out: &mut Vec<Out>) -> bool {
        if self.end.is_some() || message.len() > wire::RELIABLE_MESSAGE_MAX {
            return false;
        }
        for frame in wire::frames(message, self.next_message) {
            self.stats.reliable_waiting += frame.len();
            self.waiting.push_back(frame);
        }
        self.next_message = self.next_message.wrapping_add(1);
        if self.stats.reliable_waiting > RELIABLE_QUEUE_MAX {
            self.close(LinkEnd::Congested, out);
            return false;
        }
        self.flush(out);
        true
    }

    fn flush(&mut self, out: &mut Vec<Out>) {
        while self.is_open() && self.buffered[1] < RELIABLE_HIGH_WATER {
            let Some(frame) = self.waiting.pop_front() else { return };
            self.stats.reliable_waiting -= frame.len();
            self.send(Channel::Reliable, frame, out);
        }
    }

    // ── What the channels say ───────────────────────────────────────────────────────────────────────────────────────

    pub fn channel_opened(&mut self, channel: Channel, now: f64, out: &mut Vec<Out>) {
        self.is_open[at(channel)] = true;
        if self.opened || self.end.is_some() || self.is_open != [true; 2] {
            return;
        }
        self.opened = true;
        self.heard_at = now;
        self.next_ping = now;
        out.push(Out::Open);
    }

    pub fn channel_closed(&mut self, out: &mut Vec<Out>) {
        self.close(LinkEnd::Closed, out);
    }

    /// What a channel still holds (`bufferedAmount`). The link counts what it sends itself, so this is only to be said
    /// when it has gone down.
    pub fn buffered(&mut self, channel: Channel, bytes: usize) {
        self.buffered[at(channel)] = bytes;
    }

    /// The reliable channel is below [`RELIABLE_LOW_WATER`].
    pub fn drained(&mut self, out: &mut Vec<Out>) {
        self.flush(out);
    }

    /// A message. `tick` is what a ping is answered with: the match's tick on a host, −1 on a member.
    pub fn received(&mut self, channel: Channel, data: &[u8], now: f64, tick: f64, out: &mut Vec<Out>) {
        if self.end.is_some() || (channel == Channel::Unreliable && data.is_empty()) {
            return;
        }
        self.heard_at = now;
        self.stats.received_bytes += data.len() as f64;
        self.stats.received_packets += 1;
        if channel == Channel::Reliable {
            match self.assembler.push(data) {
                Ok(Some(message)) => out.push(Out::Reliable(message)),
                Ok(None) => {}
                Err(wire::Broken) => self.close(LinkEnd::Protocol, out),
            }
            return;
        }
        match data.first() {
            Some(&TAG_PING) => {
                if let Some(ping) = wire::read_ping(data) {
                    self.send_unreliable(wire::pong(ping, tick), out);
                }
            }
            Some(&TAG_PONG) => {
                if let Some(pong) = wire::read_ping(data) {
                    self.answered(pong, now, out);
                }
            }
            _ if data.len() > UNRELIABLE_MAX => {}
            Some(&tag @ (TAG_INPUT | TAG_SNAPSHOT)) => {
                let Some((sequence, body)) = wire::read_sequenced(data) else { return };
                self.traffic.record(sequence, now);
                self.stats.traffic_loss = self.traffic.loss();
                self.stats.traffic_choke = self.traffic.choke();
                self.stats.traffic_jitter_ms = self.traffic.jitter_ms;
                self.stats.traffic_received = self.traffic.received;
                out.push(Out::Unreliable(wire::tagged(tag, body)));
            }
            _ => out.push(Out::Unreliable(data.to_vec())),
        }
    }

    fn answered(&mut self, pong: wire::Ping, now: f64, out: &mut Vec<Out>) {
        let ours = self.pings.iter_mut().find(|p| p.number == pong.number);
        let Some(ping) = ours.filter(|p| !p.answered && p.at == pong.sent_at) else { return };
        ping.answered = true;
        let rtt = now - pong.sent_at;
        if rtt < 0.0 {
            return;
        }
        if let Some(last) = self.last_rtt {
            self.stats.jitter_ms += ((rtt - last).abs() - self.stats.jitter_ms) / 16.0;
        }
        self.last_rtt = Some(rtt);
        let known = pong.tick >= 0.0;
        self.clock.add(ClockSample {
            sent_at: pong.sent_at,
            received_at: now,
            server_tick: if known { pong.tick } else { 0.0 },
        });
        let estimate = self.clock.estimate();
        self.stats.rtt_ms = Some(estimate.map_or(rtt, |e| e.rtt_ms));
        if let Some(estimate) = estimate.filter(|_| known) {
            out.push(Out::Clock(estimate));
        }
    }

    // ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Pings, what is lost, and the timeout.
    pub fn update(&mut self, now: f64, out: &mut Vec<Out>) {
        if !self.is_open() {
            return;
        }
        if now - self.heard_at > self.timeout_ms {
            self.close(LinkEnd::Timeout, out);
            return;
        }
        if now >= self.next_ping {
            self.pings_sent = self.pings_sent.wrapping_add(1);
            let number = self.pings_sent;
            self.pings.push_back(Sent { number, at: now, answered: false });
            if self.pings.len() > LOSS_WINDOW + 8 {
                self.pings.pop_front();
            }
            self.send_unreliable(wire::ping(number, now), out);
            self.next_ping = now + if number < PING_BURST { PING_BURST_MS } else { PING_MS };
        }
        let settled = self.pings.iter().rev().filter(|p| now - p.at >= LOSS_AFTER_MS).take(LOSS_WINDOW);
        let (all, lost) = settled.fold((0, 0), |(all, lost), p| (all + 1, lost + usize::from(!p.answered)));
        self.stats.loss = if all > 0 { lost as f64 / all as f64 } else { 0.0 };
        self.flush(out);
    }

    pub fn close(&mut self, why: LinkEnd, out: &mut Vec<Out>) {
        if self.end.is_some() {
            return;
        }
        self.end = Some(why);
        self.waiting.clear();
        self.stats.reliable_waiting = 0;
        out.push(Out::End(why));
    }
}
