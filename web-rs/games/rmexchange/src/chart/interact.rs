//! What the hands do on the chart (`ui/chart/drawing-controller.ts`, and what lightweight-charts did of panning and
//! zooming): a press on a drawing takes hold of it, else the chart is dragged; a drawing tool places anchors by tap.

use kit::{Pointer, Pointing};

use super::{Chart, Scene, Tool};
use crate::engine::drawings::{Anchor, Drawing, Kind, Pt, hit_test, snap};
use crate::engine::types::Candle;
use crate::store::Store;

/// Mouse and pen tolerance; a finger gets the 44px target.
const TOL_FINE: f64 = 7.0;
const TOL_TOUCH: f64 = 22.0;
/// A press that moves less than this is a tap, not a drag.
const TAP_SLOP: f64 = 6.0;
const BAR_MIN: f64 = 0.5;
const BAR_MAX: f64 = 50.0;

#[derive(Clone, Debug)]
struct Grab {
    id: String,
    handle: Option<usize>,
    pointer: i32,
    logical: f64,
    p: f64,
    original: Vec<Anchor>,
    moved: bool,
}

#[derive(Debug, Default)]
pub struct Hands {
    grab: Option<Grab>,
    /// The press that began: pointer, where, and the view's offset then.
    down: Option<(i32, f64, f64, f64)>,
    /// A second finger: its number and where each of the two is.
    pinch: Option<(i32, i32, Pt, Pt)>,
}

impl Hands {
    pub fn holding(&self) -> bool {
        self.down.is_some() || self.grab.is_some() || self.pinch.is_some()
    }
}

impl Chart {
    /// Whether a pointer's news changes anything, so that the page is not drawn again for nothing.
    pub fn cares(&self, p: &Pointer) -> bool {
        match p.what {
            Pointing::Down => p.button <= 0,
            Pointing::Wheel => true,
            Pointing::Move => p.mouse || self.hands.holding(),
            Pointing::Up | Pointing::Cancel => self.hands.holding(),
            Pointing::Leave => self.hover.is_some(),
        }
    }

    fn anchor_at(&self, scene: &Scene, candles: &[Candle], x: f64, y: f64) -> Option<Anchor> {
        if scene.count == 0 {
            return None;
        }
        let logical = scene.bar_at(x);
        let p = scene.main.value(y);
        if self.magnet
            && let Some(at) = snap(candles, logical, p)
        {
            return Some(at);
        }
        Some(Anchor { t: scene.time_at(logical), p })
    }

    fn clamp_view(&mut self, scene: &Scene) {
        self.bar_w = self.bar_w.clamp(BAR_MIN, BAR_MAX);
        let most = (scene.plot_w / self.bar_w - 2.0).max(0.0);
        let least = -(scene.count.saturating_sub(1) as f64);
        self.offset = self.offset.clamp(least, most);
    }

