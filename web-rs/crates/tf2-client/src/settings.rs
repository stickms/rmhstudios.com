//! A game's settings, one record for each game in the browser's storage. What is read there may be anybody's or an
//! older version's, so every value is looked at by itself, and one that cannot be is the usual one.

use source_formats::math::js;
use tf2_hud::json::{Any, map};

use crate::input::Keybinds;
use crate::{Game, words};

/// `m_yaw` and `m_pitch`: degrees for each count of the mouse at sensitivity 1.
pub const M_YAW: f64 = 0.022;
pub const M_PITCH: f64 = 0.022;
/// `cl_pitchup` and `cl_pitchdown`.
pub const PITCH_LIMIT: f64 = 89.0;
pub const CL_FORWARDSPEED: f64 = 450.0;
pub const CL_SIDESPEED: f64 = 450.0;
pub const CL_UPSPEED: f64 = 320.0;

words!(
    /// Of the graphics as a whole, and of each part of them. `Auto` is by the device, and for a part as the whole.
    Level { Auto = "auto", Low = "low", Medium = "medium", High = "high" }
);
words!(Switch { Auto = "auto", On = "on", Off = "off" });
words!(Crosshair {
    Cross = "cross",
    Dot = "dot",
    Circle = "circle",
    CrossDot = "cross-dot",
    None = "none",
    /// The weapon's own.
    Default = "default",
    // Of `materials/vgui/crosshairs`.
    One = "crosshair1",
    Two = "crosshair2",
    Three = "crosshair3",
    Four = "crosshair4",
    Five = "crosshair5",
    Six = "crosshair6",
    Seven = "crosshair7",
});

impl Crosshair {
    /// Those that are pictures of the game.
    pub const PICTURES: [Self; 8] =
        [Self::Default, Self::One, Self::Two, Self::Three, Self::Four, Self::Five, Self::Six, Self::Seven];

    pub fn is_picture(self) -> bool {
        Self::PICTURES.contains(&self)
    }
}

/// `mat_forceaniso`. 0 is by the quality.
pub const ANISOTROPY: [f64; 6] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub usual: f64,
}

const fn range(min: f64, max: f64, usual: f64) -> Range {
    Range { min, max, usual }
}

impl Range {
    fn of(self, value: Option<&Any>) -> f64 {
        within(value, self.min, self.max, self.usual)
    }
}

/// `fov_desired`. That of CS:GO cannot be changed there; the slider has TF2's range.
pub fn fov_range(game: Game) -> Range {
    range(75.0, 90.0, if matches!(game, Game::Tf2 | Game::Csgo) { 90.0 } else { 75.0 })
}
pub const VIEWMODEL_FOV: Range = range(54.0, 70.0, 54.0);
pub const SENSITIVITY: Range = range(0.1, 20.0, 3.0);
/// Of `m_yaw` and `m_pitch`, without their sign.
pub const M_YAW_RANGE: Range = range(0.001, 0.2, M_YAW);
/// `m_customaccel_exponent`. The game's slider goes to 1.4, its console further.
pub const ACCEL_EXPONENT: Range = range(1.0, 4.0, 1.0);
/// At 0 the zoomed view would not turn at all.
pub const ZOOM_RATIO: Range = range(0.01, 10.0, 1.0);
/// `mat_viewportscale` as it is set by hand. 0 leaves it to the frame time.
pub const RESOLUTION_SCALE: Range = range(0.4, 1.0, 0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub master: f64,
    pub sfx: f64,
    pub voice: f64,
    pub music: f64,
}

