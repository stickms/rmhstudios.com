//! Effects as they are played and drawn, against the TypeScript and three.js (`compare/particles.ts`).

mod common;

use common::{compare, json as value, near, read};
use serde_json::{Value, json};
use tf2_loadout::loadout::Placement;
use tf2_loadout::math::{Bounds, Mat4, Quat, V3, quat};
use tf2_loadout::particles::acts::noise;
use tf2_loadout::particles::bundle::{Bundle, Manifest, is_safe};
use tf2_loadout::particles::draw::{Eye, STRIDE, grown, layers};
use tf2_loadout::particles::sheet::{Pace, Sequence, Sheet, sample};
use tf2_loadout::particles::sim::{Particle, Simulation, Unplayable};
use tf2_loadout::particles::stage::{Anchor, ModelExtras, Nothing, OnModel, Pose, Whose};

fn numbers<const N: usize>(of: &Value) -> [f64; N] {
    let all: Vec<f64> = serde_json::from_value(of.clone()).unwrap();
    all.try_into().unwrap()
}
fn place(of: &Value) -> V3 {
    numbers(of).into()
}
fn turn(of: &Value) -> Quat {
    let [x, y, z, w] = numbers(of);
    quat(x, y, z, w)
}
fn matrix(of: &Value) -> Option<Mat4> {
    (!of.is_null()).then(|| Mat4(numbers(of)))
}
fn all(numbers: &[f64]) -> Value {
    numbers.iter().map(|v| near(*v)).collect()
}

fn particle(p: &Particle) -> Value {
    let mut out = vec![value(p.id), value(p.hitbox.map_or(-1, |at| at as i64))];
    let plain = [p.born, p.age, p.life, p.radius, p.alpha, p.alpha2, p.roll, p.yaw, p.roll_speed];
    out.extend(plain.map(near));
    out.extend([p.sequence, p.sequence2, p.trail, p.on_path].map(near));
    out.extend([p.position, p.previous, p.velocity, p.color].map(|v| all(&v.array())));
    Value::Array(out)
}

/// Where the models are, and one wall on them.
struct Models<'a> {
    names: Vec<(Whose, String)>,
    wall: Option<Mat4>,
    pose: &'a Value,
}

impl Models<'_> {
    fn whole(&self, whose: Whose) -> Option<Mat4> {
        matrix(&self.pose[if whose == Whose::Owner { "owner" } else { "body" }])
    }

    fn bone(&self, whose: Whose, name: &str) -> Option<Mat4> {
        let at = self.names.iter().position(|(of, had)| *of == whose && had.eq_ignore_ascii_case(name))?;
        Some(self.whole(whose)? * matrix(&self.pose["bones"][at])?)
    }

    fn update(&self, anchor: &mut Anchor, sim: &mut Simulation) {
        let bounds = &self.pose["bounds"];
        let bounds = if bounds.is_null() {
            Bounds::default()
        } else {
            Bounds { min: place(&bounds[0]), max: place(&bounds[1]) }
        };
        let (owner, body) = (self.whole(Whose::Owner), self.whole(Whose::Body));
        anchor.update(sim, &Pose { owner, body, bounds, bone: &|whose, name| self.bone(whose, name) });
    }

    /// A square of 3 by 3 that is there from its front alone.
    fn ray(&self, from: V3, way: V3, far: f64) -> Option<(V3, V3)> {
        let world = self.whole(Whose::Owner).or(self.whole(Whose::Body))? * self.wall?;
        let back = world.back();
        let (a, b) = (back.point(from), back.point(from + way * far));
        if !(a.z > 0.0 && b.z <= 0.0) {
            return None;
        }
        let t = a.z / (a.z - b.z);
        let at = a.lerp(b, t);
        let out = world.point(V3::Z) - world.point(V3::ZERO);
        (at.x.abs() <= 1.5 && at.y.abs() <= 1.5).then(|| (world.point(at), out.normal()))
    }
}