    /// True when the drawings changed and are to be saved. `new_id` names a drawing that a tap completes.
    pub fn touch(&mut self, p: &Pointer, store: &Store, new_id: &str) -> bool {
        let scene = Scene::of(self, store);
        let drawing = !scene.tick;
        let candles: &[Candle] = if scene.tick { &[] } else { &store.candles };
        let here = Pt { x: p.x, y: p.y };
        match p.what {
            Pointing::Wheel => {
                if p.dx.abs() > p.dy.abs() {
                    self.offset += p.dx / self.bar_w;
                } else {
                    let under = scene.logical(p.x);
                    self.bar_w = (self.bar_w * (1.0 - (p.dy / 500.0).clamp(-0.5, 0.5))).clamp(BAR_MIN, BAR_MAX);
                    // What is under the pointer stays there.
                    let right = under + (scene.plot_w - self.bar_w / 2.0 - p.x) / self.bar_w;
                    self.offset = right - scene.count.saturating_sub(1) as f64;
                }
                self.clamp_view(&scene);
            }
            Pointing::Down => {
                if let Some((first, x, y, _)) = self.hands.down
                    && first != p.id
                    && p.touch
                {
                    self.drop_grab();
                    self.hands.pinch = Some((first, p.id, Pt { x, y }, here));
                    self.hands.down = None;
                    return false;
                }
                if p.x < 0.0 || p.x > scene.plot_w || p.y < 0.0 {
                    return false;
                }
                self.hands.down = Some((p.id, p.x, p.y, self.offset));
                if p.touch {
                    self.hover = None;
                }
                if !drawing || self.tool != Tool::Select || !scene.in_plot(p.x, p.y) {
                    return false;
                }
                let tol = if p.touch { TOL_TOUCH } else { TOL_FINE };
                let hit = hit_test(&scene.projected(&self.drawings), here, tol, self.selected.as_deref());
                let Some((id, handle)) = hit else {
                    self.selected = None;
                    return false;
                };
                if let Some(d) = self.drawings.iter().find(|d| d.id == id)
                    && scene.count > 0
                {
                    self.selected = Some(id.clone());
                    self.hands.grab = Some(Grab {
                        id,
                        handle,
                        pointer: p.id,
                        logical: scene.bar_at(p.x),
                        p: scene.main.value(p.y),
                        original: d.points.clone(),
                        moved: false,
                    });
                }
            }
            Pointing::Move => {
                if let Some((a, b, at_a, at_b)) = self.hands.pinch {
                    let (new_a, new_b) = if p.id == a {
                        (here, at_b)
                    } else if p.id == b {
                        (at_a, here)
                    } else {
                        return false;
                    };
                    let apart = |x: Pt, y: Pt| (x.x - y.x).hypot(x.y - y.y).max(1.0);
                    self.bar_w *= apart(new_a, new_b) / apart(at_a, at_b);
                    self.hands.pinch = Some((a, b, new_a, new_b));
                    self.clamp_view(&scene);
                    return false;
                }
                if let Some(mut grab) = self.hands.grab.take() {
                    if grab.pointer == p.id {
                        let anchor = self.anchor_at(&scene, candles, p.x, p.y);
                        let moved = (scene.bar_at(p.x) - grab.logical, scene.main.value(p.y) - grab.p);
                        if let Some(d) = self.drawings.iter_mut().find(|d| d.id == grab.id) {
                            match grab.handle {
                                Some(h) => {
                                    if let (Some(a), Some(point)) = (anchor, d.points.get_mut(h)) {
                                        *point = a;
                                    }
                                }
                                None => {
                                    d.points = grab
                                        .original
                                        .iter()
                                        .map(|a| {
                                            let logical =
                                                crate::engine::drawings::time_to_logical(&scene.times, a.t, scene.step);
                                            Anchor { t: scene.time_at(logical + moved.0), p: a.p + moved.1 }
                                        })
                                        .collect();
                                }
                            }
                            grab.moved = true;
                        }
                    }
                    self.hands.grab = Some(grab);
                    return false;
                }
                if let Some((id, x, _, offset)) = self.hands.down
                    && id == p.id
                    && (p.x - x).abs() > 1.0
                {
                    self.offset = offset - (p.x - x) / self.bar_w;
                    self.clamp_view(&scene);
                }
                if p.mouse {
                    self.hover = (p.x >= 0.0 && p.x <= scene.plot_w && p.y >= 0.0).then_some((p.x, p.y));
                    let preview = scene.in_plot(p.x, p.y).then(|| self.anchor_at(&scene, candles, p.x, p.y)).flatten();
                    if let (Some(pending), Some(at)) = (&mut self.pending, preview) {
                        pending.hover = Some(at);
                    }
                }
            }
            Pointing::Up => {
                if let Some((a, b, ..)) = self.hands.pinch
                    && (p.id == a || p.id == b)
                {
                    self.hands.pinch = None;
                    return false;
                }
                if let Some(grab) = &self.hands.grab
                    && grab.pointer == p.id
                {
                    let moved = grab.moved;
                    self.hands.grab = None;
                    self.hands.down = None;
                    return moved;
                }
                let Some((id, x, y, _)) = self.hands.down.take() else { return false };
                if !drawing || id != p.id || (p.x - x).hypot(p.y - y) > TAP_SLOP {
                    return false;
                }
                if p.touch {
                    self.hover = scene.in_plot(p.x, p.y).then_some((p.x, p.y));
                }
                if self.tool == Tool::Select || !scene.in_plot(p.x, p.y) {
                    return false;
                }
                return self.place(&scene, candles, p.x, p.y, new_id);
            }
            Pointing::Cancel => {
                self.drop_grab();
                self.hands = Hands::default();
            }
            Pointing::Leave => {
                if !self.hands.holding() {
                    self.hover = None;
                    if let Some(pending) = &mut self.pending {
                        pending.hover = None;
                    }
                }
            }
        }
        false
    }

    /// The press was taken away: the drawing goes back.
    fn drop_grab(&mut self) {
        if let Some(grab) = self.hands.grab.take()
            && let Some(d) = self.drawings.iter_mut().find(|d| d.id == grab.id)
        {
            d.points = grab.original;
        }
    }

    /// Places an anchor, as a tap with a drawing tool does. True when that completed a drawing.
    fn place(&mut self, scene: &Scene, candles: &[Candle], x: f64, y: f64, new_id: &str) -> bool {
        let Some(at) = self.anchor_at(scene, candles, x, y) else { return false };
        let Some(pending) = &mut self.pending else { return false };
        pending.points.push(at);
        pending.hover = None;
        if pending.points.len() < pending.kind.points() {
            return false;
        }
        let text = (pending.kind == Kind::Text).then(String::new);
        let d = Drawing { id: new_id.to_owned(), kind: pending.kind, points: pending.points.clone(), text };
        self.selected = Some(d.id.clone());
        self.drawings.push(d);
        self.pending = None;
        self.tool = Tool::Select;
        true
    }
}
