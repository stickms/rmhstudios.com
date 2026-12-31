//! Portal's portals on the screen (`client/portal-view.ts`). An open portal with a partner shows the view out of it:
//! that is drawn first into a texture, from the player's eye carried through the passage, beginning at the partner's
//! wall; then the portal's oval shows it by the place on the screen. Portals in portals go one level deeper, at half
//! the size, where the device can. A portal without a partner swirls in its colour.

use std::collections::HashMap;

use gl::texture::Format;
use gl::{Blend, Clear, Geometry, Id, Mat4, Material, Node, Scene, Shader, Side, Texture, Uniforms, View, vec2, vec3};
use source_formats::math::{Vec3, angle_vectors, vec3 as src};
use source_play::stage::Stage;
use source_render::camera::SourceCamera;
use source_render::coords::{SOURCE_UNIT, src_dir_to_gl, src_to_gl};
use source_sp::portal::math::{PORTAL_HALF_HEIGHT, PORTAL_HALF_WIDTH, PortalFrame, PortalTransform};
use source_sp::portal::service::PortalState;

/// Blue and orange.
pub const PORTAL_COLORS: [gl::Vec3; 2] = [vec3(0.25, 0.63, 1.0), vec3(1.0, 0.6, 0.12)];
/// Units that the oval stands off its wall, and its rim off the oval.
const OFF_WALL: f64 = 0.6;
const RIM_OFF: f64 = 0.4;
/// What a deeper view has of the canvas's size.
pub const NESTED_SCALE: f64 = 0.5;
/// What can be seen through a portal is what can be seen this far before its partner: the eye itself is in a wall.
const SEEN_FROM: f64 = 8.0;

const VERTEX: &str = "
out vec2 vLocal;
void main() {
  vLocal = aPosition.xy;
  gl_Position = uProj * uView * model() * vec4(aPosition, 1.0);
}
";
// It writes the light it has into the canvas as it is, as the TypeScript does.
const OVAL: &str = "
uniform sampler2D uSeen;
uniform float uHasSeen;
uniform vec3 uColor;
uniform float uTime;
in vec2 vLocal;
void main() {
  float r = length(vLocal);
  if (r > 1.0) discard;
  vec3 col;
  if (uHasSeen > 0.5) {
    col = texture(uSeen, gl_FragCoord.xy / uScreen).rgb;
  } else {
    float a = atan(vLocal.y, vLocal.x);
    float s = 0.5 + 0.5 * sin(a * 3.0 - uTime * 2.5 + r * 9.0);
    col = mix(uColor * 0.25, uColor, s * (1.0 - r * 0.6));
  }
  col = mix(col, uColor, smoothstep(0.78, 1.0, r) * 0.85);
  outColor = vec4(col, 1.0);
}
";
const RIM: &str = "
uniform vec3 uColor;
uniform float uTime;
in vec2 vLocal;
float hash(float n) { return fract(sin(n) * 43758.5453); }
void main() {
  float r = length(vLocal);
  float a = atan(vLocal.y, vLocal.x);
  float cell = floor((a / 6.28318 + 0.5) * 48.0 + uTime * 3.0);
  float spark = step(0.82, hash(cell + floor(uTime * 12.0)));
  float band = 1.0 - smoothstep(0.0, 0.08, abs(r - 1.04));
  float glow = 1.0 - smoothstep(1.0, 1.16, r);
  float k = band * (0.55 + spark * 0.9) + glow * 0.25;
  outColor = vec4(uColor * k, k);
}
";

/// A camera, and where its view begins.
#[derive(Clone, Copy)]
struct Eye {
    camera: SourceCamera,
    begins: Option<gl::Vec4>,
}

struct Target {
    texture: Id<Texture>,
    size: (u32, u32),
}

struct Visual {
    state: PortalState,
    oval: Id<Node>,
    rim: Id<Node>,
    /// What the oval shows; the shader and the shape are everybody's.
    looks: Id<Uniforms>,
    seen: Option<Target>,
    /// The view of another portal in this one, by its id.
    nested: HashMap<i32, Target>,
}

