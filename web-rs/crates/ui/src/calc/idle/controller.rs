//! The takeover's state machine (`features/mjify/idle/controller.ts`): armed, prep, waiting, morph, settled, return and
//! armed again, with a scroll taking morph or settled to mosh. It knows nothing about pages: what it cannot do itself it
//! answers as [`Effect`]s, and what happens later is told to it with the run it belongs to.

use super::{MAX_FAILURES, START_AT_MS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Armed,
    Prep,
    Waiting,
    Morph,
    Settled,
    Mosh,
    Return,
}

/// A takeover that is ready to show.
pub trait Takeover {
    /// Fade in and start the forward morph. False when it cannot.
    fn show(&mut self) -> bool;
    /// The document scrolled: mosh. False when it cannot.
    fn scroll(&mut self) -> bool;
    /// Reverse or fade, then release. [`Controller::returned`] is told when the page is clear.
    fn return_home(&mut self);
    /// Release everything now. Harmless the second time.
    fn dispose(&mut self);
}

/// What whoever drives the controller has to do.
#[derive(PartialEq, Eq, Debug)]
pub enum Effect {
    /// Prepare a takeover for this run, and tell [`Controller::prepared`].
    Prepare(u32),
    /// Call [`Controller::wait_over`] with this run in so many milliseconds.
    Wait(u32, u32),
    /// Stop the preparation and the wait under way.
    Cancel,
    /// Back in armed: the idle period starts over.
    Armed,
    /// A preparation failed or was refused, which counts against the limit.
    Declined,
}

pub struct Controller<T> {
    state: State,
    failures: u32,
    /// Bumped by every begin: what belongs to an earlier run is not heard.
    run: u32,
    takeover: Option<T>,
}

impl<T: Takeover> Default for Controller<T> {
    fn default() -> Self {
        Self { state: State::Armed, failures: 0, run: 0, takeover: None }
    }
}

impl<T: Takeover> Controller<T> {
    pub fn state(&self) -> State {
        self.state
    }

    fn drop_takeover(&mut self) {
        if let Some(mut takeover) = self.takeover.take() {
            takeover.dispose();
        }
    }

    fn rearm(&mut self) -> Vec<Effect> {
        self.state = State::Armed;
        vec![Effect::Armed]
    }

    fn teardown(&mut self) -> Vec<Effect> {
        if self.state == State::Armed {
            return Vec::new();
        }
        self.drop_takeover();
        self.run += 1;
        self.state = State::Armed;
        vec![Effect::Cancel, Effect::Armed]
    }

    fn fail(&mut self) -> Vec<Effect> {
        self.failures += 1;
        self.state = State::Armed;
        vec![Effect::Declined, Effect::Armed]
    }

    /// The preparation lead has passed.
    pub fn begin(&mut self, preconditions: bool) -> Vec<Effect> {
        if self.state != State::Armed {
            return Vec::new();
        }
        if self.failures >= MAX_FAILURES || !preconditions {
            return vec![Effect::Armed];
        }
        self.state = State::Prep;
        self.run += 1;
        vec![Effect::Prepare(self.run)]
    }

    fn start_morph(&mut self) -> Vec<Effect> {
        self.state = State::Morph;
        if self.takeover.as_mut().is_some_and(Takeover::show) {
            return Vec::new();
        }
        self.drop_takeover();
        self.run += 1;
        self.fail()
    }

    /// `idle_for`: how long the visitor has been still.
    pub fn prepared(&mut self, run: u32, takeover: Option<T>, idle_for: f64) -> Vec<Effect> {
        if run != self.run || self.state != State::Prep {
            if let Some(mut takeover) = takeover {
                takeover.dispose();
            }
            return Vec::new();
        }
        let Some(takeover) = takeover else { return self.fail() };
        self.takeover = Some(takeover);
        self.state = State::Waiting;
        let wait = START_AT_MS - idle_for;
        if wait <= 0.0 { self.start_morph() } else { vec![Effect::Wait(run, wait.ceil() as u32)] }
    }

    pub fn wait_over(&mut self, run: u32) -> Vec<Effect> {
        if run != self.run || self.state != State::Waiting {
            return Vec::new();
        }
        self.start_morph()
    }

