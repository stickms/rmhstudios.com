//! The shell around a game that does what the test says.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kit::cx::{Finger, Live, Touch};
use kit::headless::Stage;
use kit::{Cx, Game, Html, Start};
use serde::{Deserialize, Serialize};
use source_play::{Action, ClientError, ClientEvent, HudCommand, HudState, Phase, Trouble};
use source_shell::still::{State, Still};
use source_shell::{Around, Msg as Shells, Shell, options, say};
use tf2_client::hud::state::{Caption, Direction, Hl2, Pickup};
use tf2_client::input::Source;
use tf2_client::menus::options::Tab;

thread_local! {
    static STATE: RefCell<Rc<RefCell<State>>> = RefCell::default();
    static MADE: Cell<u32> = const { Cell::new(0) };
}

struct Page {
    shell: Shell,
}

#[derive(Serialize, Deserialize)]
enum Msg {
    Shell(Shells),
    Go,
}
impl From<Shells> for Msg {
    fn from(msg: Shells) -> Self {
        Self::Shell(msg)
    }
}

impl Game for Page {
    const ID: &'static str = "frame";
    const NAME: &'static str = "Frame";
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let shell = Shell::new(tf2_client::Game::Hl2, start);
        shell.open(cx);
        Self { shell }
    }
    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Shell(msg) => self.shell.update(msg, cx),
            Msg::Go => {
                let make = Box::new(|_: &_| {
                    MADE.set(MADE.get() + 1);
                    Box::new(Still::new(STATE.with_borrow(Rc::clone))) as Box<_>
                });
                self.shell.play("A map", make, cx);
            }
        }
    }
    fn moving(&self) -> bool {
        self.shell.playing()
    }
    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.shell.frame(cx);
    }
    fn view(&self) -> Html {
        self.shell.view(Around::default(), say::<Msg>)
    }
}

fn state() -> Rc<RefCell<State>> {
    STATE.with_borrow(Rc::clone)
}
fn begun(kept: &[(&str, &str)]) -> Stage<Page> {
    let mut stage = Stage::new(Start::with(None, kept));
    stage.send(Msg::Go);
    stage
}
fn running() -> Stage<Page> {
    let mut stage = begun(&[]);
    {
        let state = state();
        let mut state = state.borrow_mut();
        state.phase = Phase::Running;
        state.hud = HudState {
            game: tf2_client::Game::Hl2,
            hl2: Some(Hl2 { clip: -1.0, alt_ammo: -1.0, ..Hl2::default() }),
            ..HudState::default()
        };
    }
    stage.frame();
    stage
}
fn press(stage: &mut Stage<Page>, msg: Shells) {
    stage.press(&Msg::Shell(msg));
}

#[test]
fn it_loads_and_can_be_left() {
    let mut stage = begun(&[]);
    assert!(stage.html.contains("A map") && stage.html.contains("Textures") && !stage.html.contains("Connecting"));
    press(&mut stage, Shells::Leave);
    assert!(state().borrow().stopped && stage.html.is_empty());
}

#[test]
fn an_error_can_be_tried_again() {
    let mut stage = begun(&[]);
    let error = |retryable| ClientError { code: Trouble::Network, detail: "maps: 502".into(), retryable };
    state().borrow_mut().phase = Phase::Error;
    state().borrow_mut().error = Some(error(false));
    stage.frame();
    assert!(stage.html.contains("The game stopped") && !stage.html.contains("Try again"));
    state().borrow_mut().error = Some(error(true));
    stage.frame();
    press(&mut stage, Shells::Retry);
    assert_eq!(MADE.get(), 2);
    state().borrow_mut().phase = Phase::Ended;
    stage.frame();
    assert!(stage.html.contains("End of the demo"));
}

#[test]
fn the_menu_pauses_and_escape_twice_is_once() {
    let mut stage = running();
    assert!(stage.html.contains("Click to play"));
    press(&mut stage, Shells::Play);
    state().borrow_mut().events = vec![ClientEvent::Lock(true)];
    stage.frame();
    assert!(!stage.html.contains("Click to play"));

    state().borrow_mut().events = vec![ClientEvent::Lock(false), ClientEvent::Asked(Action::Menu)];
    stage.frame();
    assert!(stage.html.contains("Paused") && state().borrow().input.suspended);
    assert_eq!(state().borrow().commands, [HudCommand::Pause(true)]);

    // As the dialog's own `data-escape` says it, and the game's key once more.
    let close = say::<Msg>(Shells::Resume);
    stage.device(Live::Event("msg".into(), close));
    stage.wait(1.0);
    state().borrow_mut().events = vec![ClientEvent::Asked(Action::Menu)];
    stage.wait(16.0);
    stage.frame();
    assert!(!stage.html.contains("Paused") && !state().borrow().input.suspended);
    assert_eq!(state().borrow().commands, [HudCommand::Pause(true), HudCommand::Pause(false)]);
    assert_eq!(state().borrow().locks, [true, true]);
    stage.wait(1000.0);
    state().borrow_mut().events = vec![ClientEvent::Asked(Action::Menu)];
    stage.frame();
    assert!(stage.html.contains("Paused"));
    press(&mut stage, Shells::Leave);
    assert!(!stage.game.shell.playing());
}