/// What all ovals have in common.
struct Made {
    oval: Id<Geometry>,
    rim: Id<Geometry>,
    view: Id<Material>,
    glow: Id<Material>,
    /// In the place of a view, so that no shader reads what is being drawn into.
    blank: Id<Texture>,
}

/// Lives as long as the stage whose scene it is in.
pub struct PortalView {
    recursion: u32,
    made: Option<Made>,
    visuals: Vec<Visual>,
    /// Views drawn for the last picture.
    pub views: u32,
}

/// Draws a frame of a scene. It may fail: the next picture is another try.
pub type Draw<'a> = &'a mut dyn FnMut(&mut Scene, &gl::Frame);

fn disc() -> Geometry {
    const PARTS: u32 = 48;
    let mut points = vec![gl::Vec3::ZERO];
    points.extend((0..=PARTS).map(|i| round(i, PARTS, 1.0)));
    let indices = (1..=PARTS).flat_map(|i| [i, i + 1, 0]).collect();
    shape(points, indices)
}

fn ring() -> Geometry {
    const PARTS: u32 = 64;
    let points = [0.9, 1.2].iter().flat_map(|r| (0..=PARTS).map(move |i| round(i, PARTS, *r))).collect();
    let (row, corner) = (PARTS + 1, |i: u32| i);
    let indices = (0..PARTS).flat_map(|i| [corner(i), i + row, i + 1, i + row, i + row + 1, i + 1]).collect();
    shape(points, indices)
}

fn round(i: u32, parts: u32, r: f32) -> gl::Vec3 {
    let angle = i as f32 / parts as f32 * std::f32::consts::TAU;
    vec3(angle.cos() * r, angle.sin() * r, 0.0)
}

fn shape(points: Vec<gl::Vec3>, indices: Vec<u32>) -> Geometry {
    let n = points.len();
    Geometry::new(points, vec![gl::Vec3::Z; n], vec![vec2(0.0, 0.0); n], indices)
}

fn point(p: Vec3) -> gl::Vec3 {
    src_to_gl(p).map(|v| v as f32).into()
}
fn way(d: Vec3) -> gl::Vec3 {
    src_dir_to_gl(d).map(|v| v as f32).into()
}

/// The oval's own axes in the world: to the left, up and out of the wall, as long as it is wide and high.
fn basis(p: &PortalState, off: f64) -> Mat4 {
    let left = src(
        p.up.y * p.forward.z - p.up.z * p.forward.y,
        p.up.z * p.forward.x - p.up.x * p.forward.z,
        p.up.x * p.forward.y - p.up.y * p.forward.x,
    );
    Mat4::from_cols(
        (way(left) * (PORTAL_HALF_WIDTH * SOURCE_UNIT) as f32).extend(0.0),
        (way(p.up) * (PORTAL_HALF_HEIGHT * SOURCE_UNIT) as f32).extend(0.0),
        way(p.forward).extend(0.0),
        point(p.origin + p.forward * off).extend(1.0),
    )
}

fn stand(node: &mut Node, at: Mat4) {
    (node.scale, node.rot, node.at) = at.to_scale_rotation_translation();
}

fn passage(from: &PortalState, to: &PortalState) -> PortalTransform {
    PortalTransform::new(
        &PortalFrame::from_angles(from.origin, from.angles),
        &PortalFrame::from_angles(to.origin, to.angles),
    )
}

/// An eye carried through a passage, whose view begins at the wall it comes out of.
fn carry(from: &Eye, through: &PortalTransform, exit: &PortalState) -> Eye {
    let mut camera = from.camera;
    camera.origin = through.point(from.camera.origin);
    camera.angles = through.angles(from.camera.angles);
    let normal = way(exit.forward).normalize_or(gl::Vec3::Y);
    Eye { camera, begins: Some(normal.extend(-normal.dot(point(exit.origin)))) }
}

/// Whether a portal faces the eye and is not behind it.
fn is_visible(p: &PortalState, eye: &SourceCamera) -> bool {
    let to_eye = eye.origin - p.origin;
    let in_front = to_eye.x * p.forward.x + to_eye.y * p.forward.y + to_eye.z * p.forward.z > 0.0;
    let ahead = angle_vectors(eye.angles).forward;
    let along = -(to_eye.x * ahead.x + to_eye.y * ahead.y + to_eye.z * ahead.z);
    p.open && in_front && along > -PORTAL_HALF_HEIGHT
}

