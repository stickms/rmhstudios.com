//! A run in the browser (`ui/screens/GameScreen.tsx`, and the run's end in `app/routes/altair/index.tsx`): the fixed
//! steps, what each step has to say, and what is paid, saved and sent when it is over.

use kit::data::Text;
use kit::{Answer, Cx, Key, use_t};

use super::session::{self, Claim, Encoded, FinishBody, Pending, Score, StartBody};
use super::sfx::Sfx;
use super::store::Seen;
use super::{Altair, C, Msg, Screen, navigate, web};
#[cfg(target_arch = "wasm32")]
use crate::engine::camera::update_camera;
use crate::engine::data;
use crate::engine::interpolation::RenderInterpolator;
use crate::engine::loadout::{final_coins_for, loadout_from_upgrades};
use crate::engine::rng::Rng;
use crate::engine::solo_log::SoloLoadout;
use crate::engine::solo_run::{FIXED_DT, SoloHook, SoloRun, SoloSetup};
use crate::engine::store::{CoinSource, GamePhase};
use crate::engine::types::InputState;
use crate::render;

/// A longer frame is cut to this, so that a stall is not made up for in a burst.
const MAX_DELTA: f64 = 1.0 / 15.0;

pub struct Play {
    pub class_id: Text,
    setup: SoloSetup,
    /// None while the pictures are on their way.
    pub run: Option<Box<SoloRun>>,
    pub loaded: (usize, usize),
    /// The id of a run the server issued, until it is handed in.
    server_run: Option<String>,
    interpolator: RenderInterpolator,
    /// The camera's shake, which only a browser draws.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    cosmetic: Rng,
    accumulator: f64,
    last: Option<f64>,
    /// Seconds the drawn camera has still to move by.
    camera_time: f64,
    /// The thumbstick: held, and where it points.
    pub holding: bool,
    pub stick: (f64, f64),
    /// The slot whose words are shown, whether it was tapped, and where the finger was.
    pub tip: Option<(usize, bool)>,
    pub tip_at: f64,
    finalized: bool,
    scored: bool,
    lost: bool,
}

impl Play {
    pub fn moving(&self) -> bool {
        self.run.as_ref().is_none_or(|run| run.store.phase == GamePhase::Playing)
    }

    /// The canvas follows the window and the zoom setting, and so does the terrain the run keeps.
    fn fit(&mut self, zoom: f64) {
        let Some(run) = &mut self.run else { return };
        let (w, h) = render::window_size();
        let (w, h) = render::view_size(w, h, zoom);
        run.world.camera.width = w;
        run.world.camera.height = h;
        run.set_viewport(w, h);
    }
}

impl Altair {
    pub(super) fn phase(&self) -> Option<GamePhase> {
        if self.screen != Screen::Run {
            return None;
        }
        Some(self.play.as_ref()?.run.as_ref()?.store.phase)
    }

    /// `handleClassSelect`: the server issues the seed and the loadout where it can; without it the run is played and
    /// saved on this device.
    pub(super) fn begin(&mut self, class_id: &str, cx: &mut Cx<Msg>) {
        let Some(class) = data::class(class_id) else { return };
        if self.starting.is_some() {
            return;
        }
        let double_time = self.settings.double_time() && self.meta.double_time_unlocked();
        if !self.signed_in {
            return self.start(class.id, double_time, None, cx);
        }
        self.start_count += 1;
        self.starting = Some((self.start_count, class.id.0, double_time));
        let heat = self.settings.heat();
        let body = StartBody { class_id: &class.id, double_time, heat: (heat > 0.0).then_some(heat) };
        let count = self.start_count;
        cx.send("POST", session::START, Some(&body), move |answer| Msg::Issued(count, answer));
        cx.later(session::START_MS, Msg::IssueLate(count));
    }

