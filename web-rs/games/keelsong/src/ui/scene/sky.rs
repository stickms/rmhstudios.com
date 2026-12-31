//! Sky dome (sun, stars, cloud bands, the ringed moon), the lights that follow the clock, and the squall's wall.

use std::f32::consts::TAU;

use gl::{
    Blend, Fog, Id, Light, Material, Node, Scene, Shader, Shadow, Side, Vec3, What, hex, lerp, shape, smoothstep, turn,
    vec3,
};

use crate::engine::config::squall::HALF_WIDTH;
use crate::engine::world::{Squall, day_phase, daylight_at};

struct Mood {
    at: f32,
    top: u32,
    low: u32,
    sun: u32,
    power: f32,
    ambient: f32,
}

const fn mood(at: f32, top: u32, low: u32, sun: u32, power: f32, ambient: f32) -> Mood {
    Mood { at, top, low, sun, power, ambient }
}

/// By the sun's height, from deep night to noon.
const MOODS: [Mood; 5] = [
    mood(-0.6, 0x06_0d_1f, 0x24_50_5c, 0x9f_d6_e2, 2.1, 1.25),
    mood(-0.16, 0x0e_1a_36, 0x4a_4a_68, 0x9d_b6_d8, 1.3, 1.1),
    mood(0.0, 0x20_40_5e, 0xe8_84_6a, 0xff_8a_5c, 1.4, 0.85),
    mood(0.22, 0x23_70_8c, 0xf6_b0_8c, 0xff_b2_7a, 3.9, 0.8),
    mood(0.75, 0x15_7d_94, 0xf2_c4_ae, 0xff_e2_bd, 4.3, 0.85),
];

/// How far the sun's shadows reach to each side of the player.
const REACH: f32 = 58.0;

pub struct Sky {
    pub root: Id<Node>,
    sun: Id<Node>,
    fill: Id<Node>,
    dome: Id<Material>,
    wall: Id<Material>,
    walls: [Id<Node>; 4],
    shadow: Shadow,
    pub fog: Fog,
    pub sun_dir: Vec3,
    pub tint: Vec3,
    pub day: f32,
}

impl Sky {
    pub fn new(scene: &mut Scene, shadow_size: u32) -> Self {
        let root = scene.add(None, Node::group());
        let dome = scene.shader(Shader::whole(
            "out vec3 vDir;\nvoid main() { vDir = aPosition; vec4 p = uProj * mat4(mat3(uView)) * vec4(aPosition, 1.0); gl_Position = p.xyww; }\n",
            kit::shader!("dome.glsl"),
        ));
        let mut dome =
            Material::custom(dome).side(Side::Back).depth(false).set("uMoon", vec3(-0.55, 0.31, -0.72).normalize());
        dome.tests_depth = false;
        let dome = scene.material(dome);
        let ball = scene.geometry(shape::sphere(1.0, 32, 20));
        scene.add(root, Node::mesh(ball, dome).always().order(-10));

        let shadow = Shadow::square(shadow_size, REACH).depth(1.0, 320.0).bias(-0.0006, 0.12);
        let sun = scene.add(root, Node::light(Light::sun(Vec3::ONE)));
        let fill = scene.add(root, Node::light(Light::Sky { sky: Vec3::ONE, ground: Vec3::ONE }));

        let wall = scene.shader(Shader::whole(
            "out vec2 vUv;\nout float vD;\nvoid main() { vUv = aUv; vec4 m = uView * uModel * vec4(aPosition, 1.0); vD = -m.z; gl_Position = uProj * m; }\n",
            kit::shader!("wall.glsl"),
        ));
        let wall = scene.material(Material::custom(wall).blend(Blend::Alpha).depth(false).side(Side::Both));
        let sheet = scene.geometry(shape::plane(3000.0, 250.0, 1, 1));
        let walls = [(); 4].map(|()| scene.add(root, Node::mesh(sheet, wall).hidden().order(5)));
        Self { root, sun, fill, dome, wall, walls, shadow, fog: Fog::None, sun_dir: Vec3::Y, tint: Vec3::ONE, day: 1.0 }
    }

