//! What every client has: the player's hands, the clock, and how well the picture is drawn (`RenderCore` and
//! `InputCore` of `client/game-client.ts`).

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use tf2_client::Game;
use tf2_client::input::{Action, Input, Keyboard, Pad, Pads, Source};
use tf2_client::quality::{Device, Governor, Plan};
use tf2_client::settings::Settings;
use tf2_net::load::Meter;

use crate::client::{ClientEvent, Stats};
use crate::clock::{Clock, FrameInfo};

/// What the page's listeners write between two frames.
pub struct Seat {
    pub game: Game,
    pub input: Input,
    pub keyboard: Keyboard,
    pub settings: Settings,
    pub events: Vec<ClientEvent>,
    /// The mouse is the game's.
    pub locked: bool,
    /// The page was hidden since the last frame.
    pub hidden: bool,
    pads: Pads,
}

impl Seat {
    pub fn asked(&mut self, actions: Vec<Action>) {
        self.events.extend(actions.into_iter().map(ClientEvent::Asked));
    }
}

pub struct Runtime {
    pub seat: Rc<RefCell<Seat>>,
    pub clock: Clock,
    pub meter: Meter,
    pub plan: Plan,
    governor: Governor,
    pixel_ratio: f64,
}

impl Runtime {
    pub fn new(game: Game, settings: Settings, device: &Device) -> Self {
        let plan = device.plan(settings.quality, Some(&settings.video));
        Self {
            seat: Rc::new(RefCell::new(Seat {
                game,
                input: Input::default(),
                keyboard: Keyboard::default(),
                settings,
                events: Vec::new(),
                locked: false,
                hidden: false,
                pads: Pads::default(),
            })),
            clock: Clock::default(),
            meter: Meter::default(),
            plan,
            governor: Governor::new(plan),
            pixel_ratio: device.pixel_ratio,
        }
    }

    /// Begins a frame: its time, the pads, and what was asked for once. None: it is not time yet.
    pub fn frame(&mut self, now: f64, pads: &[Option<Pad>]) -> Option<(FrameInfo, Vec<Action>)> {
        let mut seat = self.seat.borrow_mut();
        if std::mem::take(&mut seat.hidden) {
            self.clock.pause();
        }
        let frame = self.clock.frame(now)?;
        self.governor.sample(frame.raw_ms);
        self.meter.frame(frame.raw_ms);
        let Seat { game, input, settings, pads: seen, events, .. } = &mut *seat;
        // The keyboard's were told as they were pressed; a pad's and a finger's are told here.
        let told = input.impulses();
        seen.poll(input, pads, frame.dt, *game, &settings.gamepad);
        let of_pads = input.impulses();
        events.extend(of_pads.iter().copied().map(ClientEvent::Asked));
        Some((frame, told.into_iter().chain(of_pads).collect()))
    }

    pub fn input(&self) -> RefMut<'_, Input> {
        RefMut::map(self.seat.borrow_mut(), |seat| &mut seat.input)
    }

    pub fn sharpness(&self) -> f64 {
        self.plan.pixel_ratio(self.pixel_ratio, self.governor.scale)
    }

    /// `samples` counts from the first picture on.
    pub fn quality(&self) -> gl::Quality {
        gl::Quality {
            scale: self.sharpness() as f32 as _,
            samples: if self.plan.antialias { 4 } else { 0 },
            shadows: false,
            shadow_size: 0,
            post: false,
            density: 1.0,
        }
    }

    pub fn events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.seat.borrow_mut().events)
    }

    pub fn tell(&mut self, event: ClientEvent) {
        self.seat.borrow_mut().events.push(event);
    }

    /// Nothing is held any more: a menu has opened, or the game is over.
    pub fn let_go(&mut self) {
        self.input().release(Source::Key);
    }

    pub fn stats(&self) -> Stats {
        Stats {
            fps: self.meter.fps,
            frame_ms: self.meter.frame_ms,
            resolution_scale: self.governor.scale,
            tier: self.plan.tier,
            draws: 0,
            triangles: 0,
            entities: 0,
            ping_ms: None,
            phases: self.meter.phases.clone(),
        }
    }
}