    pub(super) fn issued(&mut self, count: u32, answer: Option<Answer>, cx: &mut Cx<Msg>) {
        let Some((_, class_id, double_time)) = self.starting.filter(|starting| starting.0 == count) else { return };
        self.starting = None;
        let started = answer.filter(Answer::ok).and_then(|answer| session::started(&answer.text, double_time));
        let Some(class) = data::class(class_id) else { return };
        let double_time = started.as_ref().map_or(double_time, |run| run.double_time);
        self.start(class.id, double_time, started.map(|run| (run.run_id, run.seed, run.loadout)), cx);
    }

    fn start(
        &mut self,
        class_id: Text,
        double_time: bool,
        issued: Option<(String, u32, SoloLoadout)>,
        cx: &mut Cx<Msg>,
    ) {
        let (server_run, seed, loadout) = match issued {
            Some((id, seed, loadout)) => (Some(id), seed, loadout),
            None => {
                let seed = (cx.random() * 4_294_967_296.0) as u32;
                (None, seed, loadout_from_upgrades(&self.meta.upgrades()))
            }
        };
        self.meta.count_run();
        self.keep_meta(cx);
        self.scene.reset();
        self.screen = Screen::Run;
        self.play = Some(Play {
            class_id,
            setup: SoloSetup { seed, class_id, double_time, loadout },
            run: None,
            loaded: (0, 0),
            server_run,
            interpolator: RenderInterpolator::default(),
            cosmetic: Rng::new(seed ^ 0x5eed),
            accumulator: 0.0,
            last: None,
            camera_time: 0.0,
            holding: false,
            stick: (0.0, 0.0),
            tip: None,
            tip_at: 0.0,
            finalized: false,
            scored: false,
            lost: false,
        });
        self.load();
    }

    /// Makes the run once the pictures are in.
    fn load(&mut self) {
        let zoom = self.settings.zoom();
        let Some(play) = self.play.as_mut().filter(|play| play.run.is_none()) else { return };
        play.loaded = render::loading();
        if play.loaded.0 < play.loaded.1 {
            return;
        }
        let (w, h) = render::window_size();
        let (w, h) = render::view_size(w, h, zoom);
        play.run = Some(Box::new(SoloRun::new(play.setup.clone(), w, h)));
        play.fit(zoom);
    }