    /// `inside` is how deep in the squall the viewer stands, 0 to 1.
    pub fn update(&mut self, scene: &mut Scene, t: f64, eye: Vec3, focus: Vec3, squall: &Squall, inside: f32) {
        let a = (day_phase(t) as f32 - 0.25) * TAU;
        let (h, cos) = a.sin_cos();
        self.day = daylight_at(t) as f32;
        let night = 1.0 - smoothstep(h, -0.22, 0.12);

        let i = (1..MOODS.len() - 1).take_while(|i| h > MOODS[*i].at).count();
        let (from, to) = (&MOODS[i], &MOODS[i + 1]);
        let k = ((h - from.at) / (to.at - from.at)).clamp(0.0, 1.0);
        let mix = |a: u32, b: u32| hex(a).lerp(hex(b), k);
        let (top, low, sun) = (mix(from.top, to.top), mix(from.low, to.low), mix(from.sun, to.sun));

        let real = vec3(cos * 0.86, h * 0.8, cos * 0.32 + 0.4).normalize();
        // After dark the light comes from the moon, higher up than its disc, so shadows never go flat along the ground.
        self.sun_dir = real;
        if h < 0.02 {
            let moon = vec3(-0.5, 0.62, -0.6).normalize();
            self.sun_dir = real.lerp(moon, smoothstep(-h, -0.02, 0.1)).normalize();
        }
        self.sun_dir.y = self.sun_dir.y.max(0.1);
        self.sun_dir = self.sun_dir.normalize();
        self.tint = sun;
        // The two lights trade places in the dark moment between them.
        let off = (h + 0.04) / 0.05;
        let dip = 1.0 - 0.75 * (-off * off).exp();
        let power = lerp(from.power, to.power, k) * dip * (1.0 - 0.8 * inside);
        let step = REACH * 2.0 / self.shadow.size as f32;
        let target = vec3((focus.x / step).round() * step, focus.y, (focus.z / step).round() * step);
        let light = &mut scene[self.sun];
        light.at = target + self.sun_dir * 150.0;
        light.what = What::Light(Light::Sun { color: sun * power, target, shadow: Some(self.shadow) });
        let ambient = lerp(from.ambient, to.ambient, k) * (2.5 + night * 0.6);
        scene[self.fill].what =
            What::Light(Light::Sky { sky: top.lerp(low, 0.35) * ambient, ground: low * 0.72 * ambient });
        let dust = hex(0xb8_86_74) * (0.25 + 0.75 * self.day);
        let haze = low.lerp(dust, inside * 0.85);
        self.fog = Fog::Dense { color: haze, density: lerp(0.00095, 0.022, inside * inside) };

        let time = t as f32;
        let u = &mut scene[self.dome].uniforms;
        u.set("uTop", top);
        u.set("uLow", haze);
        u.set("uTint", sun);
        u.set("uSun", real);
        u.set("uNight", night);
        u.set("uSquall", inside);
        u.set("uTime", time);
        let u = &mut scene[self.wall].uniforms;
        u.set("uTime", time);
        u.set("uCol", hex(0x7d_4c_48) * (0.14 + 0.86 * self.day));
        u.set("uLit", hex(0xe9_b6_9a) * (0.16 + 0.84 * self.day));
        u.set("uHaze", low);
        let (dx, dz) = (squall.dx as f32, squall.dz as f32);
        for (i, wall) in self.walls.iter().enumerate() {
            let wall = &mut scene[*wall];
            wall.visible = squall.live;
            if squall.live {
                let off = squall.at as f32 + (i as f32 / 3.0 - 0.5) * 2.0 * HALF_WIDTH as f32;
                let along = eye.x * -dz + eye.z * dx;
                wall.at = vec3(dx * off - dz * along, 86.0, dz * off + dx * along);
                wall.rot = turn(0.0, dx.atan2(dz), 0.0);
            }
        }
    }
}
