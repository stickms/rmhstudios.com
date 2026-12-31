//! A member's end of the link to the host: what it sends, and what it takes from the host. The host is trusted to run the
//! match, not to send what is well formed.

use source_sim::net::clock::ClockEstimate;
use source_sim::net::usercmd_codec::INPUT_MAX_BYTES;

use crate::control::{Chat, Command, FromHost, FromMember, Joined, PeerRow};
use crate::link::{self, Channel, Link, LinkEnd};
use crate::wire::{TAG_CHECKPOINT, TAG_EVENTS, TAG_INPUT, TAG_SNAPSHOT, is_checkpoint};
use crate::words::Goodbye;

/// Why a member's match ended: the host said so, or the link did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Host(Goodbye),
    Link(LinkEnd),
}

#[derive(Clone, Debug)]
pub enum Out {
    Send(Channel, Vec<u8>),
    /// Close the channels.
    Hang,
    Joined(Joined),
    Snapshot(Vec<u8>),
    /// A batch of the reliable stream.
    Events(Vec<u8>),
    Chat(Chat),
    Peers(Vec<PeerRow>),
    Clock(ClockEstimate),
    /// This member is the successor, and here is the match. Only its header was looked at.
    Checkpoint(Vec<u8>),
    Ended(End),
}

#[derive(Debug)]
pub struct Member {
    pub link: Link,
    /// Messages of the host that were not what a host says.
    pub rejected: u32,
    ended: bool,
}

impl Member {
    /// `holds` is false for a path through the hub.
    pub fn new(holds: bool, now: f64) -> Self {
        Self { link: Link::new(holds, now), rejected: 0, ended: false }
    }

    fn on(&mut self, now: f64, out: &mut Vec<Out>, run: impl FnOnce(&mut Link, &mut Vec<link::Out>)) {
        let mut said = Vec::new();
        run(&mut self.link, &mut said);
        self.hear(said, now, out);
    }

    fn hear(&mut self, said: Vec<link::Out>, now: f64, out: &mut Vec<Out>) {
        for one in said {
            match one {
                link::Out::Send(channel, data) => out.push(Out::Send(channel, data)),
                link::Out::Open => self.on(now, out, |link, said| link.update(now, said)),
                link::Out::Unreliable(message) => match message.split_first() {
                    Some((&TAG_SNAPSHOT, body)) if !body.is_empty() => out.push(Out::Snapshot(body.to_vec())),
                    _ => self.rejected += 1,
                },
                link::Out::Reliable(message) => self.on_reliable(&message, now, out),
                link::Out::Clock(estimate) => out.push(Out::Clock(estimate)),
                link::Out::End(why) => {
                    out.push(Out::Hang);
                    self.end(End::Link(why), out);
                }
            }
        }
    }

    fn on_reliable(&mut self, message: &[u8], now: f64, out: &mut Vec<Out>) {
        match message.split_first() {
            Some((&TAG_EVENTS, body)) if !body.is_empty() => return out.push(Out::Events(body.to_vec())),
            Some((&TAG_CHECKPOINT, body)) if is_checkpoint(body) => return out.push(Out::Checkpoint(body.to_vec())),
            _ => {}
        }
        match FromHost::read(message) {
            Some(FromHost::Joined(info)) => out.push(Out::Joined(info)),
            Some(FromHost::Chat(line)) => out.push(Out::Chat(line)),
            Some(FromHost::Peers(rows)) => out.push(Out::Peers(rows)),
            Some(FromHost::Closed(why)) => {
                self.end(End::Host(why), out);
                self.close(now, out);
            }
            None => self.rejected += 1,
        }
    }

    fn end(&mut self, why: End, out: &mut Vec<Out>) {
        if !self.ended {
            self.ended = true;
            out.push(Out::Ended(why));
        }
    }

    pub fn channel_opened(&mut self, channel: Channel, now: f64, out: &mut Vec<Out>) {
        self.on(now, out, |link, said| link.channel_opened(channel, now, said));
    }

    pub fn channel_closed(&mut self, now: f64, out: &mut Vec<Out>) {
        self.on(now, out, Link::channel_closed);
    }

    pub fn received(&mut self, channel: Channel, data: &[u8], now: f64, out: &mut Vec<Out>) {
        self.on(now, out, |link, said| link.received(channel, data, now, -1.0, said));
    }

    pub fn drained(&mut self, now: f64, out: &mut Vec<Out>) {
        self.on(now, out, Link::drained);
    }

    pub fn update(&mut self, now: f64, out: &mut Vec<Out>) {
        self.on(now, out, |link, said| link.update(now, said));
    }

    /// One packed input packet. Dropped when the channel is full.
    pub fn send_input(&mut self, packet: &[u8], now: f64, out: &mut Vec<Out>) {
        if (1..=INPUT_MAX_BYTES).contains(&packet.len()) {
            self.on(now, out, |link, said| {
                link.send_sequenced(TAG_INPUT, packet, now, said);
            });
        }
    }

    fn tell(&mut self, message: &FromMember, now: f64, out: &mut Vec<Out>) {
        let message = message.write();
        self.on(now, out, |link, said| {
            link.send_reliable(&message, said);
        });
    }

    pub fn command(&mut self, command: Command, now: f64, out: &mut Vec<Out>) {
        self.tell(&FromMember::Command(command), now, out);
    }

    /// The seat is free at once. The link is to be closed a moment later, when the goodbye has left.
    pub fn leave(&mut self, now: f64, out: &mut Vec<Out>) {
        if !self.ended {
            self.tell(&FromMember::Leave, now, out);
            self.ended = true;
        }
    }

    /// Without a word about it.
    pub fn close(&mut self, now: f64, out: &mut Vec<Out>) {
        self.ended = true;
        self.on(now, out, |link, said| link.close(LinkEnd::Local, said));
    }
}