fn play(ask: &Value) -> Value {
    let bundle: Bundle = read(&ask["bundle"]);
    let mut sim = match Simulation::new(&bundle) {
        Ok(sim) => sim,
        Err(Unplayable::Endless) => return json!("endless"),
        Err(Unplayable::Missing(name)) => return json!(name),
    };
    let told = &ask["models"];
    let extras = |name: &str| (!told[name].is_null()).then(|| read::<ModelExtras>(&told[name]));
    let part = |name: &str| told["placement"][name].as_f64().unwrap_or(0.0);
    let placement = Placement { x: part("x"), y: part("y"), z: part("z"), s: ask["scale"].as_f64().unwrap() };
    let mut anchor = Anchor::new(&bundle, extras("owner").as_ref(), extras("body").as_ref(), placement);
    let names = told["bones"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|of| (if of[0] == 0 { Whose::Owner } else { Whose::Body }, of[1].as_str().unwrap().to_owned()));
    let mut models = Models { names: names.collect(), wall: matrix(&told["wall"]), pose: &told["first"] };
    if !told.is_null() {
        models.update(&mut anchor, &mut sim);
        sim.settle();
    }
    let mut out = vec![json!([
        sim.unknown,
        near(sim.steady_seconds()),
        sim.systems.iter().map(|system| &system.name).collect::<Vec<_>>(),
    ])];
    let mut drawn = layers(&bundle, &sim);
    let looks = drawn.iter().map(|layer| {
        let look = &layer.look;
        let size = |look: [f64; 4]| all(&look);
        json!([
            [
                value(layer.system),
                value(look.base),
                value(look.second),
                value(look.ramp),
                value(look.soft || look.refract),
                value(look.mod2x),
                value(look.additive && !look.mod2x),
                value(look.depth_test),
            ],
            [
                look.blend_frames,
                look.dual_sequence,
                look.brightest[0],
                look.brightest[1],
                look.green_alpha,
                look.premultiplied,
                look.soft,
                look.refract,
            ],
            all(&look.color.array()),
            all(&[
                look.overbright,
                look.add_self,
                look.add_second,
                look.alpha_test,
                look.depth_scale,
                look.refract_amount,
                look.blend_mode,
                look.zoom_second,
            ]),
            look.sizes.map(size),
        ])
    });
    out.push(looks.collect());
    for frame in ask["frames"].as_array().unwrap() {
        if !frame["posed"].is_null() {
            models.pose = &frame["posed"];
        }
        if !told.is_null() {
            models.update(&mut anchor, &mut sim);
        }
        for moved in frame["moved"].as_array().unwrap() {
            let point = sim.point(moved[0].as_i64().unwrap() as i32);
            (point.position, point.rotation) = (place(&moved[1]), turn(&moved[2]));
        }
        if frame["stop"] == true {
            sim.stop();
        }
        if frame["reset"] == true {
            sim.reset();
        }
        let dt = frame["dt"].as_f64().unwrap();
        let ray = |from: V3, way: V3, far: f64| models.ray(from, way, far);
        if told.is_null() {
            sim.advance(dt, &Nothing);
        } else {
            sim.advance(dt, &OnModel { anchor: &anchor, ray: Some(&ray) });
        }
        assert_eq!(sim.live(), sim.systems.iter().map(|system| system.particles.len()).sum::<usize>());
        let eye = Eye { at: place(&frame["eye"][0]), turn: turn(&frame["eye"][1]) };
        let cards = drawn.iter_mut().map(|layer| {
            layer.update(&sim, &eye);
            let cards = layer.cards.chunks(STRIDE).map(|card| card.iter().map(|v| f64::from(*v)).collect::<Vec<_>>());
            let mut cards: Vec<Vec<f64>> = cards.collect();
            let far: Value =
                cards.iter().map(|card| near(eye.at.distance(V3::from([card[0], card[1], card[2]])))).collect();
            for card in &mut cards {
                if V3::from([card[6], card[7], card[8]]).length() < 1e-9 {
                    card[3..6].fill(0.0);
                }
            }
            let text = |v: f64| near(v).as_f64().map_or_else(String::new, |v| v.to_string());
            let mut cards: Vec<String> =
                cards.iter().map(|card| card.iter().map(|v| text(*v)).collect::<Vec<_>>().join(",")).collect();
            cards.sort();
            let texture =
                bundle.materials.get(layer.material.as_str()).unwrap().textures.get(layer.look.base.unwrap_or(""));
            let picture = texture.and_then(|texture| texture.frame(layer.moving.frame));
            json!([far, cards, picture, all(&layer.moving.scroll), near(layer.moving.alpha)])
        });
        let cards: Value = cards.collect();
        let particles: Value =
            sim.systems.iter().map(|system| system.particles.iter().map(particle).collect::<Value>()).collect();
        out.push(json!([particles, sim.ended(), all(&grown(&sim, placement.s).array()), cards]));
    }
    Value::Array(out)
}

