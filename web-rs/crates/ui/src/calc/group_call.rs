//! A group call's state machine (`lib/groupcall/state.ts`). The hub's roster is the truth; this keeps what is drawn.

use serde::Deserialize;

pub const MAX_PARTICIPANTS: usize = 8;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Participant {
    pub user_id: String,
    pub name: String,
    pub image: Option<String>,
    pub handle: Option<String>,
    pub muted: bool,
    pub host: bool,
    /// None while their phone still rings.
    pub joined_at: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    Incoming,
    /// Asking for the microphone, or waiting for the hub to let us in.
    Joining,
    Active,
    Ended,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub phase: Phase,
    pub id: Option<String>,
    /// `adhoc`, `community`, `party` or `profile`; empty until the hub says.
    pub origin: String,
    pub host: String,
    pub me: String,
    pub people: Vec<Participant>,
    /// The hub's word for why it ended.
    pub reason: String,
    pub muted: bool,
}

pub enum Event {
    Start { origin: String, me: String },
    Incoming { id: String, origin: String, host: String, me: String, people: Vec<Participant> },
    Join(String),
    Joined { id: String, origin: String, host: String, me: String, people: Vec<Participant> },
    Roster(Vec<Participant>),
    PeerJoined(Participant),
    PeerLeft(String),
    PeerMuted(String, bool),
    SetMuted(bool),
    End(String),
    Reset,
}

impl Room {
    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Ended)
    }

    /// Those in the room, first in first, then those still ringing.
    pub fn roster(&self) -> Vec<&Participant> {
        let mut all: Vec<&Participant> = self.people.iter().collect();
        all.sort_by(|a, b| {
            let (x, y) = (a.joined_at.unwrap_or(f64::MAX), b.joined_at.unwrap_or(f64::MAX));
            x.total_cmp(&y).then_with(|| a.user_id.cmp(&b.user_id))
        });
        all
    }

    pub fn joined(&self) -> usize {
        self.people.iter().filter(|p| p.joined_at.is_some()).count()
    }

    pub fn ringing(&self) -> usize {
        self.people.len() - self.joined()
    }

    /// Who we hold a connection to.
    pub fn mesh_peers(&self) -> Vec<String> {
        let joined = self.roster().into_iter().filter(|p| p.joined_at.is_some() && p.user_id != self.me);
        joined.map(|p| p.user_id.clone()).collect()
    }

    pub fn apply(&mut self, event: Event) {
        let listening = matches!(self.phase, Phase::Active | Phase::Incoming);
        match event {
            Event::Start { origin, me } if !self.busy() => {
                *self = Self { phase: Phase::Joining, origin, me, ..Self::default() };
            }
            Event::Incoming { id, origin, host, me, people } if !self.busy() => {
                *self = Self { phase: Phase::Incoming, id: Some(id), origin, host, me, people, ..Self::default() };
            }
            Event::Join(id) => match self.phase {
                Phase::Incoming if self.id.as_ref() == Some(&id) => self.phase = Phase::Joining,
                Phase::Idle | Phase::Ended => *self = Self { phase: Phase::Joining, id: Some(id), ..Self::default() },
                _ => {}
            },
            Event::Joined { id, origin, host, me, people } if self.phase == Phase::Joining => {
                *self = Self { phase: Phase::Active, id: Some(id), origin, host, me, people, ..std::mem::take(self) };
            }
            Event::Roster(people) if self.phase == Phase::Active => self.people = people,
            Event::PeerJoined(person) if listening => {
                match self.people.iter_mut().find(|p| p.user_id == person.user_id) {
                    Some(old) => *old = person,
                    None => self.people.push(person),
                }
            }
            Event::PeerLeft(id) if listening => self.people.retain(|p| p.user_id != id),
            Event::PeerMuted(id, muted) => {
                if let Some(person) = self.people.iter_mut().find(|p| p.user_id == id) {
                    person.muted = muted;
                }
            }
            Event::SetMuted(muted) if matches!(self.phase, Phase::Joining | Phase::Active) => self.muted = muted,
            Event::End(reason) if !matches!(self.phase, Phase::Idle | Phase::Ended) => {
                self.phase = Phase::Ended;
                self.reason = reason;
            }
            Event::Reset => *self = Self::default(),
            _ => {}
        }
    }
}

