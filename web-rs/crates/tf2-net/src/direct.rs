//! The path between a host and a member without the hub, up to the moment its two channels are open: who offers and who
//! answers, candidates that come before the description they belong to, and how long to wait before the hub has to
//! relay. The browser's `RTCPeerConnection` does the rest. It is asked for what [`Act`] lists and answers with
//! [`Event`]s.
//!
//! Both channels are negotiated with fixed ids (0 unreliable: unordered, no retransmits; 1 reliable: ordered), so that
//! each side makes them itself.

use crate::link::Channel;
use crate::signal::{Candidate, Description, IceServer, Signal, has_turn};

pub const DIRECT_TIMEOUT_MS: f64 = 8_000.0;
/// A place on a TURN server takes some round trips.
pub const TURN_TIMEOUT_MS: f64 = 12_000.0;
/// The browser has this long to say which candidates won. After that the path counts as direct.
const KIND_MS: f64 = 500.0;
/// The other side may send from the moment its end is open, before ours is in use.
const EARLY_MAX: usize = 512;
const EARLY_BYTES_MAX: usize = 1 << 20;
/// More than any browser gathers. Whoever sends more is not connecting.
const CANDIDATES_MAX: usize = 128;

/// For the browser.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Make a connection with its two channels, and with `offer` an offer.
    Dial {
        servers: Vec<IceServer>,
        offer: bool,
    },
    /// Take the other side's description, and say so ([`Event::RemoteSet`]).
    Remote(Description, String),
    Candidate(Candidate),
    /// Make an answer.
    Answer,
    /// Which candidates carry the connection? ([`Event::Kind`])
    AskKind,
    Send(Channel, Vec<u8>),
    /// Close the channels and leave the connection.
    CloseChannels,
    /// Close the connection.
    Close,
}

/// From the browser.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Our own offer or answer, set.
    Described(String),
    /// There is no offer to be had, or the connection failed.
    Failed,
    /// One of our candidates, or `None` at their end.
    Gathered(Option<Candidate>),
    RemoteSet,
    Opened(Channel),
    /// A TURN server carries it, on either side.
    Kind {
        relayed: bool,
    },
    Message(Channel, Vec<u8>),
    /// What a channel still holds, when that went down.
    Buffered(Channel, usize),
    /// The reliable channel is below [`crate::link::RELIABLE_LOW_WATER`].
    Drained,
    Closed(Channel),
}

impl Event {
    /// What a channel says, which is the link's once it has the channels.
    pub(crate) fn is_of_channel(&self) -> bool {
        matches!(self, Event::Message(..) | Event::Buffered(..) | Event::Drained | Event::Closed(_))
    }
}

/// For the owner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Out {
    Act(Act),
    Signal(Signal),
    /// Both channels are open. `turn` when a TURN server is between.
    Ready {
        turn: bool,
    },
    /// There is no path: ask the hub to relay.
    Failed,
}

#[derive(Debug)]
pub(crate) struct Direct {
    host: bool,
    remote_set: bool,
    /// Candidates that came before the description.
    waiting: Vec<Candidate>,
    open: [bool; 2],
    /// Connected or given up: the clock no longer runs.
    settled: bool,
    ready: bool,
    closed: bool,
    deadline: f64,
    early: [Vec<Vec<u8>>; 2],
    early_bytes: usize,
}

impl Direct {
    pub fn new(host: bool, servers: Vec<IceServer>, now: f64, out: &mut Vec<Out>) -> Self {
        let deadline = now + if has_turn(&servers) { TURN_TIMEOUT_MS } else { DIRECT_TIMEOUT_MS };
        out.push(Out::Act(Act::Dial { servers, offer: host }));
        Self {
            host,
            remote_set: false,
            waiting: Vec::new(),
            open: [false; 2],
            settled: false,
            ready: false,
            closed: false,
            deadline,
            early: Default::default(),
            early_bytes: 0,
        }
    }

    pub fn wake_at(&self) -> Option<f64> {
        (!self.closed && !self.ready && self.deadline.is_finite()).then_some(self.deadline)
    }

    pub fn wake(&mut self, now: f64, out: &mut Vec<Out>) {
        if self.wake_at().is_none_or(|at| at > now) {
            return;
        }
        if self.settled { self.hand_over(false, out) } else { self.fail(out) }
    }

    fn fail(&mut self, out: &mut Vec<Out>) {
        if !self.settled && !self.closed {
            self.settled = true;
            self.deadline = f64::INFINITY;
            out.push(Out::Failed);
        }
    }

    fn hand_over(&mut self, turn: bool, out: &mut Vec<Out>) {
        if self.settled && !self.ready && !self.closed && self.open == [true; 2] {
            self.ready = true;
            out.push(Out::Ready { turn });
        }
    }

    /// Whether the channels are the link's now, and what they say with them.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// What came before the link was there.
    pub fn take_early(&mut self, channel: Channel) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.early[usize::from(channel == Channel::Reliable)])
    }

    /// A signal of the other side, checked already.
    pub fn signal(&mut self, signal: Signal, out: &mut Vec<Out>) {
        if self.closed {
            return;
        }
        match signal {
            Signal::Description(kind, sdp) => {
                if (kind == Description::Answer) == self.host {
                    out.push(Out::Act(Act::Remote(kind, sdp)));
                }
            }
            Signal::Candidate(None) => {}
            Signal::Candidate(Some(candidate)) if self.remote_set => out.push(Out::Act(Act::Candidate(candidate))),
            Signal::Candidate(Some(candidate)) if self.waiting.len() < CANDIDATES_MAX => self.waiting.push(candidate),
            Signal::Candidate(_) => {}
        }
    }

    /// What the browser says before the channels are the link's.
    pub fn event(&mut self, event: Event, now: f64, out: &mut Vec<Out>) {
        if self.closed {
            return;
        }
        match event {
            Event::Described(sdp) => {
                let kind = if self.host { Description::Offer } else { Description::Answer };
                out.push(Out::Signal(Signal::Description(kind, sdp)));
            }
            Event::Failed => self.fail(out),
            Event::Gathered(candidate) => out.push(Out::Signal(Signal::Candidate(candidate))),
            Event::RemoteSet => {
                self.remote_set = true;
                out.extend(self.waiting.drain(..).map(|c| Out::Act(Act::Candidate(c))));
                if !self.host {
                    out.push(Out::Act(Act::Answer));
                }
            }
            Event::Opened(channel) => {
                self.open[usize::from(channel == Channel::Reliable)] = true;
                if self.open == [true; 2] && !self.settled {
                    self.settled = true;
                    self.deadline = now + KIND_MS;
                    out.push(Out::Act(Act::AskKind));
                }
            }
            Event::Kind { relayed } => self.hand_over(relayed, out),
            Event::Message(channel, data) => {
                let early = &mut self.early[usize::from(channel == Channel::Reliable)];
                if early.len() < EARLY_MAX && self.early_bytes + data.len() <= EARLY_BYTES_MAX {
                    self.early_bytes += data.len();
                    early.push(data);
                }
            }
            // It closed before anybody used it: that path is no path.
            Event::Closed(_) if !self.ready && self.deadline.is_finite() => {
                self.settled = false;
                self.open = [false; 2];
                self.fail(out);
            }
            Event::Closed(_) | Event::Buffered(..) | Event::Drained => {}
        }
    }

    pub fn close(&mut self, out: &mut Vec<Out>) {
        if !self.closed {
            self.closed = true;
            out.push(Out::Act(Act::Close));
        }
    }
}