#[test]
fn as_the_typescript() {
    compare("particles", |ask| match ask["places"].as_array() {
        Some(places) => places.iter().map(|at| near(noise(place(at)))).collect(),
        None => play(ask),
    });
}

#[test]
fn only_files_that_are_there_are_asked_for() {
    let hash = "a".repeat(64);
    let path = ["effects/", &hash, ".json"].concat();
    let manifest = |path: &str| -> Manifest {
        kit::json::read(&json!({ "v": 1, "effects": { "13": path, "13:gun": path } }).to_string()).unwrap()
    };
    let good = manifest(&path);
    assert_eq!(
        [good.path(13, None), good.path(13, Some("gun")), good.path(14, None)],
        [Some(&*path), Some(&*path), None]
    );
    assert_eq!(manifest("effects/../x.json").path(13, None), None);
    assert!(is_safe("manifest.json") && is_safe(&["tex/", &hash, ".webp"].concat()));
    for bad in ["_state.json", "manifest.json/extra", "tex/x.webp", "effects/../manifest.json", "effects/.json"] {
        assert!(!is_safe(bad), "{bad}");
    }
}

/// Aces High draws sequences 0 to 5 from cards that have only 0.
#[test]
fn a_sequence_that_is_not_there_is_the_first() {
    let sheet: Sheet = kit::json::read(
        r#"{"7":{"clamp":true,"duration":0,"frames":[]},"2":{"clamp":false,"duration":1,"frames":[
            {"duration":0.25,"uv":[[0,0,0.5,1]]},{"duration":0.75,"uv":[[0.5,0,1,1]]}]}}"#,
    )
    .unwrap();
    let first: Option<&Sequence> = sheet.sequence(0.0);
    assert_eq!(first.unwrap().frames.len(), 2);
    assert_eq!(sheet.sequence(7.0).unwrap().frames.len(), 0);
    assert_eq!(sample(first, 0.125, 1.0, Pace::Rate(1.0), 0).blend, 0.5);
    assert_eq!(sample(first, 4.0, 1.0, Pace::Life, 0).first, [0.5, 0.0, 1.0, 1.0]);
    assert_eq!(sample(sheet.sequence(7.0), 4.0, 1.0, Pace::Life, 0).first, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn a_warm_up_can_be_cut_short() {
    let bundle: Bundle = kit::json::read(
        r#"{"v":1,"id":1,"system":"a","schema":{},"materials":{},"systems":{"a":{"name":"a","options":{},"renderers":[],
            "initializers":[],"operators":[],"forces":[],"constraints":[],"children":[],
            "emitters":[{"function":"emit_continuously","params":{"emission_rate":60}}]}}}"#,
    )
    .unwrap();
    let mut sim = Simulation::new(&bundle).unwrap();
    sim.warm_up(1.0, &Nothing, || true);
    assert_eq!(sim.live(), 60);
    sim.reset();
    let mut asked = 0;
    sim.warm_up(1.0, &Nothing, || {
        asked += 1;
        asked < 2
    });
    assert_eq!((sim.live(), asked), (9, 2));
}
