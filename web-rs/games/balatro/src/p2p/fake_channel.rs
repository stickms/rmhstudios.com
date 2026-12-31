//! Tests only: an in-memory data channel pair on a fake clock (`fake-channel.test-support.ts`), with a [`Scheduler`]
//! over it.
//!
//! Each direction serializes at `bandwidth` (what has not left is buffered), loses or reorders unreliable messages,
//! delays reliable ones by a retransmission for each loss, drops unreliable messages above `mtu` and refuses any above
//! `max_message_size`. `kill` drops both ends at once; `partition` stops delivery silently.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::channel::{ChannelLike, ChannelPair, Handlers, OnEvent, OnMessage, ReadyState, SendError};
use super::connector::{Cancel, Scheduler};

/// The same generator as the TS, so a seeded path loses and reorders the same messages.
struct SeededStream {
    idum: i64,
    iy: i64,
    iv: [i64; 32],
}

impl SeededStream {
    fn new(seed: i32) -> Self {
        let seed = i64::from(seed);
        Self { idum: if seed < 0 { seed } else { -seed }, iy: 0, iv: [0; 32] }
    }

    fn step(&mut self) {
        let k = self.idum.div_euclid(127773);
        self.idum = 16807 * (self.idum - k * 127773) - 2836 * k;
        if self.idum < 0 {
            self.idum += 2147483647;
        }
    }

    fn generate(&mut self) -> i64 {
        if self.idum <= 0 || self.iy == 0 {
            self.idum = if -self.idum < 1 { 1 } else { -self.idum };
            for j in (0..32 + 8).rev() {
                self.step();
                if j < 32 {
                    self.iv[j] = self.idum;
                }
            }
            self.iy = self.iv[0];
        }
        self.step();
        let j = (self.iy / (1 + (2147483647 - 1) / 32)) as usize;
        self.iy = self.iv[j];
        self.iv[j] = self.idum;
        self.iy
    }

    fn random_float(&mut self, lo: f64, hi: f64) -> f64 {
        let fl = ((1.0 / 2147483647.0) * self.generate() as f64).min(1.0 - 1.2e-7);
        fl * (hi - lo) + lo
    }
}

type Task = Box<dyn FnOnce()>;

#[derive(Default)]
pub struct FakeNet {
    now: Cell<f64>,
    queue: RefCell<Vec<(f64, u64, Task)>>,
    micro: RefCell<VecDeque<Task>>,
    seq: Cell<u64>,
}

impl FakeNet {
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    pub fn now(&self) -> f64 {
        self.now.get()
    }

    pub fn at(&self, at: f64, f: impl FnOnce() + 'static) {
        let at = at.max(self.now.get());
        let seq = self.seq.replace(self.seq.get() + 1);
        let mut queue = self.queue.borrow_mut();
        let i = queue.partition_point(|item| item.0 <= at);
        queue.insert(i, (at, seq, Box::new(f)));
    }

    /// Runs the microtasks (the TS tests' `await Promise.resolve()`).
    pub fn settle(&self) {
        loop {
            let task = self.micro.borrow_mut().pop_front();
            let Some(task) = task else { return };
            task();
        }
    }

    /// Runs everything due up to `to` (ms), moving the clock along.
    pub fn advance(&self, to: f64) {
        self.settle();
        loop {
            let due = self.queue.borrow().first().is_some_and(|item| item.0 <= to);
            if !due {
                break;
            }
            let (at, _, task) = self.queue.borrow_mut().remove(0);
            self.now.set(at);
            task();
            self.settle();
        }
        self.now.set(to);
    }
}

pub struct FakeSched(pub Rc<FakeNet>);

impl FakeSched {
    fn repeat(net: &Rc<FakeNet>, ms: f64, f: Rc<RefCell<dyn FnMut()>>, stop: Rc<Cell<bool>>) {
        let next = net.clone();
        net.at(net.now() + ms, move || {
            if stop.get() {
                return;
            }
            (f.borrow_mut())();
            if !stop.get() {
                Self::repeat(&next, ms, f, stop);
            }
        });
    }
}

impl Scheduler for FakeSched {
    fn now(&self) -> f64 {
        self.0.now()
    }
    fn mono(&self) -> f64 {
        self.0.now()
    }
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel {
        let stop = Rc::new(Cell::new(false));
        let stopped = stop.clone();
        self.0.at(self.0.now() + ms, move || {
            if !stopped.get() {
                f();
            }
        });
        Box::new(move || stop.set(true))
    }
    fn every(&self, ms: f64, f: Box<dyn FnMut()>) -> Cancel {
        let stop = Rc::new(Cell::new(false));
        Self::repeat(&self.0, ms, Rc::new(RefCell::new(f)), stop.clone());
        Box::new(move || stop.set(true))
    }
    fn soon(&self, f: Box<dyn FnOnce()>) {
        self.0.micro.borrow_mut().push_back(f);
    }
}