/// What of the graphics is set apart from their quality. It counts from the next level on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Video {
    /// 0 is by the frame time.
    pub resolution_scale: f64,
    pub texture_detail: Level,
    /// How far off props are still drawn.
    pub model_detail: Level,
    /// How many particles there are.
    pub effects_detail: Level,
    pub antialias: Switch,
    pub anisotropy: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrosshairLook {
    pub style: Crosshair,
    /// Always `rgb(r g b)`.
    pub color: String,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gamepad {
    /// Degrees in a second with the stick all the way over.
    pub look_speed: f64,
    pub deadzone: f64,
    /// 1 is even; more is finer near the middle.
    pub curve: f64,
    pub invert_y: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Degrees for each CSS pixel a finger is drawn.
    pub look_sensitivity: f64,
    pub button_scale: f64,
    /// `Auto` shows the controls on a device without a mouse.
    pub mode: Switch,
    pub haptics: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub sensitivity: f64,
    pub m_yaw: f64,
    pub m_pitch: f64,
    pub invert_y: bool,
    /// The mouse without the system's own acceleration, where a browser can.
    pub raw_input: bool,
    /// `m_filter`: the mean of two samples.
    pub mouse_filter: bool,
    /// `m_customaccel`, 0 to 3: see [`scale_mouse`].
    pub mouse_accel: f64,
    pub mouse_accel_exponent: f64,
    pub mouse_accel_scale: f64,
    /// 0 is no limit.
    pub mouse_accel_max: f64,
    /// `zoom_sensitivity_ratio`, on top of how much closer the zoom is.
    pub zoom_ratio: f64,
    pub fov: f64,
    pub viewmodel_fov: f64,
    pub volume: Volume,
    pub keybinds: Keybinds,
    pub quality: Level,
    pub video: Video,
    pub show_fps: bool,
    pub captions: bool,
    pub crosshair: CrosshairLook,
    /// `tf_dingalingaling`.
    pub hit_sound: bool,
    /// `hud_combattext`.
    pub damage_numbers: bool,
    /// Softens flashes of the whole screen (WCAG 2.3.1).
    pub reduced_flashing: bool,
    /// `con_enable`. `Auto` is on where there is a keyboard.
    pub dev_console: Switch,
    pub auto_reload: bool,
    /// `hud_fastswitch`: a weapon's key takes it at once, and not only with a click after it.
    pub fast_switch: bool,
    pub gamepad: Gamepad,
    pub touch: Touch,
}

fn within(value: Option<&Any>, min: f64, max: f64, usual: f64) -> f64 {
    value.and_then(Any::number).filter(|n| n.is_finite()).map_or(usual, |n| n.clamp(min, max))
}
fn flag(value: Option<&Any>, usual: bool) -> bool {
    value.and_then(Any::flag).unwrap_or(usual)
}

/// `rgb(1 2 3)`: no other CSS gets into a style.
fn is_color(text: &str) -> bool {
    let inside = text.strip_prefix("rgb(").and_then(|rest| rest.strip_suffix(')'));
    let is_number = |part: &str| (1..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    inside.is_some_and(|inside| inside.split(' ').count() == 3 && inside.split(' ').all(is_number))
}

/// Where a game's settings are kept.
pub fn key(game: Game) -> String {
    ["rmh:tf2-game:settings:", game.word()].concat()
}

impl Settings {
    pub fn usual(game: Game) -> Self {
        let tf2 = game == Game::Tf2;
        Self {
            sensitivity: 3.0,
            m_yaw: M_YAW,
            m_pitch: M_PITCH,
            invert_y: false,
            raw_input: true,
            mouse_filter: false,
            mouse_accel: 0.0,
            mouse_accel_exponent: 1.0,
            mouse_accel_scale: 0.04,
            mouse_accel_max: 0.0,
            zoom_ratio: 1.0,
            fov: fov_range(game).usual,
            viewmodel_fov: VIEWMODEL_FOV.usual,
            volume: Volume { master: 0.6, sfx: 1.0, voice: 1.0, music: 0.6 },
            keybinds: Keybinds::usual(game),
            quality: Level::Auto,
            video: Video {
                resolution_scale: 0.0,
                texture_detail: Level::Auto,
                model_detail: Level::Auto,
                effects_detail: Level::Auto,
                antialias: Switch::Auto,
                anisotropy: 0.0,
            },
            show_fps: false,
            captions: !tf2,
            crosshair: CrosshairLook {
                style: if tf2 { Crosshair::Default } else { Crosshair::Cross },
                // `cl_crosshair_red`, `_green` and `_blue` are 200.
                color: if tf2 { "rgb(200 200 200)" } else { "rgb(200 255 200)" }.to_owned(),
                scale: 1.0,
            },
            hit_sound: tf2,
            damage_numbers: tf2,
            reduced_flashing: false,
            dev_console: Switch::Auto,
            auto_reload: true,
            fast_switch: false,
            gamepad: Gamepad { look_speed: 220.0, deadzone: 0.15, curve: 2.0, invert_y: false },
            touch: Touch { look_sensitivity: 0.25, button_scale: 1.0, mode: Switch::Auto, haptics: true },
        }
    }

    /// What was kept, or the usual ones for None and for what is no record.
    pub fn read(text: Option<&str>, game: Game) -> Self {
        text.and_then(Any::read).map_or_else(|| Self::usual(game), |raw| Self::of(&raw, game))
    }

    pub fn of(raw: &Any, game: Game) -> Self {
        let mut out = Self::usual(game);
        if !matches!(raw, Any::Map(_)) {
            return out;
        }
        let get = |name: &str| raw.get(name);
        let inner = |record: &str, name: &str| raw.get(record).and_then(|record| record.get(name));
        fn word<T>(value: Option<&Any>, read: fn(&str) -> Option<T>, to: &mut T) {
            if let Some(found) = value.and_then(Any::text).and_then(read) {
                *to = found;
            }
        }
        out.sensitivity = SENSITIVITY.of(get("sensitivity"));
        out.m_yaw = M_YAW_RANGE.of(get("mYaw"));
        out.m_pitch = M_YAW_RANGE.of(get("mPitch"));
        out.invert_y = flag(get("invertY"), out.invert_y);
        out.raw_input = flag(get("rawInput"), out.raw_input);
        out.mouse_filter = flag(get("mouseFilter"), out.mouse_filter);
        out.mouse_accel = within(get("mouseAccel"), 0.0, 3.0, 0.0).trunc();
        out.mouse_accel_exponent = ACCEL_EXPONENT.of(get("mouseAccelExponent"));
        out.mouse_accel_scale = within(get("mouseAccelScale"), 0.0, 1.0, out.mouse_accel_scale);
        out.mouse_accel_max = within(get("mouseAccelMax"), 0.0, 20.0, 0.0);
        out.zoom_ratio = ZOOM_RATIO.of(get("zoomSensitivityRatio"));
        out.fov = js::round(fov_range(game).of(get("fov")));
        out.viewmodel_fov = js::round(VIEWMODEL_FOV.of(get("viewmodelFov")));
        let v = &mut out.volume;
        for (name, to) in
            [("master", &mut v.master), ("sfx", &mut v.sfx), ("voice", &mut v.voice), ("music", &mut v.music)]
        {
            *to = within(inner("volume", name), 0.0, 1.0, *to);
        }
        if let Some(Any::Map(binds)) = get("keybinds") {
            out.keybinds = Keybinds::of(binds, &out.keybinds);
        }
        word(get("quality"), Level::read, &mut out.quality);
        let v = &mut out.video;
        let scale = within(inner("video", "resolutionScale"), 0.0, RESOLUTION_SCALE.max, 0.0);
        v.resolution_scale = if scale > 0.0 { scale.max(RESOLUTION_SCALE.min) } else { 0.0 };
        word(inner("video", "textureDetail"), Level::read, &mut v.texture_detail);
        word(inner("video", "modelDetail"), Level::read, &mut v.model_detail);
        word(inner("video", "effectsDetail"), Level::read, &mut v.effects_detail);
        word(inner("video", "antialias"), Switch::read, &mut v.antialias);
        let anisotropy = inner("video", "anisotropy").and_then(Any::number);
        v.anisotropy = anisotropy.filter(|n| ANISOTROPY.contains(n)).unwrap_or(0.0);
        out.show_fps = flag(get("showFps"), out.show_fps);
        out.captions = flag(get("captions"), out.captions);
        word(inner("crosshair", "style"), Crosshair::read, &mut out.crosshair.style);
        if let Some(color) = inner("crosshair", "color").and_then(Any::text).filter(|color| is_color(color)) {
            out.crosshair.color = color.to_owned();
        }
        out.crosshair.scale = within(inner("crosshair", "scale"), 0.5, 3.0, 1.0);
        out.hit_sound = flag(get("hitSound"), out.hit_sound);
        out.damage_numbers = flag(get("damageNumbers"), out.damage_numbers);
        out.reduced_flashing = flag(get("reducedFlashing"), out.reduced_flashing);
        word(get("devConsole"), Switch::read, &mut out.dev_console);
        out.auto_reload = flag(get("autoReload"), out.auto_reload);
        out.fast_switch = flag(get("fastSwitch"), out.fast_switch);
        let g = &mut out.gamepad;
        g.look_speed = within(inner("gamepad", "lookSpeed"), 30.0, 720.0, g.look_speed);
        g.deadzone = within(inner("gamepad", "deadzone"), 0.0, 0.6, g.deadzone);
        g.curve = within(inner("gamepad", "curve"), 1.0, 4.0, g.curve);
        g.invert_y = flag(inner("gamepad", "invertY"), g.invert_y);
        let t = &mut out.touch;
        t.look_sensitivity = within(inner("touch", "lookSensitivity"), 0.02, 2.0, t.look_sensitivity);
        t.button_scale = within(inner("touch", "buttonScale"), 0.6, 1.6, t.button_scale);
        word(inner("touch", "mode"), Switch::read, &mut t.mode);
        t.haptics = flag(inner("touch", "haptics"), t.haptics);
        out
    }

    /// As it is kept: the React page reads it too.
    pub fn write(&self) -> String {
        let (v, d, c, g, t) = (&self.volume, &self.video, &self.crosshair, &self.gamepad, &self.touch);
        map([
            ("version", 1.0.into()),
            ("sensitivity", self.sensitivity.into()),
            ("mYaw", self.m_yaw.into()),
            ("mPitch", self.m_pitch.into()),
            ("invertY", self.invert_y.into()),
            ("rawInput", self.raw_input.into()),
            ("mouseFilter", self.mouse_filter.into()),
            ("mouseAccel", self.mouse_accel.into()),
            ("mouseAccelExponent", self.mouse_accel_exponent.into()),
            ("mouseAccelScale", self.mouse_accel_scale.into()),
            ("mouseAccelMax", self.mouse_accel_max.into()),
            ("zoomSensitivityRatio", self.zoom_ratio.into()),
            ("fov", self.fov.into()),
            ("viewmodelFov", self.viewmodel_fov.into()),
            (
                "volume",
                map([
                    ("master", v.master.into()),
                    ("sfx", v.sfx.into()),
                    ("voice", v.voice.into()),
                    ("music", v.music.into()),
                ]),
            ),
            ("keybinds", self.keybinds.to_json()),
            ("quality", self.quality.word().into()),
            (
                "video",
                map([
                    ("resolutionScale", d.resolution_scale.into()),
                    ("textureDetail", d.texture_detail.word().into()),
                    ("modelDetail", d.model_detail.word().into()),
                    ("effectsDetail", d.effects_detail.word().into()),
                    ("antialias", d.antialias.word().into()),
                    ("anisotropy", d.anisotropy.into()),
                ]),
            ),
            ("showFps", self.show_fps.into()),
            ("captions", self.captions.into()),
            (
                "crosshair",
                map([
                    ("style", c.style.word().into()),
                    ("color", c.color.as_str().into()),
                    ("scale", c.scale.into()),
                ]),
            ),
            ("hitSound", self.hit_sound.into()),
            ("damageNumbers", self.damage_numbers.into()),
            ("reducedFlashing", self.reduced_flashing.into()),
            ("devConsole", self.dev_console.word().into()),
            ("autoReload", self.auto_reload.into()),
            ("fastSwitch", self.fast_switch.into()),
            (
                "gamepad",
                map([
                    ("lookSpeed", g.look_speed.into()),
                    ("deadzone", g.deadzone.into()),
                    ("curve", g.curve.into()),
                    ("invertY", g.invert_y.into()),
                ]),
            ),
            (
                "touch",
                map([
                    ("lookSensitivity", t.look_sensitivity.into()),
                    ("buttonScale", t.button_scale.into()),
                    ("mode", t.mode.word().into()),
                    ("haptics", t.haptics.into()),
                ]),
            ),
        ])
        .compact()
    }

    /// Whether this device has the developer's console.
    pub fn has_console(&self, touch_first: bool) -> bool {
        match self.dev_console {
            Switch::On => true,
            Switch::Off => false,
            Switch::Auto => !touch_first,
        }
    }
}

/// The counts of the mouse times the sensitivity `sens`, with `m_customaccel` (`CInput::ScaleMouse`). 1 and 2 are
/// `|d|^exponent * scale + sens`, up to the limit; 2 is times `m_yaw` and `m_pitch` as well, which then count twice, as
/// they do in the SDK. 3 is `|d|^(exponent - 1) * sens`.
pub fn scale_mouse(dx: f64, dy: f64, s: &Settings, sens: f64) -> (f64, f64) {
    let far = dx * dx + dy * dy;
    let accel = match s.mouse_accel as i32 {
        1 | 2 => {
            let accel = far.sqrt().powf(s.mouse_accel_exponent) * s.mouse_accel_scale + sens;
            if s.mouse_accel_max > 0.0001 { accel.min(s.mouse_accel_max) } else { accel }
        }
        3 => far.powf(((s.mouse_accel_exponent - 1.0) / 2.0).max(0.0)) * sens,
        _ => sens,
    };
    let (x, y) = (dx * accel, dy * accel);
    if s.mouse_accel == 2.0 { (x * s.m_yaw, y * s.m_pitch) } else { (x, y) }
}

/// Degrees of yaw and pitch. To the right is less yaw: Source counts it against the clock.
pub fn mouse_to_degrees(dx: f64, dy: f64, s: &Settings, sens: f64) -> (f64, f64) {
    let (x, y) = scale_mouse(dx, dy, s, sens);
    (-x * s.m_yaw, y * s.m_pitch * if s.invert_y { -1.0 } else { 1.0 })
}

/// How much slower the view turns while it is zoomed (`CHud::Think`). `fov` is that of the moment, so it follows the
/// zoom as it goes in and out.
pub fn zoom_scale(fov: f64, usual: f64, ratio: f64) -> f64 {
    if fov > 0.0 && usual > 0.0 && fov < usual { fov / usual * ratio } else { 1.0 }
}
