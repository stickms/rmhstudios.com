//! The way into a match, step by step: the dashboard's side panels (the list of modes, Casual, or Mann vs. Machine with
//! its tour and missions), the queue, "your match is ready", and the match. There is no matchmaking behind it: the queue
//! is a wait, and the match that is found is the one the page starts.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::maps::{self, MAPS, Mode};

/// How long the queue takes, in seconds.
pub const QUEUE_SECONDS: f64 = 10.0;
/// How long a match that is ready waits before it is joined by itself.
pub const AUTO_JOIN_SECONDS: f64 = 4.0;
/// How long "Joining…" is seen before the loading screen.
pub const JOINING_SECONDS: f64 = 1.0;

/// The modes in the Casual list: those there are maps for.
pub const CASUAL: [Mode; 5] = [Mode::CpAd, Mode::Ctf, Mode::Cp, Mode::Koth, Mode::Pl];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Panel {
    Playlist,
    Casual,
    MvmModes,
    Mvm,
}

/// What is queued for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Casual,
    Mvm,
}

/// A tour or a mission: its token, its English, and how hard it is.
pub struct Row {
    pub token: &'static str,
    pub name: &'static str,
    pub skill: &'static str,
}

const fn row(token: &'static str, name: &'static str, skill: &'static str) -> Row {
    Row { token, name, skill }
}
pub static TOURS: [Row; 5] = [
    row("TF_MvM_Tour_Intermediate_1", "Operation Oil Spill", "Intermediate"),
    row("TF_MvM_Tour_Advanced_1", "Operation Steel Trap", "Advanced"),
    row("TF_MvM_Tour_Advanced_2", "Operation Mecha Engine", "Advanced"),
    row("TF_MvM_Tour_Advanced_3", "Operation Two Cities", "Advanced"),
    row("TF_MvM_Tour_Expert_1", "Operation Gear Grinder", "Expert"),
];
pub static MISSIONS: [Row; 8] = [
    row("TF_MVM_Challenge_CoalTown1", "Crash Course", "Normal"),
    row("TF_MVM_Challenge_Decoy1", "Doe's Drill", "Normal"),
    row("TF_MVM_Challenge_Mannworks1", "Mann-euvers", "Normal"),
    row("TF_MVM_Challenge_BigRock", "Benign Infiltration", "Normal"),
    row("TF_MVM_Challenge_CoalTown_Intermediate", "Cave-in", "Intermediate"),
    row("TF_MVM_Challenge_Decoy_Intermediate", "Doe's Doom", "Intermediate"),
    row("TF_MVM_Challenge_CoalTown2", "Ctrl+Alt+Destruction", "Advanced"),
    row("TF_MVM_Challenge_Mannhattan1", "Empire Escalation", "Advanced"),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Queue {
    pub kind: Kind,
    /// Since when, in seconds of the caller's clock.
    pub at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Found {
    pub kind: Kind,
    pub at: f64,
    pub joining: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mvm {
    /// Mann Up, which counts, and not Boot Camp.
    pub mann_up: bool,
    /// Missions are picked, and not a tour.
    #[serde(skip)]
    pub at_missions: bool,
    pub tour: usize,
    pub missions: BTreeSet<usize>,
    /// "Join game in progress".
    pub late: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Flow {
    /// The open side panels, the active one last.
    pub panels: Vec<Panel>,
    pub queue: Option<Queue>,
    pub found: Option<Found>,
    /// The match to load: the caller starts it, and then says [`Action::Started`].
    pub ready: Option<Kind>,
    /// The Casual maps that are ticked. A mode is ticked while one of its maps is.
    pub maps: BTreeSet<&'static str>,
    /// The modes whose maps are seen.
    pub open: BTreeSet<Mode>,
    /// How far the list is moved, in units of the files.
    pub scroll: f64,
    /// What the list's save button kept.
    pub saved: BTreeSet<&'static str>,
    /// Which help bubble of the Casual list is open.
    pub help: Option<usize>,
    pub mvm: Mvm,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// "Find a Game".
    Find,
    Casual,
    MvmModes,
    /// Mann Up, or Boot Camp.
    MvmMode(bool),
    /// On to the missions, or back to the tours.
    Missions(bool),
    Tour(usize),
    Mission(usize),
    /// Ticks one mode, or all of them.
    Mode(Option<Mode>),
    Map(&'static str),
    Late,
    Unfold(Mode),
    Scroll(f64),
    SaveMaps,
    RestoreMaps,
    Help(Option<usize>),
    Queue(Kind),
    LeaveQueue,
    Join,
    Close,
    Return,
    Started,
    /// Time has passed.
    Tick,
}

fn all_maps() -> BTreeSet<&'static str> {
    MAPS.iter().filter(|map| CASUAL.contains(&map.mode)).map(|map| map.name).collect()
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, one: T) {
    if !set.remove(&one) {
        set.insert(one);
    }
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            panels: Vec::new(),
            queue: None,
            found: None,
            ready: None,
            maps: all_maps(),
            open: BTreeSet::new(),
            scroll: 0.0,
            saved: all_maps(),
            help: None,
            mvm: Mvm { mann_up: false, at_missions: true, tour: 0, missions: [0].into(), late: false },
        }
    }
}

impl Flow {
    /// Whether the box of a mode, or of all of them, is ticked.
    pub fn is_on(&self, mode: Option<Mode>) -> bool {
        match mode {
            None => !self.maps.is_empty(),
            Some(mode) => self.maps.iter().any(|name| maps::find(name).is_some_and(|map| map.mode == mode)),
        }
    }
    pub fn can_queue(&self, kind: Kind) -> bool {
        let busy = self.queue.is_some() || self.found.is_some() || self.ready.is_some();
        !busy
            && match kind {
                Kind::Casual => !self.maps.is_empty(),
                Kind::Mvm => !self.mvm.missions.is_empty(),
            }
    }
    /// Whether time takes it on: only then it needs a [`Action::Tick`].
    pub fn waits(&self) -> bool {
        self.queue.is_some() || self.found.is_some()
    }

    /// `now` is in seconds.
    pub fn step(&mut self, action: Action, now: f64) {
        match action {
            Action::Find => {
                if self.panels.is_empty() {
                    self.panels.push(Panel::Playlist);
                }
            }
            Action::Casual => self.panels = vec![Panel::Playlist, Panel::Casual],
            Action::MvmModes => self.panels = vec![Panel::Playlist, Panel::MvmModes],
            Action::MvmMode(mann_up) => {
                self.panels = vec![Panel::Playlist, Panel::MvmModes, Panel::Mvm];
                // Mann Up begins with a tour.
                (self.mvm.mann_up, self.mvm.at_missions) = (mann_up, !mann_up);
            }
            Action::Missions(at) => self.mvm.at_missions = at,
            Action::Tour(at) if at < TOURS.len() => self.mvm.tour = at,
            Action::Mission(at) if at < MISSIONS.len() => toggle(&mut self.mvm.missions, at),
            Action::Tour(_) | Action::Mission(_) => {}
            Action::Late => self.mvm.late = !self.mvm.late,
            Action::Mode(mode) => {
                let is = |name: &str| mode.is_none() || maps::find(name).is_some_and(|map| Some(map.mode) == mode);
                // All off while any is on.
                if self.is_on(mode) {
                    self.maps.retain(|name| !is(name));
                } else {
                    self.maps.extend(all_maps().into_iter().filter(|name| is(name)));
                }
            }
            Action::Map(name) => toggle(&mut self.maps, name),
            Action::Unfold(mode) => toggle(&mut self.open, mode),
            Action::Scroll(to) => self.scroll = to.max(0.0),
            Action::SaveMaps => self.saved.clone_from(&self.maps),
            Action::RestoreMaps => self.maps.clone_from(&self.saved),
            Action::Help(at) => self.help = at,
            Action::Queue(kind) => {
                if self.can_queue(kind) {
                    self.panels.clear();
                    self.help = None;
                    self.queue = Some(Queue { kind, at: now });
                }
            }
            Action::LeaveQueue => self.queue = None,
            Action::Join => match (&mut self.found, self.queue) {
                (Some(found), _) => {
                    if !found.joining {
                        *found = Found { joining: true, at: now, ..*found };
                    }
                }
                // Without the wait.
                (None, Some(queue)) => {
                    self.queue = None;
                    self.found = Some(Found { kind: queue.kind, at: now, joining: false });
                }
                _ => {}
            },
            Action::Close => {
                if !self.panels.is_empty() {
                    self.panels.clear();
                    self.help = None;
                }
            }
            // The help bubble closes first.
            Action::Return => {
                if self.help.take().is_none() {
                    self.panels.pop();
                }
            }
            Action::Started => {
                self.panels.clear();
                (self.queue, self.found, self.ready) = (None, None, None);
            }
            Action::Tick => self.tick(now),
        }
    }

    fn tick(&mut self, now: f64) {
        if let Some(queue) = self.queue.filter(|queue| now - queue.at >= QUEUE_SECONDS) {
            self.panels.clear();
            self.queue = None;
            self.found = Some(Found { kind: queue.kind, at: now, joining: false });
        } else if let Some(found) = self.found {
            if !found.joining && now - found.at >= AUTO_JOIN_SECONDS {
                self.found = Some(Found { joining: true, at: now, ..found });
            } else if found.joining && now - found.at >= JOINING_SECONDS {
                self.found = None;
                self.ready = Some(found.kind);
            }
        }
    }
}
