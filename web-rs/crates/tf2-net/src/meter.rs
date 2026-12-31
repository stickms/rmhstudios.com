//! Loss, jitter and choke of a link, from the sequence header of its real traffic: the numbers that the net graph and the
//! scoreboard show.

use crate::wire::Sequence;

/// Loss is of this many of the latest messages.
const WINDOW: i64 = 128;

#[derive(Clone, Debug)]
pub struct Meter {
    got: [bool; WINDOW as usize],
    /// The highest number seen, which goes on past 65535. None before the first message.
    top: Option<i64>,
    /// How many of the numbers up to `top` count.
    span: i64,
    last_transit: Option<f64>,
    last: i64,
    /// Smoothed, in milliseconds.
    pub jitter_ms: f64,
    pub received: u32,
    recent_choke: f64,
    recent_sent: f64,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            got: [false; WINDOW as usize],
            top: None,
            span: 0,
            last_transit: None,
            last: -1,
            jitter_ms: 0.0,
            received: 0,
            recent_choke: 0.0,
            recent_sent: 0.0,
        }
    }
}

fn place(number: i64) -> usize {
    number.rem_euclid(WINDOW) as usize
}

impl Meter {
    pub fn record(&mut self, message: Sequence, now: f64) {
        self.received = self.received.saturating_add(1);
        let choke = f64::from(message.choke);
        self.recent_choke += choke;
        self.recent_sent += 1.0 + choke;
        if self.recent_sent > (WINDOW * 2) as f64 {
            self.recent_choke /= 2.0;
            self.recent_sent /= 2.0;
        }
        let number = match self.top {
            None => {
                let number = i64::from(message.number);
                self.got[place(number)] = true;
                self.span = 1;
                self.top = Some(number);
                number
            }
            Some(top) => {
                let ahead = i64::from(message.number.wrapping_sub(top as u16) as i16);
                let number = top + ahead;
                if ahead > 0 {
                    for missing in 1..ahead.min(WINDOW) {
                        self.got[place(number - missing)] = false;
                    }
                    self.got[place(number)] = true;
                    self.span = WINDOW.min(self.span + ahead);
                    self.top = Some(number);
                } else if -ahead < self.span {
                    // Late, but not lost after all.
                    self.got[place(number)] = true;
                }
                number
            }
        };
        // RFC 3550, over two messages that follow each other: how much longer this one was on its way.
        let transit = now - f64::from(message.sent_ms);
        if let Some(before) = self.last_transit
            && number == self.last + 1
        {
            let more = (((transit - before) % 65536.0) + 65536.0 + 32768.0) % 65536.0 - 32768.0;
            self.jitter_ms += (more.abs() - self.jitter_ms) / 16.0;
        }
        if number > self.last {
            self.last_transit = Some(transit);
            self.last = number;
        }
    }

    /// The share of the latest numbers that never came, 0 to 1.
    pub fn loss(&self) -> f64 {
        let Some(top) = self.top.filter(|_| self.span > 1) else { return 0.0 };
        let have = (0..self.span).filter(|back| self.got[place(top - back)]).count();
        (1.0 - have as f64 / self.span as f64).max(0.0)
    }

    /// The share of what the sender meant to send that it dropped itself, 0 to 1.
    pub fn choke(&self) -> f64 {
        if self.recent_sent > 0.0 { self.recent_choke / self.recent_sent } else { 0.0 }
    }
}