#[derive(Clone, Copy)]
pub struct PathConfig {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub loss: f64,
    pub reorder: bool,
    /// Bytes per second leaving the sender.
    pub bandwidth: f64,
    pub mtu: usize,
    pub max_message_size: usize,
    pub seed: i32,
}

impl Default for PathConfig {
    fn default() -> Self {
        Self {
            latency_ms: 0.0,
            jitter_ms: 0.0,
            loss: 0.0,
            reorder: false,
            bandwidth: 1e9,
            mtu: 1_200,
            max_message_size: 256 * 1024,
            seed: 1,
        }
    }
}

struct Direction {
    rng: SeededStream,
    /// When the sender's serializer is next free.
    depart_free: f64,
    /// Ordered: deliveries never overtake.
    last_delivery: f64,
}

pub struct FakeChannel {
    net: Rc<FakeNet>,
    me: Weak<FakeChannel>,
    peer: RefCell<Weak<FakeChannel>>,
    /// The other end lives as long as this one.
    held: RefCell<Option<Rc<FakeChannel>>>,
    cfg: PathConfig,
    dir: RefCell<Direction>,
    ordered: bool,
    state: Cell<ReadyState>,
    buffered: Cell<usize>,
    low: Cell<usize>,
    in_flight: Cell<usize>,
    on: Handlers,
    /// Unreliable messages refused for exceeding the MTU.
    pub over_mtu: Cell<usize>,
    pub sent: Cell<usize>,
    pub lost: Cell<usize>,
    pub delivered: Cell<usize>,
    pub partition: Cell<bool>,
}

impl FakeChannel {
    fn new(net: &Rc<FakeNet>, cfg: PathConfig, seed: i32, ordered: bool) -> Rc<Self> {
        Rc::new_cyclic(|me| Self {
            net: net.clone(),
            me: me.clone(),
            peer: RefCell::default(),
            held: RefCell::default(),
            cfg,
            dir: RefCell::new(Direction { rng: SeededStream::new(seed), depart_free: 0.0, last_delivery: 0.0 }),
            ordered,
            state: Cell::new(ReadyState::Connecting),
            buffered: Cell::new(0),
            low: Cell::new(0),
            in_flight: Cell::new(0),
            on: Handlers::default(),
            over_mtu: Cell::new(0),
            sent: Cell::new(0),
            lost: Cell::new(0),
            delivered: Cell::new(0),
            partition: Cell::new(false),
        })
    }

    fn peer(&self) -> Option<Rc<FakeChannel>> {
        self.peer.borrow().upgrade()
    }

    fn transmit(&self, data: Vec<u8>) {
        let cfg = self.cfg;
        let arrive = {
            let dir = &mut *self.dir.borrow_mut();
            let jitter = if cfg.jitter_ms > 0.0 { dir.rng.random_float(-cfg.jitter_ms, cfg.jitter_ms) } else { 0.0 };
            let mut arrive = self.net.now() + cfg.latency_ms + jitter;
            if self.ordered {
                // Retransmit until it gets through: each loss costs a timeout.
                while cfg.loss > 0.0 && dir.rng.random_float(0.0, 1.0) < cfg.loss {
                    arrive += cfg.latency_ms * 2.0 + 20.0;
                }
                arrive = arrive.max(dir.last_delivery);
                dir.last_delivery = arrive;
                Some(arrive)
            } else if cfg.loss > 0.0 && dir.rng.random_float(0.0, 1.0) < cfg.loss {
                None
            } else {
                if cfg.reorder && dir.rng.random_float(0.0, 1.0) < 0.1 {
                    arrive += dir.rng.random_float(0.0, cfg.latency_ms * 2.0);
                }
                Some(arrive)
            }
        };
        let Some(arrive) = arrive else {
            self.lost.set(self.lost.get() + 1);
            self.in_flight.set(self.in_flight.get() - 1);
            return self.maybe_finish_close();
        };
        let Some(me) = self.me.upgrade() else { return };
        self.net.at(arrive, move || {
            me.in_flight.set(me.in_flight.get() - 1);
            if let Some(peer) = me.peer()
                && !me.partition.get()
                && peer.state.get() == ReadyState::Open
            {
                me.delivered.set(me.delivered.get() + 1);
                peer.on.deliver(&data);
            }
            me.maybe_finish_close();
        });
    }