impl PortalView {
    /// `recursion` 1 shows a portal in a portal as a flat glow, 2 shows what is in it.
    pub fn new(recursion: f64) -> Self {
        Self { recursion: recursion.round().clamp(1.0, 2.0) as u32, made: None, visuals: Vec::new(), views: 0 }
    }

    fn make(&mut self, scene: &mut Scene) {
        let mut look = |fragment: &str| scene.shader(Shader::whole(VERTEX, fragment));
        let (view, glow) = (look(OVAL), look(RIM));
        let blank = scene.texture(Texture::data(1, 1, Format::Rgba8, vec![0, 0, 0, 255]));
        let view = Material::custom(view).side(Side::Both).set("uSeen", blank).set("uHasSeen", 0.0f32);
        let glow = Material::custom(glow).side(Side::Both).blend(Blend::Add).depth(false);
        self.made = Some(Made {
            oval: scene.geometry(disc()),
            rim: scene.geometry(ring()),
            view: scene.material(view),
            glow: scene.material(glow),
            blank,
        });
    }

    /// Makes, moves and takes away the ovals as the world's portals are now.
    pub fn sync(&mut self, stage: &mut dyn Stage, portals: &[PortalState], time: f64) {
        let root = stage.root();
        let scene = stage.scene();
        if self.made.is_none() && !portals.is_empty() {
            self.make(scene);
        }
        self.visuals.retain(|had| {
            let stays = portals.iter().any(|p| p.id == had.state.id);
            if !stays {
                scene.remove(had.oval);
                scene.remove(had.rim);
                scene.drop_share(had.looks);
                for target in had.seen.iter().chain(had.nested.values()) {
                    scene.drop_texture(target.texture);
                }
            }
            stays
        });
        let Some(made) = &self.made else { return };
        for p in portals {
            let at = self.visuals.iter().position(|had| had.state.id == p.id).unwrap_or_else(|| {
                let looks = scene.share(Uniforms::default());
                let mut add = |geometry, material, order| {
                    let node = Node { uniforms: Some(looks), ..Node::mesh(geometry, material).order(order) };
                    scene.add(root, node)
                };
                let (oval, rim) = (add(made.oval, made.view, 1), add(made.rim, made.glow, 2));
                let nested = HashMap::new();
                self.visuals.push(Visual { state: p.clone(), oval, rim, looks, seen: None, nested });
                self.visuals.len() - 1
            });
            let visual = &mut self.visuals[at];
            visual.state = p.clone();
            stand(&mut scene[visual.oval], basis(p, OFF_WALL));
            stand(&mut scene[visual.rim], basis(p, OFF_WALL + RIM_OFF));
            show(scene, visual, p.open);
            scene[visual.looks].set("uColor", PORTAL_COLORS[p.which.min(1)]);
            scene[visual.looks].set("uTime", time as f32);
        }
    }

    fn partner(&self, of: usize) -> Option<usize> {
        let state = &self.visuals[of].state;
        if !state.open || state.linked < 0 {
            return None;
        }
        self.visuals.iter().position(|other| other.state.id == state.linked && other.state.open)
    }

    /// What an oval shows from now on.
    fn shows(&self, scene: &mut Scene, which: usize, what: Option<Id<Texture>>) {
        let Some(made) = &self.made else { return };
        let looks = &mut scene[self.visuals[which].looks];
        looks.set("uHasSeen", f32::from(u8::from(what.is_some())));
        looks.set("uSeen", what.unwrap_or(made.blank));
    }

    /// Draws one view into a texture. The portal it comes out of is not in it.
    fn draw_into(&mut self, stage: &mut dyn Stage, eye: &Eye, exit: usize, into: &Target, time: f64, draw: Draw) {
        let state = self.visuals[exit].state.clone();
        show(stage.scene(), &self.visuals[exit], false);
        let seen_from = state.origin + state.forward * SEEN_FROM;
        let mut frame = stage.frame(&eye.camera, seen_from, time);
        view_into(&mut frame, stage.root(), eye, into);
        draw(stage.scene(), &frame);
        show(stage.scene(), &self.visuals[exit], true);
        self.views += 1;
    }

