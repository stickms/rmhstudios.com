//! The 1:1 call's state machine (`lib/call/state.ts`). The server keeps its own copy of it. An event that does not fit
//! the phase is ignored: signalling races, a `hangup` and a `decline` can cross on the wire.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    /// We dialled and wait for an answer.
    Outgoing,
    /// Their invite is on screen.
    Incoming,
    /// Answered; audio is not flowing yet.
    Connecting,
    Connected,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    Hangup,
    Declined,
    Cancelled,
    Missed,
    Busy,
    Failed,
    Blocked,
    Privacy,
    Offline,
}

impl Reason {
    /// As the hub writes it. One it does not know is a hang-up, which reads "Call ended".
    pub fn parse(text: &str) -> Self {
        match text {
            "declined" => Self::Declined,
            "cancelled" => Self::Cancelled,
            "missed" => Self::Missed,
            "busy" => Self::Busy,
            "failed" => Self::Failed,
            "blocked" => Self::Blocked,
            "privacy" => Self::Privacy,
            "offline" => Self::Offline,
            _ => Self::Hangup,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub phase: Phase,
    pub id: Option<String>,
    /// Set in `Ended`.
    pub reason: Option<Reason>,
    /// Epoch ms when media connected.
    pub connected_at: Option<f64>,
    pub muted: bool,
    pub peer_muted: bool,
}

pub enum Event {
    /// We pressed call; there is no id until the server answers.
    Dial,
    Ringing(String),
    Incoming(String),
    Accepted,
    MediaConnected(f64),
    End(Reason),
    SetMuted(bool),
    PeerMuted(bool),
    Reset,
}

impl Call {
    /// A new call cannot be started or received.
    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Ended)
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            // `Outgoing` starts here, not at the server's confirmation: every refusal arrives as an `End`, which needs
            // a call to end.
            Event::Dial if !self.busy() => *self = Self { phase: Phase::Outgoing, ..Self::default() },
            Event::Ringing(id) if self.phase == Phase::Outgoing && self.id.is_none() => self.id = Some(id),
            Event::Incoming(id) if !self.busy() => {
                *self = Self { phase: Phase::Incoming, id: Some(id), ..Self::default() };
            }
            Event::Accepted if matches!(self.phase, Phase::Outgoing | Phase::Incoming) => {
                self.phase = Phase::Connecting;
            }
            Event::MediaConnected(at) if self.phase == Phase::Connecting => {
                self.phase = Phase::Connected;
                self.connected_at = Some(at);
            }
            // The first reason stays.
            Event::End(reason) if self.busy() => {
                self.phase = Phase::Ended;
                self.reason = Some(reason);
            }
            Event::SetMuted(muted) if self.busy() => self.muted = muted,
            Event::PeerMuted(muted) if self.busy() => self.peer_muted = muted,
            Event::Reset => *self = Self::default(),
            _ => {}
        }
    }
}

/// `m:ss`, or `h:mm:ss` from an hour on.
pub fn clock(seconds: u32) -> String {
    let two = |n: u32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { [&h.to_string(), ":", &two(m), ":", &two(s)].concat() } else { [&m.to_string(), ":", &two(s)].concat() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(events: impl IntoIterator<Item = Event>) -> Call {
        let mut call = Call::default();
        events.into_iter().for_each(|e| call.apply(e));
        call
    }

    fn incoming() -> Call {
        after([Event::Incoming("c1".into())])
    }

    #[test]
    fn starts_idle() {
        assert_eq!(Call::default().phase, Phase::Idle);
        assert!(!Call::default().busy());
    }

    #[test]
    fn dialling_is_outgoing_before_the_server_answers_and_ringing_names_it() {
        let mut call = after([Event::Dial]);
        assert_eq!((call.phase, call.id.clone(), call.busy()), (Phase::Outgoing, None, true));
        call.apply(Event::Ringing("c1".into()));
        assert_eq!((call.phase, call.id.as_deref()), (Phase::Outgoing, Some("c1")));
    }

    #[test]
    fn a_refused_dial_ends() {
        for reason in [Reason::Offline, Reason::Busy, Reason::Privacy, Reason::Blocked] {
            let call = after([Event::Dial, Event::End(reason)]);
            assert_eq!((call.phase, call.reason), (Phase::Ended, Some(reason)));
        }
    }

    #[test]
    fn a_ringing_that_is_not_ours_changes_nothing() {
        let ringing = || Event::Ringing("c2".into());
        assert_eq!(after([ringing()]), Call::default());
        assert_eq!(after([Event::Dial, Event::Ringing("c1".into()), ringing()]).id.as_deref(), Some("c1"));
        let ended = after([Event::Dial, Event::End(Reason::Cancelled), ringing()]);
        assert_eq!((ended.phase, ended.id), (Phase::Ended, None));
    }

    #[test]
    fn walks_ringing_connecting_connected() {
        let mut call = incoming();
        assert_eq!(call.phase, Phase::Incoming);
        call.apply(Event::Accepted);
        assert_eq!(call.phase, Phase::Connecting);
        call.apply(Event::MediaConnected(5.0));
        assert_eq!((call.phase, call.connected_at), (Phase::Connected, Some(5.0)));
    }

    #[test]
    fn busy_ignores_a_second_dial_and_an_incoming() {
        for event in [Event::Dial, Event::Incoming("c2".into())] {
            let mut call = incoming();
            call.apply(event);
            assert_eq!(call, incoming());
        }
    }

    #[test]
    fn late_and_early_events_are_dropped() {
        let late = after([Event::Dial, Event::End(Reason::Missed), Event::Accepted]);
        assert_eq!((late.phase, late.reason), (Phase::Ended, Some(Reason::Missed)));
        assert_eq!(after([Event::MediaConnected(1.0)]), Call::default());
        assert_eq!(after([Event::Dial, Event::MediaConnected(1.0)]).phase, Phase::Outgoing);
    }

    #[test]
    fn the_first_end_reason_stays_and_idle_never_ends() {
        let call = after([Event::Dial, Event::End(Reason::Hangup), Event::End(Reason::Declined)]);
        assert_eq!(call.reason, Some(Reason::Hangup));
        assert_eq!(after([Event::End(Reason::Hangup)]), Call::default());
    }

    #[test]
    fn any_live_phase_can_end_and_an_ended_call_resets_or_gives_way() {
        for events in [
            vec![Event::Dial],
            vec![Event::Incoming("c".into())],
            vec![Event::Dial, Event::Accepted],
            vec![Event::Dial, Event::Accepted, Event::MediaConnected(1.0)],
        ] {
            let mut call = after(events);
            call.apply(Event::End(Reason::Hangup));
            assert_eq!((call.phase, call.busy()), (Phase::Ended, false));
            let mut next = call.clone();
            next.apply(Event::Dial);
            assert_eq!(next.phase, Phase::Outgoing);
            call.apply(Event::Reset);
            assert_eq!(call, Call::default());
        }
    }

    #[test]
    fn mute_is_kept_only_during_a_call() {
        let call = after([Event::Dial, Event::SetMuted(true), Event::PeerMuted(true)]);
        assert!(call.muted && call.peer_muted);
        let idle = after([Event::SetMuted(true), Event::PeerMuted(true)]);
        assert!(!idle.muted && !idle.peer_muted);
    }

    #[test]
    fn the_clock_reads_m_ss_and_h_mm_ss() {
        let read: Vec<_> = [0, 9, 75, 600, 3661].into_iter().map(clock).collect();
        assert_eq!(read, ["0:00", "0:09", "1:15", "10:00", "1:01:01"]);
    }
}