    /// The morph has come to rest.
    pub fn settled(&mut self, run: u32) {
        if run == self.run && self.state == State::Morph {
            self.state = State::Settled;
        }
    }

    fn showing(&self) -> bool {
        matches!(self.state, State::Morph | State::Settled | State::Mosh)
    }

    /// The document scrolled: a takeover on screen moshes; anything else is activity.
    pub fn scrolled(&mut self) -> Vec<Effect> {
        if self.showing() && self.takeover.as_mut().is_some_and(Takeover::scroll) {
            self.state = State::Mosh;
            return Vec::new();
        }
        self.activity()
    }

    /// Every block of the mosh shows the page.
    pub fn spent(&mut self, run: u32) -> Vec<Effect> {
        if run != self.run || self.state != State::Mosh {
            return Vec::new();
        }
        self.drop_takeover();
        self.run += 1;
        self.rearm()
    }

    pub fn activity(&mut self) -> Vec<Effect> {
        if self.state == State::Return {
            return Vec::new();
        }
        if self.showing() {
            self.state = State::Return;
            if let Some(takeover) = self.takeover.as_mut() {
                takeover.return_home();
            }
            return Vec::new();
        }
        self.teardown()
    }

    /// The page is clear again.
    pub fn returned(&mut self, run: u32) -> Vec<Effect> {
        if run != self.run || self.state != State::Return {
            return Vec::new();
        }
        self.drop_takeover();
        self.run += 1;
        self.rearm()
    }