/// Of the two ends of a leg, the one with the lower id offers: both work it out alone, so they never both offer.
pub fn offers(me: &str, them: &str) -> bool {
    me < them
}

/// The speaking gate (`SPEAKING_RMS_THRESHOLD`, `SPEAKING_RELEASE_MS`): loud starts it at once, and it holds through the
/// gaps of speech. Takes and returns when the voice was last loud (ms).
pub fn speaks(rms: f32, speaking: bool, loud_at: f64, now: f64) -> (bool, f64) {
    if rms >= 0.045 {
        return (true, now);
    }
    (speaking && now - loud_at < 320.0, loud_at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, at: Option<f64>) -> Participant {
        Participant { user_id: id.into(), joined_at: at, ..Participant::default() }
    }

    #[test]
    fn speaking_starts_at_once_and_lets_go_late() {
        assert_eq!(speaks(0.01, false, 0.0, 1000.0), (false, 0.0));
        assert_eq!(speaks(0.05, false, 0.0, 1000.0), (true, 1000.0));
        assert_eq!(speaks(0.0, true, 1000.0, 1300.0), (true, 1000.0));
        assert_eq!(speaks(0.0, true, 1000.0, 1320.0), (false, 1000.0));
    }

    fn joined(room: &mut Room) {
        room.apply(Event::Joined {
            id: "c1".into(),
            origin: "adhoc".into(),
            host: "a".into(),
            me: "b".into(),
            people: vec![person("c", None), person("b", Some(2.0)), person("a", Some(1.0))],
        });
    }

    fn ring(room: &mut Room, id: &str) {
        let (origin, host, me) = ("adhoc".into(), "a".into(), "b".into());
        room.apply(Event::Incoming { id: id.into(), origin, host, me, people: vec![person("a", Some(1.0))] });
    }

    #[test]
    fn starting_and_joining() {
        let mut room = Room::default();
        joined(&mut room);
        assert_eq!(room.phase, Phase::Idle, "a join nobody asked for changes nothing");
        room.apply(Event::Start { origin: "adhoc".into(), me: "b".into() });
        room.apply(Event::SetMuted(true));
        joined(&mut room);
        assert_eq!((room.phase, room.muted), (Phase::Active, true));
        assert_eq!(room.roster().iter().map(|p| p.user_id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!((room.joined(), room.ringing(), room.mesh_peers()), (2, 1, vec!["a".to_owned()]));
    }

    #[test]
    fn a_second_ring_never_replaces_the_first() {
        let mut room = Room::default();
        ring(&mut room, "c1");
        ring(&mut room, "c2");
        room.apply(Event::Join("c2".into()));
        assert_eq!((room.phase, room.id.as_deref()), (Phase::Incoming, Some("c1")));
        room.apply(Event::Join("c1".into()));
        assert_eq!(room.phase, Phase::Joining);
    }

    #[test]
    fn the_roster_follows_the_hub() {
        let mut room = Room::default();
        room.apply(Event::Join("c1".into()));
        joined(&mut room);
        room.apply(Event::PeerJoined(person("c", Some(3.0))));
        room.apply(Event::PeerMuted("c".into(), true));
        assert_eq!(room.joined(), 3);
        assert!(room.people.iter().any(|p| p.user_id == "c" && p.muted));
        room.apply(Event::PeerLeft("a".into()));
        assert_eq!(room.people.len(), 2);
        room.apply(Event::Roster(vec![person("b", Some(2.0))]));
        assert!(room.mesh_peers().is_empty());
    }

    #[test]
    fn an_ended_room_takes_nothing_but_a_new_one() {
        let mut room = Room::default();
        room.apply(Event::End("left".into()));
        assert_eq!(room.phase, Phase::Idle);
        ring(&mut room, "c1");
        room.apply(Event::End("declined".into()));
        room.apply(Event::End("left".into()));
        room.apply(Event::PeerJoined(person("z", None)));
        assert_eq!((room.phase, room.reason.as_str(), room.people.len()), (Phase::Ended, "declined", 1));
        ring(&mut room, "c2");
        assert_eq!(room.phase, Phase::Incoming);
        room.apply(Event::Reset);
        assert_eq!(room, Room::default());
    }

    #[test]
    fn one_side_offers() {
        assert!(offers("a", "b") && !offers("b", "a"));
    }
}
