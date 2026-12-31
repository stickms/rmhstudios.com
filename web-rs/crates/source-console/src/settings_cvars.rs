//! The options' settings as archived variables: one record, so the panel and the console cannot disagree. Their
//! reading and writing is `tf2_client::cvars`'; here are their help and definitions.

use tf2_client::Game;
use tf2_client::cvars::{Cvar, Kind};
use tf2_client::settings::Settings;

use crate::cvar::{ARCHIVE, CLIENTDLL, Def, Type};

pub fn def(game: Game, cvar: &Cvar) -> Def {
    let (kind, values) = match cvar.kind {
        Kind::Float => (Type::Float, &[][..]),
        Kind::Int => (Type::Int, &[][..]),
        Kind::Flag => (Type::Bool, &[][..]),
        Kind::Word(words) => (Type::String, words),
    };
    let values: &[&str] = match cvar.name {
        "m_customaccel" => &["0", "1", "2", "3"],
        "mat_forceaniso" => &["0", "1", "2", "4", "8", "16"],
        _ => values,
    };
    Def {
        name: cvar.name.into(),
        kind,
        default: cvar.read(game, &Settings::usual(game)),
        flags: ARCHIVE | CLIENTDLL,
        help: help(cvar),
        min: cvar.range.map(|r| r.0),
        max: cvar.range.map(|r| r.1),
        values: values.iter().map(|v| (*v).to_owned()).collect(),
        strict: matches!(cvar.kind, Kind::Word(_)),
        settings_backed: true,
    }
}

fn help(cvar: &Cvar) -> String {
    let text = match cvar.name {
        "fov_desired" => {
            let (min, max) = cvar.range.unwrap_or_default();
            return format!("Sets the base field-of-view ({min}–{max}).");
        }
        "sensitivity" => "Mouse sensitivity.",
        "m_yaw" => "Mouse yaw factor (degrees per count at sensitivity 1).",
        "m_pitch" => "Mouse pitch factor; negative inverts the mouse.",
        "m_rawinput" => "Raw mouse input (pointer lock without OS acceleration where the browser allows).",
        "m_filter" => "Mouse filtering (average the mouse over 2 frames).",
        "m_customaccel" => {
            "Custom mouse acceleration: 0 off; 1 pow(delta, exponent) × scale + sensitivity; 2 the same × m_yaw / m_pitch; 3 pow(delta², (exponent − 1) / 2) × sensitivity."
        }
        "m_customaccel_exponent" => "Mouse move is raised to this power before being scaled.",
        "m_customaccel_scale" => "Custom mouse acceleration value (modes 1 and 2).",
        "m_customaccel_max" => "Max mouse move scale factor, 0 for no limit (modes 1 and 2).",
        "zoom_sensitivity_ratio" | "zoom_sensitivity_ratio_mouse" => {
            "Additional mouse sensitivity scale factor applied when FOV is zoomed in."
        }
        "viewmodel_fov" => "Field of view of the weapon in your hands.",
        "cl_showfps" => "Draw the frame rate counter.",
        "mat_quality" => "Graphics quality tier: 0 auto, 1 low, 2 medium, 3 high (applies on the next load).",
        "mat_viewportscale" => {
            "Render resolution scale, 0.4–1; 0 = automatic (the frame-time governor). Applies on the next load."
        }
        "mat_antialias" => "Antialiasing: 0 off, 4 multisample, auto = the quality tier (applies on the next load).",
        "mat_forceaniso" => {
            "Anisotropic filtering: 1, 2, 4, 8 or 16 samples; 0 = the quality tier (applies on the next load)."
        }
        "closecaption" => "Closed captions (subtitles and sound captions).",
        "crosshair" => "Draw the crosshair.",
        "cl_crosshair_style" => "Crosshair shape: cross, cross-dot, dot, circle.",
        "cl_crosshair_red" => "Crosshair colour, red.",
        "cl_crosshair_green" => "Crosshair colour, green.",
        "cl_crosshair_blue" => "Crosshair colour, blue.",
        "cl_crosshair_scale" => "Crosshair size (32 is the default size).",
        "tf_dingalingaling" => "Play a sound when you hit an enemy (and on the last hit).",
        "hud_combattext" => "Show damage numbers over the players you hit.",
        "cl_autoreload" => "Reload automatically when a clip is empty.",
        "hud_fastswitch" => "Switch weapons at once, without the fire button to confirm.",
        "hud_reduce_flashing" => "Soften damage flashes and screen fades.",
        "con_enable" => "Enable the developer console (auto: on with a keyboard, off on touch).",
        "joy_lookspeed" => "Gamepad look speed, degrees per second.",
        "joy_deadzone" => "Gamepad stick dead zone.",
        "joy_response_curve" => "Gamepad response exponent (1 linear).",
        "joy_inverty" => "Invert the gamepad look.",
        "touch_sensitivity" => "Touch look: degrees per pixel of drag.",
        "touch_buttonscale" => "Size of the on-screen controls.",
        "touch_controls" => "On-screen controls: auto, on, off.",
        "touch_haptics" => "Vibrate on touch controls.",
        "volume" => "Sound volume (master).",
        "snd_sfxvolume" => "Sound effects volume.",
        "snd_voicevolume" => "Voice lines volume.",
        "snd_musicvolume" => "Music volume.",
        "mat_picmip" => "Texture detail: 0 high, 1 medium, 2 low, auto = the quality tier (applies on the next load).",
        "r_rootlod" => {
            "Model detail (how far props are drawn): 0 high, 1 medium, 2 low, auto = the quality tier (next load)."
        }
        "cl_effects_detail" => {
            "Effect detail (live particle systems): 0 high, 1 medium, 2 low, auto = the quality tier (next load)."
        }
        _ => "",
    };
    text.into()
}