    pub fn open(&self) {
        if self.state.get() != ReadyState::Connecting {
            return;
        }
        self.state.set(ReadyState::Open);
        Handlers::fire(&self.on.open);
    }

    fn maybe_finish_close(&self) {
        if self.state.get() != ReadyState::Closing || self.in_flight.get() > 0 {
            return;
        }
        self.finish();
        // A partitioned network does not carry the close either.
        if !self.partition.get()
            && let Some(peer) = self.peer()
        {
            peer.finish();
        }
    }

    fn finish(&self) {
        if self.state.get() == ReadyState::Closed {
            return;
        }
        self.state.set(ReadyState::Closed);
        Handlers::fire(&self.on.close);
    }

    pub fn kill(&self) {
        self.finish();
        if let Some(peer) = self.peer() {
            peer.finish();
        }
    }
}

impl ChannelLike for FakeChannel {
    fn ready_state(&self) -> ReadyState {
        self.state.get()
    }
    fn buffered_amount(&self) -> usize {
        self.buffered.get()
    }
    fn buffered_amount_low_threshold(&self) -> usize {
        self.low.get()
    }
    fn set_buffered_amount_low_threshold(&self, bytes: usize) {
        self.low.set(bytes);
    }
    fn send(&self, data: &[u8]) -> Result<(), SendError> {
        if self.state.get() != ReadyState::Open || data.len() > self.cfg.max_message_size {
            return Err(SendError);
        }
        self.sent.set(self.sent.get() + 1);
        if !self.ordered && data.len() > self.cfg.mtu {
            self.over_mtu.set(self.over_mtu.get() + 1);
            return Ok(());
        }
        let copy = data.to_vec();
        let size = copy.len();
        self.buffered.set(self.buffered.get() + size);
        self.in_flight.set(self.in_flight.get() + 1);
        let depart = {
            let dir = &mut *self.dir.borrow_mut();
            dir.depart_free = self.net.now().max(dir.depart_free) + (size as f64 / self.cfg.bandwidth) * 1000.0;
            dir.depart_free
        };
        let Some(me) = self.me.upgrade() else { return Ok(()) };
        self.net.at(depart, move || {
            let before = me.buffered.get();
            me.buffered.set(before - size);
            if before > me.low.get() && me.buffered.get() <= me.low.get() {
                Handlers::fire(&me.on.buffered_amount_low);
            }
            me.transmit(copy);
        });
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
        if matches!(self.state.get(), ReadyState::Closed | ReadyState::Closing) {
            return;
        }
        self.state.set(ReadyState::Closing);
        self.maybe_finish_close();
    }
}

/// One data channel, both ends, opened after `open_ms`. The first end holds the second.
pub fn fake_channel_pair(
    net: &Rc<FakeNet>,
    ordered: bool,
    path: PathConfig,
    open_ms: f64,
) -> (Rc<FakeChannel>, Rc<FakeChannel>) {
    let a = FakeChannel::new(net, path, path.seed * 2 + 1, ordered);
    let b = FakeChannel::new(net, path, path.seed * 2 + 2, ordered);
    *a.peer.borrow_mut() = Rc::downgrade(&b);
    *b.peer.borrow_mut() = Rc::downgrade(&a);
    *a.held.borrow_mut() = Some(b.clone());
    let (first, second) = (a.clone(), b.clone());
    net.at(net.now() + open_ms, move || {
        first.open();
        second.open();
    });
    (a, b)
}

pub struct FakeEnd {
    pub unreliable: Rc<FakeChannel>,
    pub reliable: Rc<FakeChannel>,
}

impl FakeEnd {
    pub fn channels(&self) -> ChannelPair {
        ChannelPair { unreliable: self.unreliable.clone(), reliable: self.reliable.clone() }
    }
}

pub struct FakeConnection {
    pub host: FakeEnd,
    pub member: FakeEnd,
}

/// The two channels of a peer connection.
pub fn fake_connection(net: &Rc<FakeNet>, path: PathConfig, open_ms: f64) -> FakeConnection {
    let (hu, mu) = fake_channel_pair(net, false, PathConfig { seed: path.seed * 7 + 1, ..path }, open_ms);
    let (hr, mr) = fake_channel_pair(net, true, PathConfig { seed: path.seed * 7 + 2, ..path }, open_ms);
    FakeConnection { host: FakeEnd { unreliable: hu, reliable: hr }, member: FakeEnd { unreliable: mu, reliable: mr } }
}