    /// One frame of the run.
    pub(super) fn step(&mut self, cx: &mut Cx<Msg>) {
        if self.play.as_ref().is_some_and(|play| play.run.is_none()) {
            self.load();
            return;
        }
        let zoom = self.settings.zoom();
        let lost = self.scene.lost();
        let right = self.settings.joystick_right();
        let Some(play) = &mut self.play else { return };
        play.fit(zoom);
        // The thumbstick follows the finger while it is down.
        if play.holding
            && let (true, Some((x, y))) = (cx.hands.down, cx.hands.at)
        {
            let (mid_x, mid_y, half) = web::stick_centre(right, render::window_size());
            let (dx, dy) = ((x - mid_x) / half, (y - mid_y) / half);
            let length = dx.hypot(dy);
            let capped = length.min(1.0);
            play.stick = if length > 0.0 { (dx / length * capped, dy / length * capped) } else { (0.0, 0.0) };
        }
        let delta = play.last.map_or(FIXED_DT, |last| (cx.now - last) / 1000.0);
        let delta = if delta <= 0.0 { FIXED_DT } else { delta.min(MAX_DELTA) };
        play.last = Some(cx.now);
        let Some(run) = &mut play.run else { return };
        if lost && !play.lost {
            play.lost = true;
            run.store.pause();
            let words = use_t(C).s("webgl-context-lost", "WebGL context lost! Please reload the page.");
            return self.toast(words, "error", cx);
        }
        if run.store.phase != GamePhase::Playing {
            play.accumulator = 0.0;
            play.last = None;
            return;
        }
        let mut live = InputState::default();
        // The stick rests inside a tenth of its travel.
        if play.stick.0.hypot(play.stick.1) > 0.1 {
            (live.dx, live.dy) = play.stick;
        }
        for code in &cx.hands.keys {
            let key = match code.as_str() {
                "KeyW" => "w",
                "KeyA" => "a",
                "KeyS" => "s",
                "KeyD" => "d",
                "ArrowUp" => "arrowup",
                "ArrowDown" => "arrowdown",
                "ArrowLeft" => "arrowleft",
                "ArrowRight" => "arrowright",
                _ => continue,
            };
            live.keys.push(key.into());
        }
        play.accumulator += delta;
        play.camera_time += delta;
        // Half a millisecond of grace: a frame of 16.67 ms is one step, not none and then two.
        while play.accumulator >= FIXED_DT - 1e-9 {
            play.interpolator.capture(&run.world);
            // A level-up or the end must not bank time for a burst later.
            if !run.step(Some(&live)) {
                play.accumulator = 0.0;
                break;
            }
            play.accumulator -= FIXED_DT;
        }
        if run.ended.is_none() {
            run.store.hp = run.world.player.hp;
            run.store.max_hp = run.world.player.max_hp;
            run.store.time_survived = run.world.time;
        }
        self.hear(cx);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn draw_run(&mut self, on: &kit::browser::Canvas) {
        let zoom = self.settings.zoom();
        let Some(play) = &mut self.play else { return };
        play.fit(zoom);
        let Some(run) = &mut play.run else { return };
        let blend = run.store.phase == GamePhase::Playing;
        if blend {
            play.interpolator.apply(&mut run.world, (play.accumulator / FIXED_DT).clamp(0.0, 1.0));
        }
        let delta = std::mem::take(&mut play.camera_time);
        update_camera(&mut run.world.camera, &run.world.player, delta, &mut play.cosmetic);
        self.scene.draw_game(on, &run.world, &run.tile_gen, &[]);
        if blend {
            play.interpolator.restore(&mut run.world);
        }
    }

    /// What the last steps and picks had to say (`SoloHooks`): sounds, notes and the bestiary.
    fn hear(&mut self, cx: &mut Cx<Msg>) {
        let Some(run) = self.play.as_mut().and_then(|play| play.run.as_mut()) else { return };
        let hooks = run.drain_hooks();
        if hooks.is_empty() {
            return;
        }
        let t = use_t(C);
        let mut seen: Vec<(Text, Seen)> = Vec::new();
        for hook in hooks {
            match hook {
                SoloHook::PlayerHit => self.sfx(Sfx::Hit, 1.0, cx),
                SoloHook::Heal => self.sfx(Sfx::Heal, 1.0, cx),
                SoloHook::Xp(amount) => self.sfx(Sfx::Xp, (0.7 + amount / 20.0).min(1.5), cx),
                SoloHook::LevelUp => self.sfx(Sfx::LevelUp, 1.0, cx),
                SoloHook::Coin(amount) => self.sfx(Sfx::Coin, (0.7 + amount / 8.0).min(1.5), cx),
                SoloHook::Kill(id) => {
                    self.sfx(Sfx::Kill, 1.0, cx);
                    seen.push((id, Seen::Kill));
                }
                SoloHook::EnemySpawn(id) => seen.push((id, Seen::Encounter)),
                SoloHook::BossSpawn(id) => {
                    self.sfx(Sfx::BossSpawn, 1.0, cx);
                    let title = data::boss(&id).map_or("BOSS", |boss| boss.title.0);
                    let words = t.with("boss-approaches", "{{title}} APPROACHES!", &[("title", &title)]);
                    self.toast(words, "warning", cx);
                }
                SoloHook::BossKill(id) => {
                    self.sfx(Sfx::BossKill, 1.0, cx);
                    let name = data::boss(&id).map_or("Boss", |boss| boss.name.0);
                    let words = t.with("boss-defeated", "{{name}} defeated!", &[("name", &name)]);
                    self.toast(words, "success", cx);
                }
                SoloHook::WeaponDisable(seconds) => {
                    self.sfx(Sfx::WeaponDisabled, 1.0, cx);
                    let tenths = (seconds * 10.0).round() as i64;
                    let duration = format!("{}.{}", tenths / 10, tenths % 10);
                    let english = "Weapons disabled for {{duration}}s!";
                    self.toast(t.with("weapons-disabled", english, &[("duration", &duration)]), "error", cx);
                }
                SoloHook::Revive => {
                    self.toast(t.s("revived", "Revived!"), "success", cx);
                    self.sfx(Sfx::Revive, 1.0, cx);
                }
                SoloHook::Death(by) => seen.extend(by.map(|id| (id, Seen::KilledBy))),
                SoloHook::Picked => self.sfx(Sfx::Pick, 1.0, cx),
                SoloHook::Rerolled => self.sfx(Sfx::Reroll, 1.0, cx),
                SoloHook::Evolved => self.toast(t.s("weapon-evolved", "Weapon evolved!"), "success", cx),
            }
        }
        if !seen.is_empty() {
            self.meta.see(seen.iter().map(|(id, what)| (id.0, *what)));
            self.keep_meta(cx);
        }
    }

    pub(super) fn pick(&mut self, at: usize, cx: &mut Cx<Msg>) {
        if let Some(run) = self.play.as_mut().and_then(|play| play.run.as_mut()) {
            run.pick(at);
        }
        self.hear(cx);
    }

    pub(super) fn banish(&mut self, at: usize, cx: &mut Cx<Msg>) {
        if let Some(run) = self.play.as_mut().and_then(|play| play.run.as_mut()) {
            run.banish(at);
        }
        self.hear(cx);
    }

    pub(super) fn reroll(&mut self, cx: &mut Cx<Msg>) {
        if let Some(run) = self.play.as_mut().and_then(|play| play.run.as_mut()) {
            run.reroll();
        }
        self.hear(cx);
    }

    pub(super) fn toggle_pause(&mut self, cx: &mut Cx<Msg>) {
        let Some(play) = &mut self.play else { return };
        let Some(run) = &mut play.run else { return };
        let before = run.store.phase;
        run.store.toggle_pause();
        (play.holding, play.stick, play.last) = (false, (0.0, 0.0), None);
        match (before, run.store.phase) {
            (GamePhase::Playing, GamePhase::Paused) => self.sfx(Sfx::Pause, 1.0, cx),
            (GamePhase::Paused, GamePhase::Playing) => self.sfx(Sfx::Resume, 1.0, cx),
            _ => {}
        }
    }

    /// Another tab, a phone call: the run waits, and nothing stays held.
    pub(super) fn hidden(&mut self) {
        let Some(play) = &mut self.play else { return };
        (play.holding, play.stick, play.last) = (false, (0.0, 0.0), None);
        if let Some(run) = &mut play.run
            && run.store.phase == GamePhase::Playing
        {
            run.store.toggle_pause();
        }
    }

    pub(super) fn stick(&mut self, held: bool) {
        if let Some(play) = &mut self.play {
            (play.holding, play.stick) = (held, (0.0, 0.0));
        }
    }

    pub(super) fn tip(&mut self, slot: Option<usize>, tapped: bool) {
        let at = self.pointer.map_or(0.0, |at| at.0);
        let Some(play) = &mut self.play else { return };
        play.tip = match (slot, play.tip) {
            (None, _) => None,
            // A second tap puts it away.
            (Some(slot), Some((had, true))) if tapped && had == slot => None,
            (Some(slot), Some((had, was))) if !tapped && had == slot => Some((slot, was)),
            (Some(slot), _) => Some((slot, tapped)),
        };
        play.tip_at = at;
    }

    pub(super) fn run_key(&self, key: &Key) -> Option<Msg> {
        let run = self.play.as_ref()?.run.as_ref()?;
        let phase = run.store.phase;
        let live = matches!(phase, GamePhase::Playing | GamePhase::Paused | GamePhase::Upgrading);
        if live && key.key.to_lowercase() == self.settings.bind("pause").to_lowercase() {
            return (!key.repeat).then_some(Msg::Pause);
        }
        match phase {
            GamePhase::Paused => navigate(key, self.focus, 3, 0, false),
            GamePhase::Upgrading => navigate(key, self.focus, run.store.upgrade_choices.len(), 1, true),
            GamePhase::Dead | GamePhase::Victory => navigate(key, self.focus, 3, 0, false),
            _ => None,
        }
    }

    /// What the run pays: the same function the server pays by.
    pub(super) fn payout(&self) -> f64 {
        let Some(run) = self.play.as_ref().and_then(|play| play.run.as_ref()) else { return 0.0 };
        let s = &run.store;
        final_coins_for(s.coins, self.meta.level("meta_greed"), s.double_time, s.heat)
    }

    /// The game over screen is up.
    pub(super) fn ended(&mut self, sound: Sfx, cx: &mut Cx<Msg>) {
        self.sfx(sound, 1.0, cx);
        self.submit_score(cx);
    }

    fn score(&self) -> Score {
        let gold = self.payout();
        let store = self.play.as_ref().and_then(|play| play.run.as_ref()).map(|run| &run.store);
        Score {
            time_survived: store.map_or(0.0, |s| s.time_survived),
            kills: store.map_or(0.0, |s| s.kills),
            total_xp: store.map_or(0.0, |s| s.xp),
            gold,
        }
    }

    /// A run the server issued is scored from its replay, never from these numbers.
    fn submit_score(&mut self, cx: &mut Cx<Msg>) {
        let score = self.score();
        let Some(play) = &mut self.play else { return };
        if play.scored || play.server_run.is_some() || play.run.is_none() {
            return;
        }
        play.scored = true;
        cx.send("POST", session::SCORE, Some(&score), |_| Msg::Scored);
    }

    /// `handleGameEnd`, once a run: on leaving the game over screen, on quitting, and as the page is left.
    pub(super) fn finalize(&mut self, keepalive: bool, cx: &mut Cx<Msg>) {
        let coins = self.payout();
        let score = self.score();
        let Some(play) = &mut self.play else { return };
        let Some(run) = &play.run else { return };
        if play.finalized {
            return;
        }
        play.finalized = true;
        let store = &run.store;
        let cleared = (store.phase == GamePhase::Victory).then(|| data::class(&play.class_id)).flatten();
        let cleared = cleared.map(|class| class.id.0);
        let (time, kills) = (store.time_survived, store.kills);
        let bosses: Vec<&str> = store.bosses_defeated_this_run.iter().map(|boss| boss.0).collect();
        if cleared.is_some() {
            self.meta.unlock_double_time();
        }
        self.meta.run_stats(time, kills, &bosses);
        self.meta.check_unlocks();

        if let Some(run_id) = play.server_run.take() {
            // Verified by the server: the log is handed in, and the coins and the boards come from its replay.
            let result = run.result();
            let log = kit::json::write(&run.to_log(None)).unwrap_or_default();
            let claim = Claim {
                victory: cleared.is_some(),
                kills: result.kills,
                level: result.level,
                final_coins: result.final_coins,
            };
            self.pending.push(Pending {
                run_id: run_id.clone(),
                log,
                claim,
                score,
                cleared,
                until: 0.0,
                delay: 1_500.0,
            });
            self.store_meta(cx);
            self.send_meta(keepalive, cx);
            self.submit(&run_id, keepalive, cx);
            return;
        }
        let bonus = self.first_clear(cleared);
        self.meta.add_coins(coins + bonus);
        self.submit_score(cx);
        self.store_meta(cx);
        self.send_meta(keepalive, cx);
    }

    /// The flat bonus for a class's first full clear, paid into this run's coins too.
    fn first_clear(&mut self, class: Option<&str>) -> f64 {
        let Some(class) = class else { return 0.0 };
        let bonus = self.meta.first_clear(class);
        if bonus > 0.0
            && let Some(run) = self.play.as_mut().and_then(|play| play.run.as_mut())
            && run.store.phase == GamePhase::Victory
        {
            run.store.add_coins(bonus, CoinSource::FirstClearBonus);
        }
        bonus
    }

    fn submit(&mut self, run_id: &str, keepalive: bool, cx: &mut Cx<Msg>) {
        let Some(pending) = self.pending.iter().find(|p| p.run_id == run_id) else { return };
        if keepalive {
            // Compressing waits, and a page being left does not.
            if pending.log.len() <= session::KEEPALIVE_MOST {
                let log = pending.log.clone();
                self.hand_in(run_id, "json", &log, cx);
            } else {
                self.fall_back(run_id, cx);
            }
            return;
        }
        let id = run_id.to_owned();
        cx.gzip(pending.log.clone(), move |data| Msg::Packed(id, data));
    }

    pub(super) fn packed(&mut self, run_id: &str, data: Option<String>, cx: &mut Cx<Msg>) {
        let Some(pending) = self.pending.iter().find(|p| p.run_id == run_id) else { return };
        let (enc, data) = match data {
            Some(data) => ("gzip-b64", data),
            None => ("json", pending.log.clone()),
        };
        if data.len() <= session::LOG_MOST {
            self.hand_in(run_id, enc, &data, cx);
        } else {
            self.fall_back(run_id, cx);
        }
    }

    fn hand_in(&mut self, run_id: &str, enc: &'static str, data: &str, cx: &mut Cx<Msg>) {
        let Some(pending) = self.pending.iter().find(|p| p.run_id == run_id) else { return };
        let body = FinishBody { run_id, log: Encoded { enc, data }, claim: &pending.claim };
        let id = run_id.to_owned();
        cx.send("POST", session::FINISH, Some(&body), move |answer| Msg::Handed(id, answer));
    }

    pub(super) fn handed(&mut self, run_id: &str, answer: Answer, cx: &mut Cx<Msg>) {
        let status = answer.found::<session::Status>().and_then(|body| body.status).unwrap_or_default();
        match status.as_str() {
            "queued" | "inline" => {
                let Some(pending) = self.pending.iter_mut().find(|p| p.run_id == run_id) else { return };
                pending.until = cx.now + session::VERDICT_MS;
                cx.later(pending.delay, Msg::Poll(run_id.to_owned()));
            }
            "duplicate" => self.pending.retain(|p| p.run_id != run_id),
            _ => self.fall_back(run_id, cx),
        }
    }

    pub(super) fn poll(&mut self, run_id: &str, cx: &mut Cx<Msg>) {
        let Some(pending) = self.pending.iter_mut().find(|p| p.run_id == run_id) else { return };
        pending.delay = (pending.delay * 1.4).min(8_000.0);
        let id = run_id.to_owned();
        // The server's ids are letters and digits.
        cx.get(&[session::STATUS, "?runId=", run_id].concat(), move |answer| Msg::Verdict(id, answer));
    }

    pub(super) fn verdict(&mut self, run_id: &str, answer: Answer, cx: &mut Cx<Msg>) {
        let status = answer.found::<session::Status>().and_then(|body| body.status).unwrap_or_default();
        let Some(pending) = self.pending.iter().find(|p| p.run_id == run_id) else { return };
        match status.as_str() {
            "verified" => {
                cx.get(web::META_PATH, Msg::MetaLoaded);
                self.pending.retain(|p| p.run_id != run_id);
            }
            "rejected" => self.pending.retain(|p| p.run_id != run_id),
            "unverified" => self.fall_back(run_id, cx),
            _ if cx.now < pending.until => cx.later(pending.delay, Msg::Poll(run_id.to_owned())),
            _ => self.pending.retain(|p| p.run_id != run_id),
        }
    }

    /// The server could not take or check it: the capped payout of an unverified run, once.
    fn fall_back(&mut self, run_id: &str, cx: &mut Cx<Msg>) {
        let Some(at) = self.pending.iter().position(|p| p.run_id == run_id) else { return };
        let pending = self.pending.remove(at);
        self.fallback_run = Some(pending.run_id);
        let bonus = self.first_clear(pending.cleared);
        self.meta.add_coins(pending.score.gold + bonus);
        cx.send("POST", session::SCORE, Some(&pending.score), |_| Msg::Scored);
        self.store_meta(cx);
        self.send_meta(false, cx);
    }
}