#[test]
fn options_are_kept_and_reach_the_game() {
    let mut stage = running();
    stage.send(Msg::Shell(Shells::Away));
    press(&mut stage, Shells::Settings(true));
    let options = |msg| Shells::Options(msg);
    press(&mut stage, options(options::Msg::Bind(Action::Jump, "a:jump".into())));
    assert!(stage.html.contains("Press a key…"));
    stage.send(Msg::Shell(options(options::Msg::Key(Some("KeyW".into())))));
    assert!(stage.html.contains("W now does Jump; it no longer does Move forward."), "{}", stage.html);
    press(&mut stage, options(options::Msg::Bind(Action::Jump, "a:jump".into())));
    stage.send(Msg::Shell(options(options::Msg::Key(Some("Backquote".into())))));
    assert!(stage.html.contains("is reserved"));

    for tab in [Tab::Mouse, Tab::Audio, Tab::Video, Tab::Voice, Tab::Multiplayer, Tab::Controller, Tab::Touch] {
        press(&mut stage, options(options::Msg::Tab(tab)));
        assert!(!stage.html.contains("aria-label=\"\""), "a control of {} has no name", tab.word());
    }
    press(&mut stage, options(options::Msg::Tab(Tab::Video)));
    press(&mut stage, options(options::Msg::Open("mat_quality".into())));
    press(&mut stage, options(options::Msg::Set("mat_quality".into(), "1".into())));
    press(&mut stage, options(options::Msg::More(Tab::Video)));
    stage.send(Msg::Shell(options(options::Msg::Set("fov_desired".into(), "90".into()))));
    stage.send(Msg::Shell(options(options::Msg::On("cl_showfps".into(), true))));
    assert!(stage.html.contains("tf2g-fps"));
    let kept = &stage.stored["rmh:tf2-game:settings:hl2"];
    assert!(kept.contains("\"quality\":\"low\"") && kept.contains("\"fov\":90") && kept.contains("\"showFps\":true"));
    assert_eq!(state().borrow().settings.as_ref().map(|s| s.fov), Some(90.0));
}

#[test]
fn the_suit_is_on_the_screen() {
    let mut stage = running();
    assert!(!stage.html.contains("hl2g-panel"));
    let hl2 = Hl2 {
        has_suit: true,
        health: 73.0,
        armor: 25.0,
        aux: 0.46,
        aux_sprint: true,
        clip: 32.0,
        reserve: 117.0,
        alt_ammo: 2.0,
        pickups: vec![Pickup { id: 1, label: "SMG ammo".into(), amount: 45.0, ..Pickup::default() }],
        damage_directions: vec![Direction { id: 3, angle: 60.0, ..Direction::default() }],
        ..Hl2::default()
    };
    let caption =
        Caption { id: 1, text: "Get over here!".into(), speaker: Some("Barney".into()), ..Caption::default() };
    state().borrow_mut().hud.hl2 = Some(hl2);
    state().borrow_mut().hud.captions = vec![caption];
    stage.frame();
    for one in ["Health 73", "Suit 25", "Aux power", "Sprint", "Ammo 32, reserve 117", "Alt ammo 2", "45 × ", "Barney"]
    {
        assert!(stage.html.contains(one), "{one}: {}", stage.html);
    }
    assert!(stage.html.contains("hl2g-damage") && stage.html.contains("hl2g-crosshair"));
}

#[test]
fn fingers_walk_look_and_shoot() {
    STATE.with_borrow(|state| state.borrow_mut().phase = Phase::Running);
    let mut stage = begun(&[("rmh:tf2-game:settings:hl2", r#"{"touch":{"mode":"on"}}"#)]);
    state().borrow_mut().hud.game = tf2_client::Game::Hl2;
    stage.frame();
    assert!(stage.html.contains("data-touch=\"sprint\"") && stage.html.contains("aria-label=\"Fire\""));
    let touch = |on: &str, id, up| Msg::Shell(Shells::Touch(Touch { on: on.into(), id, up }));
    let finger = |on: &str, id, x, y| Finger { on: on.into(), id, at: (x, y) };

    stage.send(touch("fire", 1, false));
    assert!(
        state().borrow().input.holds(Source::Touch, Action::Attack) && stage.html.contains("data-pressed=\"true\"")
    );
    stage.hands.fingers = vec![finger("fire", 1, 0.0, 0.0), finger("move", 2, 0.0, 100.0)];
    stage.frame();
    stage.hands.fingers = vec![finger("fire", 1, 20.0, 0.0), finger("move", 2, 0.0, 20.0)];
    stage.frame();
    {
        let state = state();
        let input = &state.borrow().input;
        assert_eq!(input.look_yaw, -5.0);
        assert!(input.analog[Source::Touch as usize].y == 1.0 && input.analog[Source::Touch as usize].x == 0.0);
    }
    assert!(stage.html.contains("tf2g-stick-knob"));
    stage.send(touch("fire", 1, true));
    assert!(!state().borrow().input.holds(Source::Touch, Action::Attack));
    // The menu lets go of everything.
    stage.send(touch("menu", 3, false));
    assert!(stage.html.contains("Paused") && !stage.html.contains("tf2g-touch-btn"));
    assert_eq!(state().borrow().input.analog[Source::Touch as usize].y, 0.0);
}
