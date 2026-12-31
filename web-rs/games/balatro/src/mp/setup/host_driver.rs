//! `setup/host-driver.ts`: the lobby host runs the votes and the draft on its clock. A handle: clones are the same
//! driver.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use serde::Serialize;

use super::draft::{
    DraftInput, DraftOpen, DraftState, DraftStep, draft_candidates, draft_step, draft_view, open_draft,
};
use super::votes::{
    TRAP_OPTIONS, VoteInput, VoteOpen, VoteState, VoteStep, open_vote, ruleset_vote_options, setup_plan,
    trap_vote_applies, vote_step, vote_view,
};
use crate::mp::seams::Cancel;
use crate::mp::types::{Id, LobbyKind, QueueMode, SetupKind, SetupView};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupResult {
    pub ruleset: String,
    /// None: the step did not run.
    pub trap_cards: Option<bool>,
    pub deck: String,
    pub stake: u32,
}

pub trait SetupDriverDeps {
    fn now(&self) -> f64;
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel;
    /// A raw host seed from the platform's CSPRNG.
    fn random_int(&self) -> u32;
    fn publish(&self, view: SetupView);
    fn done(&self, result: SetupResult);
}

#[derive(Clone, Debug)]
pub struct SetupDriverOptions {
    pub kind: LobbyKind,
    pub queue_mode: QueueMode,
    /// Seated players, in join order.
    pub players: Vec<Id>,
    pub connected: Option<Vec<Id>>,
    /// Used when no vote runs.
    pub default_ruleset: Option<String>,
    pub vote_window_ms: Option<f64>,
    pub max_stake: Option<f64>,
}

/// Which of a vote's inputs `input` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupInputKind {
    Vote,
    Draft,
}

#[derive(Clone)]
enum Running {
    Vote(VoteState),
    Draft(DraftState),
}

struct Inner {
    deps: Rc<dyn SetupDriverDeps>,
    opts: SetupDriverOptions,
    steps: Vec<SetupKind>,
    next_step: Cell<usize>,
    running: RefCell<Option<Running>>,
    cancel_wake: RefCell<Option<Cancel>>,
    connected: RefCell<Vec<Id>>,
    stopped: Cell<bool>,
    finished: Cell<bool>,
    nonce: Cell<u32>,
    result: RefCell<SetupResult>,
}

#[derive(Clone)]
pub struct SetupHostDriver(Rc<Inner>);

fn base36(mut n: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit(n % 36, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            return out.into_iter().rev().collect();
        }
    }
}

impl SetupHostDriver {
    pub fn new(deps: Rc<dyn SetupDriverDeps>, opts: SetupDriverOptions) -> Self {
        let ruleset = opts.default_ruleset.clone().unwrap_or_else(|| {
            let small = opts.queue_mode == QueueMode::PvpSmallworld;
            if small { "ruleset_mp_smallworld" } else { "ruleset_mp_balanced" }.to_owned()
        });
        Self(Rc::new(Inner {
            steps: setup_plan(opts.kind, opts.queue_mode),
            next_step: Cell::new(0),
            running: RefCell::new(None),
            cancel_wake: RefCell::new(None),
            connected: RefCell::new(opts.connected.clone().unwrap_or_else(|| opts.players.clone())),
            stopped: Cell::new(false),
            finished: Cell::new(false),
            nonce: Cell::new(0),
            result: RefCell::new(SetupResult { ruleset, trap_cards: None, deck: "b_red".into(), stake: 1 }),
            deps,
            opts,
        }))
    }

    pub fn done(&self) -> bool {
        self.0.finished.get()
    }

    pub fn result(&self) -> SetupResult {
        self.0.result.borrow().clone()
    }

    /// The step on screen.
    pub fn view(&self) -> Option<SetupView> {
        let at = self.0.deps.now();
        self.0.running.borrow().as_ref().map(|r| match r {
            Running::Draft(s) => draft_view(s, at),
            Running::Vote(s) => vote_view(s, at),
        })
    }

    pub fn start(&self) {
        if self.0.next_step.get() > 0 || self.0.stopped.get() {
            return;
        }
        self.next();
    }

    /// A cast (votes) or a ban or pick (draft) from a seated player.
    pub fn input(&self, from: &str, kind: SetupInputKind, step_id: &str, value: &str) {
        let Some(running) = self.0.running.borrow().clone() else { return };
        let id = match &running {
            Running::Vote(s) => &s.step_id,
            Running::Draft(s) => &s.step_id,
        };
        if self.0.stopped.get() || id != step_id || !self.0.opts.players.iter().any(|p| p == from) {
            return;
        }
        let at = self.0.deps.now();
        match running {
            Running::Draft(s) if kind == SetupInputKind::Draft => {
                let input = DraftInput::Choose { at, from: from.to_owned(), key: value.to_owned() };
                self.apply_draft(draft_step(&s, &input));
            }
            Running::Vote(s) if kind == SetupInputKind::Vote => {
                let input = VoteInput::Cast { at, from: from.to_owned(), option: value.to_owned() };
                self.apply_vote(vote_step(&s, &input));
            }
            _ => {}
        }
    }

