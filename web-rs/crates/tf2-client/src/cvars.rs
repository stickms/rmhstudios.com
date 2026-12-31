//! The console's variables that are settings, read and written as the console does it: `sensitivity 2.5` typed there and
//! the slider of the options are one thing.

use tf2_hud::js::{parse_float, round, show};

use crate::Game;
use crate::settings::{
    ACCEL_EXPONENT, ANISOTROPY, Crosshair, Level, M_YAW_RANGE, RESOLUTION_SCALE, SENSITIVITY, Settings, Switch,
    VIEWMODEL_FOV, ZOOM_RATIO, fov_range,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Float,
    Int,
    Flag,
    /// One of these words and no other.
    Word(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cvar {
    pub name: &'static str,
    pub kind: Kind,
    /// The least and the most.
    pub range: Option<(f64, f64)>,
}

const DETAIL: Kind = Kind::Word(&["auto", "0", "1", "2"]);
const SWITCH: Kind = Kind::Word(&["auto", "on", "off"]);
const STYLES: Kind = Kind::Word(&[
    "default",
    "crosshair1",
    "crosshair2",
    "crosshair3",
    "crosshair4",
    "crosshair5",
    "crosshair6",
    "crosshair7",
    "cross",
    "cross-dot",
    "dot",
    "circle",
]);

/// Those of a game, in the order the console lists them.
pub fn all(game: Game) -> Vec<Cvar> {
    let float = |name, min, max| Cvar { name, kind: Kind::Float, range: Some((min, max)) };
    let int = |name, min, max| Cvar { name, kind: Kind::Int, range: Some((min, max)) };
    let flag = |name| Cvar { name, kind: Kind::Flag, range: None };
    let word = |name, kind| Cvar { name, kind, range: None };
    let fov = fov_range(game);
    // CS:GO has one for the mouse and one for a stick. Here it is one for both.
    let zoom = if game == Game::Csgo { "zoom_sensitivity_ratio_mouse" } else { "zoom_sensitivity_ratio" };
    let mut out = vec![
        float("sensitivity", SENSITIVITY.min, SENSITIVITY.max),
        float("m_yaw", M_YAW_RANGE.min, M_YAW_RANGE.max),
        // Less than nothing turns it over.
        float("m_pitch", -M_YAW_RANGE.max, M_YAW_RANGE.max),
        flag("m_rawinput"),
        flag("m_filter"),
        int("m_customaccel", 0.0, 3.0),
        float("m_customaccel_exponent", ACCEL_EXPONENT.min, ACCEL_EXPONENT.max),
        float("m_customaccel_scale", 0.0, 1.0),
        float("m_customaccel_max", 0.0, 20.0),
        float(zoom, ZOOM_RATIO.min, ZOOM_RATIO.max),
        int("fov_desired", fov.min, fov.max),
        int("viewmodel_fov", VIEWMODEL_FOV.min, VIEWMODEL_FOV.max),
        float("volume", 0.0, 1.0),
        float("snd_sfxvolume", 0.0, 1.0),
        float("snd_voicevolume", 0.0, 1.0),
        float("snd_musicvolume", 0.0, 1.0),
        int("cl_showfps", 0.0, 1.0),
        int("mat_quality", 0.0, 3.0),
        float("mat_viewportscale", 0.0, RESOLUTION_SCALE.max),
        word("mat_picmip", DETAIL),
        word("r_rootlod", DETAIL),
        word("cl_effects_detail", DETAIL),
        word("mat_antialias", Kind::Word(&["auto", "0", "4"])),
        int("mat_forceaniso", 0.0, 16.0),
        flag("closecaption"),
        flag("crosshair"),
        word("cl_crosshair_style", STYLES),
        int("cl_crosshair_red", 0.0, 255.0),
        int("cl_crosshair_green", 0.0, 255.0),
        int("cl_crosshair_blue", 0.0, 255.0),
        int("cl_crosshair_scale", 16.0, 96.0),
        flag("tf_dingalingaling"),
        flag("hud_combattext"),
        flag("cl_autoreload"),
        flag("hud_fastswitch"),
        flag("hud_reduce_flashing"),
        word("con_enable", SWITCH),
        float("joy_lookspeed", 30.0, 720.0),
        float("joy_deadzone", 0.0, 0.6),
        float("joy_response_curve", 1.0, 4.0),
        flag("joy_inverty"),
        float("touch_sensitivity", 0.02, 2.0),
        float("touch_buttonscale", 0.6, 1.6),
        word("touch_controls", SWITCH),
        flag("touch_haptics"),
    ];
    if game != Game::Tf2 {
        out.retain(|cvar| !matches!(cvar.name, "tf_dingalingaling" | "hud_combattext" | "hud_fastswitch"));
    }
    out
}

pub fn find(game: Game, name: &str) -> Option<Cvar> {
    all(game).into_iter().find(|cvar| cvar.name == name)
}

/// As the engine writes a number: six places and no exponent.
fn number(n: f64) -> String {
    show(if n.fract() == 0.0 { n } else { round(n * 1e6) / 1e6 })
}
/// `atof`: what of a text is a number, or 0.
fn atof(text: &str) -> f64 {
    parse_float(text).unwrap_or(0.0)
}

impl Cvar {
    /// What it holds after `raw` is set (`ConVar::ClampValue`). None when it does not take that.
    pub fn normal(&self, raw: &str) -> Option<String> {
        if let Kind::Word(words) = self.kind {
            return words.contains(&raw).then(|| raw.to_owned());
        }
        let mut n = atof(raw);
        if let Some((min, max)) = self.range {
            n = n.clamp(min, max);
        }
        Some(match self.kind {
            Kind::Flag => u8::from(n != 0.0).to_string(),
            Kind::Int => show(n.trunc()),
            _ => number(n),
        })
    }

    /// As the console shows it.
    pub fn read(&self, game: Game, s: &Settings) -> String {
        let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
        let detail = |level: Level| {
            match level {
                Level::Auto => "auto",
                Level::High => "0",
                Level::Medium => "1",
                Level::Low => "2",
            }
            .to_owned()
        };
        let raw = match self.name {
            "sensitivity" => show(s.sensitivity),
            "m_yaw" => show(s.m_yaw),
            "m_pitch" => number(if s.invert_y { -s.m_pitch } else { s.m_pitch }),
            "m_rawinput" => flag(s.raw_input),
            "m_filter" => flag(s.mouse_filter),
            "m_customaccel" => show(s.mouse_accel),
            "m_customaccel_exponent" => show(s.mouse_accel_exponent),
            "m_customaccel_scale" => show(s.mouse_accel_scale),
            "m_customaccel_max" => show(s.mouse_accel_max),
            "zoom_sensitivity_ratio" | "zoom_sensitivity_ratio_mouse" => show(s.zoom_ratio),
            "fov_desired" => show(s.fov),
            "viewmodel_fov" => show(s.viewmodel_fov),
            "volume" => show(s.volume.master),
            "snd_sfxvolume" => show(s.volume.sfx),
            "snd_voicevolume" => show(s.volume.voice),
            "snd_musicvolume" => show(s.volume.music),
            "cl_showfps" => flag(s.show_fps),
            "mat_quality" => (s.quality as u8).to_string(),
            "mat_viewportscale" => show(s.video.resolution_scale),
            "mat_picmip" => detail(s.video.texture_detail),
            "r_rootlod" => detail(s.video.model_detail),
            "cl_effects_detail" => detail(s.video.effects_detail),
            "mat_antialias" => match s.video.antialias {
                Switch::Auto => "auto",
                Switch::On => "4",
                Switch::Off => "0",
            }
            .to_owned(),
            "mat_forceaniso" => show(s.video.anisotropy),
            "closecaption" => flag(s.captions),
            "crosshair" => flag(s.crosshair.style != Crosshair::None),
            "cl_crosshair_style" => shown_style(game, s).word().to_owned(),
            "cl_crosshair_red" => show(channels(s)[0]),
            "cl_crosshair_green" => show(channels(s)[1]),
            "cl_crosshair_blue" => show(channels(s)[2]),
            "cl_crosshair_scale" => show(round(s.crosshair.scale * 32.0)),
            "tf_dingalingaling" => flag(s.hit_sound),
            "hud_combattext" => flag(s.damage_numbers),
            "cl_autoreload" => flag(s.auto_reload),
            "hud_fastswitch" => flag(s.fast_switch),
            "hud_reduce_flashing" => flag(s.reduced_flashing),
            "con_enable" => s.dev_console.word().to_owned(),
            "joy_lookspeed" => show(s.gamepad.look_speed),
            "joy_deadzone" => show(s.gamepad.deadzone),
            "joy_response_curve" => show(s.gamepad.curve),
            "joy_inverty" => flag(s.gamepad.invert_y),
            "touch_sensitivity" => show(s.touch.look_sensitivity),
            "touch_buttonscale" => show(s.touch.button_scale),
            "touch_controls" => s.touch.mode.word().to_owned(),
            _ => flag(s.touch.haptics),
        };
        self.normal(&raw).unwrap_or(raw)
    }

    /// Sets it as if it were typed in the console. False when it does not take that, or has it already.
    pub fn write(&self, game: Game, s: &mut Settings, raw: &str) -> bool {
        let had = self.read(game, s);
        let Some(text) = self.normal(raw).filter(|text| *text != had) else { return false };
        let n = atof(&text);
        let on = n != 0.0;
        let detail = match text.as_str() {
            "0" => Level::High,
            "1" => Level::Medium,
            "2" => Level::Low,
            _ => Level::Auto,
        };
        let switch = Switch::read(&text).unwrap_or(Switch::Auto);
        match self.name {
            "sensitivity" => s.sensitivity = n,
            "m_yaw" => s.m_yaw = n,
            "m_pitch" => (s.invert_y, s.m_pitch) = (n < 0.0, n.abs().max(M_YAW_RANGE.min)),
            "m_rawinput" => s.raw_input = on,
            "m_filter" => s.mouse_filter = on,
            "m_customaccel" => s.mouse_accel = n,
            "m_customaccel_exponent" => s.mouse_accel_exponent = n,
            "m_customaccel_scale" => s.mouse_accel_scale = n,
            "m_customaccel_max" => s.mouse_accel_max = n,
            "zoom_sensitivity_ratio" | "zoom_sensitivity_ratio_mouse" => s.zoom_ratio = n,
            "fov_desired" => s.fov = n,
            "viewmodel_fov" => s.viewmodel_fov = n,
            "volume" => s.volume.master = n,
            "snd_sfxvolume" => s.volume.sfx = n,
            "snd_voicevolume" => s.volume.voice = n,
            "snd_musicvolume" => s.volume.music = n,
            "cl_showfps" => s.show_fps = on,
            "mat_quality" => s.quality = Level::ALL.get(n as usize).copied().unwrap_or(Level::Auto),
            "mat_viewportscale" => s.video.resolution_scale = if n > 0.0 { n.max(RESOLUTION_SCALE.min) } else { 0.0 },
            "mat_picmip" => s.video.texture_detail = detail,
            "r_rootlod" => s.video.model_detail = detail,
            "cl_effects_detail" => s.video.effects_detail = detail,
            "mat_antialias" => {
                s.video.antialias = match text.as_str() {
                    "auto" => Switch::Auto,
                    "0" => Switch::Off,
                    _ => Switch::On,
                }
            }
            // One the GPU knows, not above what was asked for.
            "mat_forceaniso" => {
                s.video.anisotropy = ANISOTROPY.into_iter().rfind(|level| *level <= n).unwrap_or(0.0);
            }
            "closecaption" => s.captions = on,
            "crosshair" => s.crosshair.style = if on { shown_style(game, s) } else { Crosshair::None },
            // One that is not drawn stays so.
            "cl_crosshair_style" => {
                if let Some(style) = Crosshair::read(&text).filter(|_| s.crosshair.style != Crosshair::None) {
                    s.crosshair.style = style;
                }
            }
            "cl_crosshair_red" => paint(s, 0, n),
            "cl_crosshair_green" => paint(s, 1, n),
            "cl_crosshair_blue" => paint(s, 2, n),
            "cl_crosshair_scale" => s.crosshair.scale = (n / 32.0).clamp(0.5, 3.0),
            "tf_dingalingaling" => s.hit_sound = on,
            "hud_combattext" => s.damage_numbers = on,
            "cl_autoreload" => s.auto_reload = on,
            "hud_fastswitch" => s.fast_switch = on,
            "hud_reduce_flashing" => s.reduced_flashing = on,
            "con_enable" => s.dev_console = switch,
            "joy_lookspeed" => s.gamepad.look_speed = n,
            "joy_deadzone" => s.gamepad.deadzone = n,
            "joy_response_curve" => s.gamepad.curve = n,
            "joy_inverty" => s.gamepad.invert_y = on,
            "touch_sensitivity" => s.touch.look_sensitivity = n,
            "touch_buttonscale" => s.touch.button_scale = n,
            "touch_controls" => s.touch.mode = switch,
            _ => s.touch.haptics = on,
        }
        true
    }
}

/// The crosshair's shape. For one that is not drawn, the one it would come back as.
fn shown_style(game: Game, s: &Settings) -> Crosshair {
    match s.crosshair.style {
        Crosshair::None if game == Game::Tf2 => Crosshair::Default,
        Crosshair::None => Crosshair::Cross,
        style => style,
    }
}

fn channels(s: &Settings) -> [f64; 3] {
    let inside = s.crosshair.color.trim_start_matches("rgb(").trim_end_matches(')');
    let mut out = [200.0, 255.0, 200.0];
    for (to, part) in out.iter_mut().zip(inside.split(' ')) {
        *to = atof(part);
    }
    out
}
fn paint(s: &mut Settings, at: usize, n: f64) {
    let mut all = channels(s);
    all[at] = round(n).clamp(0.0, 255.0);
    let [r, g, b] = all.map(show);
    s.crosshair.color = ["rgb(", &r, " ", &g, " ", &b, ")"].concat();
}

pub fn read(game: Game, s: &Settings, name: &str) -> Option<String> {
    find(game, name).map(|cvar| cvar.read(game, s))
}
pub fn write(game: Game, s: &mut Settings, name: &str, raw: &str) -> bool {
    find(game, name).is_some_and(|cvar| cvar.write(game, s, raw))
}
