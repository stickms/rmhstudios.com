//! A game that does nothing by itself: its owner says how far it is and what its HUD shows. For tests, and for a look
//! at the shell where there are no files of the game.

use std::cell::RefCell;
use std::rc::Rc;

use source_play::{
    Client, ClientError, ClientEvent, HudCommand, HudState, Input, LoadStage, Phase, Progress, Settings, Stats,
};
use tf2_client::quality::Tier;

pub struct State {
    pub phase: Phase,
    pub progress: Progress,
    pub error: Option<ClientError>,
    pub hud: HudState,
    /// For the page to hear in the next frame.
    pub events: Vec<ClientEvent>,
    /// What the page asked for.
    pub commands: Vec<HudCommand>,
    pub locks: Vec<bool>,
    pub settings: Option<Settings>,
    pub stopped: bool,
    pub input: Input,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::Loading,
            progress: Progress::new(&[LoadStage::Connect]),
            error: None,
            hud: HudState::default(),
            events: Vec::new(),
            commands: Vec::new(),
            locks: Vec::new(),
            settings: None,
            stopped: false,
            input: Input::default(),
        }
    }
}

/// What it shows changes with its frames.
pub struct Still {
    state: Rc<RefCell<State>>,
    phase: Phase,
    progress: Progress,
    error: Option<ClientError>,
    hud: HudState,
    input: Input,
}

impl Still {
    pub fn new(state: Rc<RefCell<State>>) -> Self {
        let mut out = Self {
            phase: Phase::Loading,
            progress: Progress::new(&[]),
            error: None,
            hud: HudState::default(),
            input: Input::default(),
            state,
        };
        out.frame(0.0);
        out
    }
}

impl Client for Still {
    fn start(&mut self) {}
    fn frame(&mut self, _: f64) {
        let mut state = self.state.borrow_mut();
        self.phase = state.phase;
        self.progress = state.progress.clone();
        self.error = state.error.clone();
        self.hud = state.hud.clone();
        state.input = self.input.clone();
        (self.input.look_yaw, self.input.look_pitch) = (0.0, 0.0);
    }
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, _: &kit::browser::Canvas) {}
    fn sharpness(&self) -> f64 {
        1.0
    }
    fn phase(&self) -> Phase {
        self.phase
    }
    fn progress(&self) -> &Progress {
        &self.progress
    }
    fn error(&self) -> Option<&ClientError> {
        self.error.as_ref()
    }
    fn hud(&self) -> &HudState {
        &self.hud
    }
    fn events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.state.borrow_mut().events)
    }
    fn command(&mut self, command: HudCommand) {
        self.state.borrow_mut().commands.push(command);
    }
    fn input(&mut self) -> &mut Input {
        &mut self.input
    }
    fn lock_pointer(&mut self, lock: bool) {
        self.state.borrow_mut().locks.push(lock);
    }
    fn settings_changed(&mut self, settings: Settings) {
        self.state.borrow_mut().settings = Some(settings);
    }
    fn stats(&self) -> Stats {
        Stats {
            fps: 0.0,
            frame_ms: 0.0,
            resolution_scale: 1.0,
            tier: Tier::Low,
            draws: 0,
            triangles: 0,
            entities: 0,
            ping_ms: None,
            phases: Vec::new(),
        }
    }
    fn stop(&mut self) {
        self.state.borrow_mut().stopped = true;
    }
}
