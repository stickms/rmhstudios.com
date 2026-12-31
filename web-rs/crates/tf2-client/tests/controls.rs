//! Settings, keys, what a device can draw, and input (`compare/controls.ts`).

mod common;

use common::{compare, json};
use serde_json::{Value, json};
use source_formats::math::vec3;
use tf2_client::Game;
use tf2_client::input::{
    Action, Input, Keyboard, On, Pad, Pads, Pointers, Source, Vec2, Weapons, bindable, drag_look, key_label, knob,
    stick_origin, stick_vector,
};
use tf2_client::quality::{Device, Governor, Plan};
use tf2_client::settings::{Settings, mouse_to_degrees, zoom_scale};

fn near(n: f64) -> f64 {
    (n * 1e7 + 0.5).floor() / 1e7
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn yes(v: &Value) -> bool {
    v.as_bool().unwrap()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}
fn spot(v: &Value) -> Vec2 {
    Vec2 { x: num(&v["x"]), y: num(&v["y"]) }
}
fn point(v: Vec2) -> Value {
    json!({ "x": v.x, "y": v.y })
}

fn pad(v: &Value) -> Option<Pad> {
    v.is_object().then(|| Pad {
        connected: yes(&v["connected"]),
        standard: v["mapping"] == "standard",
        axes: list(&v["axes"]).iter().map(num).collect(),
        buttons: list(&v["buttons"]).iter().map(|b| (yes(&b["pressed"]), num(&b["value"]))).collect(),
    })
}

fn session(ask: &Value, game: Game, settings: &Settings) -> Value {
    let (mut input, mut pads, mut view) = (Input::default(), Pads::default(), vec3(0.0, 0.0, 0.0));
    let mut keyboard = Keyboard::default();
    keyboard.shares = yes(&ask["shares"]);
    let binds = &settings.keybinds;
    let mut locked = false;
    let mut got = Vec::new();
    for act in list(&ask["session"]) {
        let now = num(&act[0]);
        let mut heard = Default::default();
        let mut command = None;
        match text(&act[1]) {
            "down" => {
                let on = match text(&act[4]) {
                    "Field" => On::Field,
                    "Body" => On::Body,
                    "Game" => On::Game,
                    _ => On::Elsewhere,
                };
                heard = keyboard.key_down(&mut input, binds, (text(&act[2]), yes(&act[3]), on), locked, now);
            }
            "up" => keyboard.key_up(&mut input, binds, text(&act[2])),
            "mouse" => heard = keyboard.mouse_down(&mut input, binds, num(&act[2]) as u32, locked),
            "mouseup" => keyboard.mouse_up(&mut input, binds, num(&act[2]) as u32),
            "move" => keyboard.mouse_move(&mut input, num(&act[2]), num(&act[3]), locked),
            "wheel" => heard = keyboard.wheel(&mut input, binds, num(&act[2]), locked),
            "lock" => {
                if yes(&act[3]) {
                    keyboard.releases();
                }
                locked = yes(&act[2]);
                heard = keyboard.lock_changed(&mut input, locked, yes(&act[4]), now);
            }
            "blur" => keyboard.blur(&mut input),
            "pointer" => {
                if keyboard.shares {
                    keyboard.pointer_down(yes(&act[2]));
                }
            }
            "pads" => {
                let all: Vec<_> = list(&act[2]).iter().map(pad).collect();
                pads.poll(&mut input, &all, num(&act[3]), game, &settings.gamepad);
            }
            "flags" => {
                (input.menu_open, input.pda_open) = (yes(&act[2]), yes(&act[3]));
                (input.suspended, input.cursor) = (yes(&act[4]), yes(&act[5]));
                input.look_scale = num(&act[6]);
            }
            "touch" => {
                input.hold(Source::Touch, Action::read(text(&act[2])).unwrap(), yes(&act[3]));
                input.analog[Source::Touch as usize] = Vec2 { x: num(&act[4]), y: num(&act[5]) };
                input.look_yaw += num(&act[6]);
                input.look_pitch += num(&act[7]);
            }
            "push" => input.push(Action::read(text(&act[2])).unwrap(), yes(&act[3])),
            "release" => input.release_all(),
            "look" => input.look(&mut view, settings, true),
            _ => {
                let of = &act[2];
                let slots: Vec<i32> =
                    of["slots"].as_array().into_iter().flatten().map(|slot| num(slot) as i32).collect();
                let weapons = of.is_object().then(|| Weapons {
                    slots: &slots,
                    active: num(&of["active"]) as i32,
                    last: num(&of["last"]) as i32,
                });
                let quick = input.quick;
                let c = input.command(&mut view, settings, weapons);
                let at = [near(c.view_angles.x), near(c.view_angles.y), near(c.forward_move), near(c.side_move)];
                let rest = (c.buttons, c.weapon_select, quick, input.impulses());
                command = Some(json!([at[0], at[1], at[2], at[3], rest.0, rest.1, rest.2, rest.3]));
            }
        }
        let mut one = vec![json!(heard.ours), json!(heard.asked), json!(u8::from(heard.lock))];
        one.extend(command);
        got.push(Value::Array(one));
    }
    json!(got)
}

fn plan(p: Plan) -> Value {
    json!({
        "tier": p.tier, "resolutionScale": p.resolution_scale, "minResolutionScale": p.min_resolution_scale,
        "dprCap": p.pixel_ratio_cap, "maxTextureSize": p.max_texture_size, "anisotropy": p.anisotropy,
        "particleBudget": p.particles, "propDrawDistance": p.prop_distance, "portalRecursion": p.portals,
        "targetFrameMs": p.frame_ms, "antialias": p.antialias,
    })
}

fn quality(ask: &Value) -> Value {
    let of = &ask["device"];
    let device = Device {
        webgl2: true,
        max_texture_size: num(&of["maxTextureSize"]),
        memory: of["deviceMemory"].as_f64(),
        cores: of["cores"].as_f64(),
        touch_first: yes(&of["touchFirst"]),
        mobile_agent: yes(&of["mobileUa"]),
        gpu: text(&of["gpu"]).to_owned(),
        pixel_ratio: num(&of["dpr"]),
    };
    let settings = Settings::read(ask["text"].as_str(), Game::Tf2);
    let made = device.plan(settings.quality, Some(&settings.video));
    let mut governor = Governor::new(made);
    let mut scales = Vec::new();
    for i in 0..1500 {
        if governor.sample(num(&ask["frames"][i / 150])) {
            scales.push(json!([i, governor.scale]));
        }
    }
    json!({
        "plan": plan(made), "bare": plan(device.plan(settings.quality, None)), "scales": scales,
        "ratio": made.pixel_ratio(device.pixel_ratio, governor.scale),
    })
}

fn sums(ask: &Value, game: Game, s: &Settings) -> Value {
    let [a, b, from, to] = ["a", "b", "from", "to"].map(|key| spot(&ask[key]));
    let [dx, dy, fov, radius] = ["dx", "dy", "fov", "radius"].map(|key| num(&ask[key]));
    let p = &ask["pointers"];
    let pointers = Pointers { coarse: yes(&p[0]), any_fine: yes(&p[1]), no_hover: yes(&p[2]), most: num(&p[3]) as u32 };
    let turned = mouse_to_degrees(dx, dy, s, s.sensitivity);
    let (code, action) = (text(&ask["code"]), Action::read(text(&ask["action"])).unwrap());
    let mut bound = s.keybinds.clone();
    bound.bind(action, code);
    let mut less = bound.clone();
    less.unbind(action);
    json!({
        "kept": s.write(),
        "usual": Settings::usual(game).write(),
        "stick": point(stick_vector(a, b, radius)),
        "knob": point(knob(a, b, radius)),
        "origin": point(stick_origin(a, from, to, radius)),
        "touch": pointers.touch_first(),
        "drag": drag_look(dx, dy, s.touch.look_sensitivity, s.invert_y),
        "turned": [near(turned.0), near(turned.1)],
        "zoom": zoom_scale(fov, s.fov, s.zoom_ratio),
        "console": [s.has_console(true), s.has_console(false)],
        "label": key_label(code),
        "binds": [json(&bound.0), json(&less.0), json(bound.actions(code).collect::<Vec<_>>())],
        "list": bindable(game),
        "held": action.is_held(),
        "fixed": Settings::usual(game).keybinds.keys(Action::Menu),
    })
}

#[test]
fn input_is_the_typescripts() {
    compare("controls", |ask| {
        if ask["device"].is_object() {
            return quality(ask);
        }
        let game = Game::read(text(&ask["game"])).unwrap();
        let settings = Settings::read(ask["text"].as_str(), game);
        if ask["session"].is_array() { session(ask, game, &settings) } else { sums(ask, game, &settings) }
    });
}
