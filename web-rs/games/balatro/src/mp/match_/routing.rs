//! Who a peer message goes to (`match/routing.ts`), from the targets the referee's outcomes set.

use super::super::types::{Id, Pairing, RefMsg, Team, TeamAB, TeamLives};
use super::super::value::Record;
use super::super::wire::{Direction, PeerMsg, SyncKind, meta};

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    All,
    To(Vec<Id>),
}

pub struct Routing {
    pub me: Id,
    pub roster: Vec<Id>,
    pub target: Option<Id>,
    pub card_target: Option<Id>,
    pub teams: Record<Team>,
    pub lives: Record<u64>,
    pub team_lives: TeamLives,
    /// The nemesis pairing and its ante.
    pub pairing: Option<(Pairing, u64)>,
    /// Who asked us for our deck and stats (answered once, then forgotten), in the order asked.
    deck_askers: Vec<Id>,
    stats_askers: Vec<Id>,
}

fn partner(pairing: &Pairing, me: &str) -> Option<Id> {
    pairing.get(me).filter(|p| !p.is_empty()).cloned()
}

impl Routing {
    pub fn new(me: Id, roster: Vec<Id>) -> Self {
        Self {
            me,
            roster,
            target: None,
            card_target: None,
            teams: Record::new(),
            lives: Record::new(),
            team_lives: TeamLives::default(),
            pairing: None,
            deck_askers: Vec::new(),
            stats_askers: Vec::new(),
        }
    }

    /// Folds one referee outcome.
    pub fn apply(&mut self, o: &RefMsg) {
        match o {
            RefMsg::NemesisPairing { pairing, ante } => {
                self.pairing = Some((pairing.clone(), *ante));
                self.target = partner(pairing, &self.me);
            }
            RefMsg::RoyaleTarget { targets } => {
                if let Some(t) = targets.get(&self.me) {
                    self.target = Some(t.clone()).filter(|t| !t.is_empty());
                }
            }
            RefMsg::ManhuntTarget { target_id } => {
                self.target = Some(target_id.clone()).filter(|t| !t.is_empty());
            }
            RefMsg::TeamCardTarget { pairing } => self.card_target = partner(pairing, &self.me),
            RefMsg::TeamRoster { roster } => self.teams = roster.clone(),
            RefMsg::PlayerLives { player_id, lives, .. } => {
                if player_id == "*all*" {
                    for id in &self.roster {
                        self.lives.insert(id.clone(), u64::from(*lives));
                    }
                } else {
                    self.lives.insert(player_id.clone(), u64::from(*lives));
                }
            }
            RefMsg::TeamLives { team_id, lives } => match team_id {
                TeamAB::A => self.team_lives.a = Some(*lives),
                TeamAB::B => self.team_lives.b = Some(*lives),
            },
            _ => {}
        }
    }

    /// Every Hunter (roster order) not known to be out of lives.
    fn hunters(&self) -> Vec<Id> {
        self.roster
            .iter()
            .filter(|id| self.teams.get(id) == Some(&Team::Hunter) && self.lives.get(id).is_none_or(|&l| l > 0))
            .cloned()
            .collect()
    }

    /// A received request: who to answer.
    pub fn note_request(&mut self, deck: bool, from: &str) {
        let set = if deck { &mut self.deck_askers } else { &mut self.stats_askers };
        if !set.iter().any(|id| id == from) {
            set.push(from.to_owned());
        }
    }

    /// Where one of my outgoing peer messages goes.
    pub fn route(&mut self, kind: &str, msg: Option<&PeerMsg>) -> Route {
        if meta(kind).is_some_and(|m| m.dir == Direction::PeerToAll) {
            return Route::All;
        }
        let target: Vec<Id> = self.target.iter().cloned().collect();
        Route::To(match msg {
            Some(PeerMsg::TrapFired(d)) => {
                if d.owner == self.me {
                    Vec::new()
                } else {
                    vec![d.owner.clone()]
                }
            }
            Some(PeerMsg::TrapPlant(_)) => {
                if self.teams.get(&self.me) == Some(&Team::Runner) {
                    self.hunters()
                } else {
                    self.card_target.as_ref().map_or(target, |c| vec![c.clone()])
                }
            }
            Some(PeerMsg::DeckRes(_) | PeerMsg::StatsRes(_)) => {
                let set = if kind == "deck_res" { &mut self.deck_askers } else { &mut self.stats_askers };
                let out = std::mem::take(set);
                if out.is_empty() { target } else { out }
            }
            Some(PeerMsg::Sync(d)) => match d.to.as_ref().filter(|to| !to.is_empty()) {
                Some(to) => vec![to.clone()],
                None if d.kind == SyncKind::Phantom => return Route::All,
                None => target,
            },
            _ => target,
        })
    }
}
