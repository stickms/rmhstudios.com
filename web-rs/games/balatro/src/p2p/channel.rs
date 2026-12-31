//! The part of `RTCDataChannel` the links use, and the two-channel pair each host and member connection carries.
//! Implemented by a real data channel (`webrtc`), the hub relay's stand-in (`relay`) and the tests' pair.

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyState {
    Connecting,
    Open,
    Closing,
    Closed,
}

/// The channel would not take the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendError;

pub type OnMessage = Option<Rc<dyn Fn(&[u8])>>;
pub type OnEvent = Option<Rc<dyn Fn()>>;

/// Single-threaded and re-entrant: an implementation holds no borrow while it calls a handler.
pub trait ChannelLike {
    fn ready_state(&self) -> ReadyState;
    fn buffered_amount(&self) -> usize;
    fn buffered_amount_low_threshold(&self) -> usize;
    fn set_buffered_amount_low_threshold(&self, bytes: usize);
    fn send(&self, data: &[u8]) -> Result<(), SendError>;
    fn set_on_message(&self, f: OnMessage);
    fn set_on_open(&self, f: OnEvent);
    fn set_on_close(&self, f: OnEvent);
    fn set_on_buffered_amount_low(&self, f: OnEvent);
    fn close(&self);
}

/// The two negotiated channels of one connection: id 0 unreliable, id 1 reliable (ordered).
#[derive(Clone)]
pub struct ChannelPair {
    pub unreliable: Rc<dyn ChannelLike>,
    pub reliable: Rc<dyn ChannelLike>,
}

/// The four handler slots, for implementations.
#[derive(Default)]
pub struct Handlers {
    pub message: RefCell<OnMessage>,
    pub open: RefCell<OnEvent>,
    pub close: RefCell<OnEvent>,
    pub buffered_amount_low: RefCell<OnEvent>,
}

impl Handlers {
    /// Calls the handler in `slot`, holding no borrow while it runs.
    pub fn fire(slot: &RefCell<OnEvent>) {
        let f = slot.borrow().clone();
        if let Some(f) = f {
            f();
        }
    }

    pub fn deliver(&self, data: &[u8]) {
        let f = self.message.borrow().clone();
        if let Some(f) = f {
            f(data);
        }
    }
}