    /// Resize, hidden, another page: down at once.
    pub fn interrupt(&mut self) -> Vec<Effect> {
        self.teardown()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::calc::idle::PREP_AT_MS;

    #[derive(Default)]
    struct Seen {
        show: u32,
        scroll: u32,
        home: u32,
        dispose: u32,
    }

    struct Fake {
        seen: Rc<RefCell<Seen>>,
        mosh: bool,
        shows: bool,
    }

    impl Takeover for Fake {
        fn show(&mut self) -> bool {
            self.seen.borrow_mut().show += 1;
            self.shows
        }
        fn scroll(&mut self) -> bool {
            self.seen.borrow_mut().scroll += 1;
            self.mosh
        }
        fn return_home(&mut self) {
            self.seen.borrow_mut().home += 1;
        }
        fn dispose(&mut self) {
            self.seen.borrow_mut().dispose += 1;
        }
    }

    fn fake(mosh: bool, shows: bool) -> (Fake, Rc<RefCell<Seen>>) {
        let seen = Rc::new(RefCell::new(Seen::default()));
        (Fake { seen: seen.clone(), mosh, shows }, seen)
    }

    fn prepping(c: &mut Controller<Fake>) -> u32 {
        match c.begin(true)[..] {
            [Effect::Prepare(run)] => run,
            ref other => panic!("{other:?}"),
        }
    }

    fn morphing(mosh: bool) -> (Controller<Fake>, u32, Rc<RefCell<Seen>>) {
        let mut c = Controller::default();
        let run = prepping(&mut c);
        let (t, seen) = fake(mosh, true);
        c.prepared(run, Some(t), START_AT_MS);
        assert_eq!(c.state(), State::Morph);
        (c, run, seen)
    }

    #[test]
    fn declines_when_preconditions_fail() {
        let mut c = Controller::<Fake>::default();
        assert_eq!(c.begin(false), [Effect::Armed]);
        assert_eq!(c.state(), State::Armed);
    }

    #[test]
    fn prep_waits_until_ten_seconds() {
        let mut c = Controller::default();
        let run = prepping(&mut c);
        assert_eq!(c.state(), State::Prep);
        let (t, seen) = fake(true, true);
        assert_eq!(c.prepared(run, Some(t), PREP_AT_MS), [Effect::Wait(run, 2000)]);
        assert_eq!((c.state(), seen.borrow().show), (State::Waiting, 0));
        c.wait_over(run);
        assert_eq!((c.state(), seen.borrow().show), (State::Morph, 1));
        c.settled(run);
        assert_eq!(c.state(), State::Settled);
    }

    #[test]
    fn a_late_preparation_morphs_at_once() {
        let mut c = Controller::default();
        let run = prepping(&mut c);
        let (t, seen) = fake(true, true);
        assert_eq!(c.prepared(run, Some(t), START_AT_MS + 500.0), []);
        assert_eq!((c.state(), seen.borrow().show), (State::Morph, 1));
    }

    #[test]
    fn activity_during_prep_aborts_and_is_no_failure() {
        let mut c = Controller::default();
        for _ in 0..=MAX_FAILURES {
            let run = prepping(&mut c);
            assert_eq!(c.activity(), [Effect::Cancel, Effect::Armed]);
            assert_eq!(c.prepared(run, None, PREP_AT_MS), []);
        }
        let run = prepping(&mut c);
        c.activity();
        let (t, seen) = fake(true, true);
        assert_eq!(c.prepared(run, Some(t), START_AT_MS), []);
        assert_eq!((seen.borrow().dispose, seen.borrow().show), (1, 0));
    }

    #[test]
    fn activity_while_waiting_disposes() {
        let mut c = Controller::default();
        let run = prepping(&mut c);
        let (t, seen) = fake(true, true);
        c.prepared(run, Some(t), PREP_AT_MS);
        c.activity();
        assert_eq!((c.state(), seen.borrow().dispose), (State::Armed, 1));
        assert_eq!(c.wait_over(run), []);
        assert_eq!(seen.borrow().show, 0);
    }

    #[test]
    fn activity_on_screen_returns_home_then_rearms() {
        let (mut c, run, seen) = morphing(true);
        assert_eq!(c.activity(), []);
        assert_eq!(c.activity(), []);
        assert_eq!((c.state(), seen.borrow().home, seen.borrow().dispose), (State::Return, 1, 0));
        assert_eq!(c.returned(run), [Effect::Armed]);
        assert_eq!(c.state(), State::Armed);
    }

    #[test]
    fn a_scroll_on_screen_moshes_and_later_input_returns() {
        let (mut c, run, seen) = morphing(true);
        c.scrolled();
        c.scrolled();
        c.settled(run);
        assert_eq!((c.state(), seen.borrow().scroll, seen.borrow().home), (State::Mosh, 2, 0));
        c.activity();
        assert_eq!((c.state(), seen.borrow().home), (State::Return, 1));
    }

    #[test]
    fn a_scroll_during_prep_is_activity() {
        let mut c = Controller::<Fake>::default();
        prepping(&mut c);
        assert_eq!(c.scrolled(), [Effect::Cancel, Effect::Armed]);
    }

    #[test]
    fn a_worn_out_mosh_rearms() {
        let (mut c, run, seen) = morphing(true);
        c.scrolled();
        assert_eq!(c.spent(run), [Effect::Armed]);
        c.activity();
        assert_eq!((c.state(), seen.borrow().home), (State::Armed, 0));
    }

    #[test]
    fn a_takeover_that_cannot_mosh_returns_on_a_scroll() {
        let (mut c, _, seen) = morphing(false);
        c.scrolled();
        assert_eq!((c.state(), seen.borrow().home), (State::Return, 1));
    }

    #[test]
    fn interrupt_disposes_and_rearms_once() {
        let (mut c, run, seen) = morphing(true);
        c.activity();
        assert_eq!(c.interrupt(), [Effect::Cancel, Effect::Armed]);
        assert_eq!((seen.borrow().dispose, c.returned(run)), (1, vec![]));
        assert_eq!(c.state(), State::Armed);
    }

    #[test]
    fn stops_after_the_failure_limit() {
        let mut c = Controller::<Fake>::default();
        for _ in 0..MAX_FAILURES {
            let run = prepping(&mut c);
            assert_eq!(c.prepared(run, None, PREP_AT_MS), [Effect::Declined, Effect::Armed]);
        }
        assert_eq!(c.begin(true), [Effect::Armed]);
    }

    #[test]
    fn a_show_that_fails_counts() {
        let mut c = Controller::default();
        for _ in 0..MAX_FAILURES {
            let run = prepping(&mut c);
            let (t, seen) = fake(true, false);
            assert_eq!(c.prepared(run, Some(t), START_AT_MS), [Effect::Declined, Effect::Armed]);
            assert_eq!(seen.borrow().dispose, 1);
        }
        assert_eq!(c.begin(true), [Effect::Armed]);
    }
}