    /// Draws what is seen through every portal in sight. Then the picture itself is drawn from `main`, whose ovals
    /// show it. `size` is the canvas's, in pixels.
    pub fn draw_views(
        &mut self,
        stage: &mut dyn Stage,
        main: &SourceCamera,
        size: (u32, u32),
        time: f64,
        draw: Draw,
    ) {
        self.views = 0;
        let size = (size.0.max(1), size.1.max(1));
        let half = |n: u32| ((f64::from(n) * NESTED_SCALE).floor() as u32).max(1);
        let small = (half(size.0), half(size.1));
        let main = Eye { camera: SourceCamera { aspect: f64::from(size.0) / f64::from(size.1), ..*main }, begins: None };
        let all = 0..self.visuals.len();
        for x in all.clone() {
            let Some(exit) = self.partner(x).filter(|_| is_visible(&self.visuals[x].state, &main.camera)) else {
                continue;
            };
            let through = passage(&self.visuals[x].state, &self.visuals[exit].state);
            let outer = carry(&main, &through, &self.visuals[exit].state);
            let mut deeper = Vec::new();
            if self.recursion >= 2 {
                for y in all.clone().filter(|y| *y != exit) {
                    let Some(exit_y) = self.partner(y).filter(|_| is_visible(&self.visuals[y].state, &outer.camera))
                    else {
                        continue;
                    };
                    let through = passage(&self.visuals[y].state, &self.visuals[exit_y].state);
                    let inner = carry(&outer, &through, &self.visuals[exit_y].state);
                    all.clone().for_each(|v| self.shows(stage.scene(), v, None));
                    let id = self.visuals[y].state.id;
                    let had = self.visuals[x].nested.remove(&id);
                    let target = sized(stage.scene(), had, small);
                    self.draw_into(stage, &inner, exit_y, &target, time, draw);
                    deeper.push((y, target.texture));
                    self.visuals[x].nested.insert(id, target);
                }
            }
            all.clone().for_each(|v| self.shows(stage.scene(), v, None));
            for (y, texture) in deeper {
                self.shows(stage.scene(), y, Some(texture));
            }
            let had = self.visuals[x].seen.take();
            let target = sized(stage.scene(), had, size);
            self.draw_into(stage, &outer, exit, &target, time, draw);
            self.visuals[x].seen = Some(target);
        }
        for v in all {
            let seen = self.partner(v).is_some() && is_visible(&self.visuals[v].state, &main.camera);
            let texture = self.visuals[v].seen.as_ref().filter(|_| seen).map(|target| target.texture);
            self.shows(stage.scene(), v, texture);
        }
    }
}

fn show(scene: &mut Scene, visual: &Visual, shown: bool) {
    for node in [visual.oval, visual.rim] {
        scene[node].visible = shown && visual.state.open;
    }
}

/// The target, or a new one when it is of another size.
fn sized(scene: &mut Scene, had: Option<Target>, size: (u32, u32)) -> Target {
    if let Some(had) = had {
        if had.size == size {
            return had;
        }
        scene.drop_texture(had.texture);
    }
    Target { texture: scene.texture(Texture::target(size.0, size.1)), size }
}