    /// Who is connected now: a vote closes early once all of them voted.
    pub fn presence(&self, connected: &[Id]) {
        let sorted = |ids: &[Id]| {
            let mut s: Vec<&str> = ids.iter().map(String::as_str).collect();
            s.sort_unstable();
            s.join("\n")
        };
        if sorted(connected) == sorted(&self.0.connected.borrow()) {
            return;
        }
        *self.0.connected.borrow_mut() = connected.to_vec();
        let Some(Running::Vote(s)) = self.0.running.borrow().clone() else { return };
        if self.0.stopped.get() {
            return;
        }
        let input = VoteInput::Presence { at: self.0.deps.now(), connected: connected.to_vec() };
        self.apply_vote(vote_step(&s, &input));
    }

    pub fn stop(&self) {
        self.0.stopped.set(true);
        self.disarm();
    }

    fn disarm(&self) {
        let cancel = self.0.cancel_wake.borrow_mut().take();
        if let Some(cancel) = cancel {
            cancel();
        }
    }

    fn step_id(&self, kind: SetupKind) -> String {
        self.0.nonce.set(self.0.nonce.get() + 1);
        let short = match kind {
            SetupKind::RulesetVote => "rv",
            SetupKind::TrapVote => "tv",
            SetupKind::Draft => "dr",
        };
        let id = [short, &self.0.nonce.get().to_string(), "-", &base36(self.0.deps.random_int())].concat();
        id.chars().take(32).collect()
    }

    fn next(&self) {
        if self.0.stopped.get() {
            return;
        }
        let at_step = self.0.next_step.get();
        self.0.next_step.set(at_step + 1);
        let at = self.0.deps.now();
        let Some(&kind) = self.0.steps.get(at_step) else {
            self.finish();
            return;
        };
        let ruleset = self.0.result.borrow().ruleset.clone();
        if kind == SetupKind::TrapVote && !trap_vote_applies(&ruleset) {
            self.next();
            return;
        }
        if kind == SetupKind::Draft {
            let step_id = self.step_id(kind);
            let state = open_draft(&DraftOpen {
                step_id,
                players: self.0.opts.players.clone(),
                candidates: draft_candidates(&ruleset),
                at,
                rng_state: self.0.deps.random_int().into(),
                max_stake: self.0.opts.max_stake,
            });
            *self.0.running.borrow_mut() = Some(Running::Draft(state.clone()));
            self.apply_draft(draft_step(&state, &DraftInput::Tick { at }));
            return;
        }
        let step_id = self.step_id(kind);
        let options = if kind == SetupKind::RulesetVote {
            ruleset_vote_options()
        } else {
            TRAP_OPTIONS.map(str::to_owned).to_vec()
        };
        let connected = self.0.connected.borrow().clone();
        let state = open_vote(&VoteOpen {
            step_id,
            kind,
            options,
            voters: self.0.opts.players.clone(),
            connected: Some(connected),
            at,
            window_ms: self.0.opts.vote_window_ms,
            rng_state: self.0.deps.random_int().into(),
        });
        *self.0.running.borrow_mut() = Some(Running::Vote(state.clone()));
        self.apply_vote(vote_step(&state, &VoteInput::Tick { at }));
    }

    fn apply_vote(&self, step: VoteStep) {
        let kind = step.state.kind;
        *self.0.running.borrow_mut() = Some(Running::Vote(step.state));
        self.0.deps.publish(step.view);
        if let Some(result) = step.result {
            if kind == SetupKind::RulesetVote {
                self.0.result.borrow_mut().ruleset = result;
            } else {
                self.0.result.borrow_mut().trap_cards = Some(result == "traps_on");
            }
            self.disarm();
            self.next();
            return;
        }
        self.arm(step.wake_at);
    }

    fn apply_draft(&self, step: DraftStep) {
        *self.0.running.borrow_mut() = Some(Running::Draft(step.state));
        self.0.deps.publish(step.view);
        if let Some(pick) = step.result {
            {
                let mut result = self.0.result.borrow_mut();
                result.deck = pick.deck;
                result.stake = pick.stake;
            }
            self.disarm();
            self.next();
            return;
        }
        self.arm(step.wake_at);
    }

    fn arm(&self, wake_at: Option<f64>) {
        self.disarm();
        let Some(wake_at) = wake_at.filter(|_| !self.0.stopped.get()) else { return };
        let ms = (wake_at - self.0.deps.now()).max(0.0);
        let weak: Weak<Inner> = Rc::downgrade(&self.0);
        let cancel = self.0.deps.after(
            ms,
            Box::new(move || {
                if let Some(inner) = weak.upgrade() {
                    // The timer fired: nothing to cancel.
                    drop(inner.cancel_wake.borrow_mut().take());
                    SetupHostDriver(inner).tick();
                }
            }),
        );
        *self.0.cancel_wake.borrow_mut() = Some(cancel);
    }

    fn tick(&self) {
        let Some(running) = self.0.running.borrow().clone() else { return };
        if self.0.stopped.get() {
            return;
        }
        let at = self.0.deps.now();
        match running {
            Running::Draft(s) => self.apply_draft(draft_step(&s, &DraftInput::Tick { at })),
            Running::Vote(s) => self.apply_vote(vote_step(&s, &VoteInput::Tick { at })),
        }
    }

    fn finish(&self) {
        if self.0.finished.replace(true) {
            return;
        }
        self.disarm();
        let result = self.result();
        self.0.deps.done(result);
    }
}