/// The views up to the world's go into the texture; the hand is not seen through a portal.
fn view_into(frame: &mut gl::Frame, world: Id<Node>, eye: &Eye, into: &Target) {
    let end = frame.views.iter().position(|view| view.root == world).map_or(frame.views.len(), |at| at + 1);
    frame.views.truncate(end);
    let aspect = into.size.0 as f32 / into.size.1 as f32;
    for view in &mut frame.views {
        view.into = Some(into.texture);
        view.camera.aspect = Some(aspect);
        if view.root == world {
            view.camera.begins = eye.begins;
        }
    }
    let clears = |view: &View| !matches!(view.clear, Clear::None | Clear::Depth);
    debug_assert!(frame.views.first().is_none_or(clears), "the first view begins with an empty texture");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portal(id: i32, linked: i32, x: f64, yaw: f64) -> PortalState {
        let angles = src(0.0, yaw, 0.0);
        let axes = angle_vectors(angles);
        PortalState {
            id,
            which: (id - 10) as usize,
            linkage: 0.0,
            open: true,
            linked,
            origin: src(x, 0.0, 64.0),
            angles,
            forward: axes.forward,
            up: axes.up,
            from_gun: true,
        }
    }

    /// A stage with nothing in it.
    struct Empty(Scene, Id<Node>);
    impl Stage for Empty {
        fn wants(&mut self) -> Vec<String> {
            Vec::new()
        }
        fn arrived(&mut self, _: &str, _: Option<&[u8]>) {}
        fn waiting(&self) -> usize {
            0
        }
        fn scene(&mut self) -> &mut Scene {
            &mut self.0
        }
        fn root(&self) -> Id<Node> {
            self.1
        }
        fn update(&mut self, _: &source_play::stage::Picture) {}
        fn frame(&mut self, _: &SourceCamera, _: Vec3, _: f64) -> gl::Frame {
            gl::Frame::of(View::new(self.1, gl::Camera::new(60.0, 0.1, 100.0)))
        }
        fn count(&self) -> usize {
            0
        }
    }

    /// Two portals that face each other across a room: each is seen in the other, and in that once more.
    #[test]
    fn a_portal_that_is_seen_has_its_view_drawn_before_the_picture() {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let mut stage = Empty(scene, root);
        let mut portals = [portal(10, 11, -200.0, 0.0), portal(11, 10, 200.0, 180.0)];
        let mut view = PortalView::new(2.0);
        let camera = SourceCamera { origin: src(0.0, 0.0, 64.0), angles: src(0.0, 0.0, 0.0), ..SourceCamera::default() };
        let mut drawn = Vec::new();
        view.sync(&mut stage, &portals, 0.0);
        view.draw_views(&mut stage, &camera, (800, 600), 0.0, &mut |scene, frame| {
            let into = frame.views[0].into.unwrap();
            let shown = view_count(scene, root);
            drawn.push((into, frame.views[0].camera.begins.is_some(), shown));
        });
        // Only the one ahead is in sight; through it the eye comes out of the other and sees the first again.
        assert_eq!(view.views, 2);
        assert!(drawn.iter().all(|(_, begins, shown)| *begins && *shown == 2));
        assert_ne!(drawn[0].0, drawn[1].0);
        let ahead = &view.visuals[1];
        assert_eq!(stage.0[ahead.looks].get("uHasSeen"), Some(&gl::Value::F(1.0)));
        assert_eq!(stage.0[view.visuals[0].looks].get("uHasSeen"), Some(&gl::Value::F(0.0)));
        // Without a partner there is nothing to see through it.
        portals[1].open = false;
        view.sync(&mut stage, &portals, 0.1);
        view.draw_views(&mut stage, &camera, (800, 600), 0.1, &mut |_, _| panic!("nothing to draw"));
        view.sync(&mut stage, &[], 0.2);
        assert!(stage.0[root].children().is_empty());
    }

    fn view_count(scene: &Scene, root: Id<Node>) -> usize {
        scene[root].children().iter().filter(|child| scene[**child].visible).count()
    }

    /// Straight through and out of the facing wall is straight on, a room's length further back.
    #[test]
    fn an_eye_comes_out_as_it_went_in() {
        let (a, b) = (portal(10, 11, -200.0, 0.0), portal(11, 10, 200.0, 180.0));
        let eye = Eye {
            camera: SourceCamera { origin: src(100.0, 0.0, 64.0), ..SourceCamera::default() },
            begins: None,
        };
        let out = carry(&eye, &passage(&b, &a), &a);
        assert!((out.camera.origin - src(-300.0, 0.0, 64.0)).length() < 1e-9);
        assert!(source_play::view::angle_between(0.0, out.camera.angles.y).abs() < 1e-9);
    }
}
