//! The window manager's screen and its drags (`os/Window.tsx`).

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::icons::icon;
use super::msg::{Drag, Msg};
use super::titles::app_title;
use crate::apps::{self, State};
use crate::engine::os::{Rect, Snap, Win};

const SNAP_EDGE: f64 = 6.0;
const EDGES: [&str; 8] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/// A window being moved or sized.
pub struct Grab {
    win: u32,
    at: (f64, f64),
    rect: Rect,
    /// Maximised or snapped, until the pointer pulls it out.
    held: bool,
    moved: bool,
}

impl Grab {
    pub fn begin(win: &Win, drag: &Drag) -> Self {
        let held = win.max || win.snap.is_some();
        Self { win: win.id, at: (drag.x(), drag.y()), rect: win.rect, held, moved: false }
    }

    /// The title bar is drawn along. True once a release has snapped or maximised it.
    pub fn title(grab: &mut Option<Self>, id: u32, drag: &Drag, desk: &mut Desk) -> bool {
        let (width, height) = (desk.width, desk.desk_height());
        if drag.phase == "down" {
            *grab = desk.os.win(id).filter(|_| !desk.compact()).map(|w| Self::begin(w, drag));
            return false;
        }
        let Some(g) = grab.as_mut().filter(|g| g.win == id) else { return false };
        let (dx, dy) = (drag.x() - g.at.0, drag.y() - g.at.1);
        let next = if drag.y() <= SNAP_EDGE {
            Some(Snap::Max)
        } else if drag.x() <= SNAP_EDGE {
            Some(Snap::Left)
        } else if drag.x() >= width - SNAP_EDGE {
            Some(Snap::Right)
        } else {
            None
        };
        if drag.phase == "move" {
            if !g.moved && dx.hypot(dy) < 4.0 {
                return false;
            }
            g.moved = true;
            if g.held {
                // Pulled out under the pointer, held at the same fraction of the title bar.
                let fraction = g.at.0 / width;
                g.rect.x = drag.x() - g.rect.w * fraction;
                g.rect.y = (drag.y() - 14.0).max(0.0);
                g.held = false;
            }
            desk.os.snap_preview = next;
            let rect = g.rect;
            if let Some(w) = desk.os.win_mut(id) {
                (w.max, w.snap) = (false, None);
                w.rect.x = (rect.x + dx).max(80.0 - rect.w).min(width - 80.0);
                w.rect.y = (rect.y + dy).max(0.0).min(height - 30.0);
                (w.rect.w, w.rect.h) = (rect.w, rect.h);
            }
            return false;
        }
        let moved = g.moved;
        *grab = None;
        desk.os.snap_preview = None;
        let Some(w) = desk.os.win(id).filter(|_| moved) else { return false };
        let rect = w.rect;
        let resizable = w.app.def().resizable;
        desk.os.set_rect(id, rect);
        if let Some(snap) = next.filter(|_| resizable) {
            desk.os.set_snap(id, Some(snap));
            return true;
        }
        false
    }

    /// An edge or a corner is drawn along.
    pub fn resize(grab: &mut Option<Self>, id: u32, edges: &str, drag: &Drag, desk: &mut Desk) {
        let (width, height) = (desk.width, desk.desk_height());
        if drag.phase == "down" {
            desk.os.focus(Some(id));
            *grab = desk.os.win(id).map(|w| Self::begin(w, drag));
            return;
        }
        let Some(g) = grab.as_ref().filter(|g| g.win == id) else { return };
        let (dx, dy) = (drag.x() - g.at.0, drag.y() - g.at.1);
        let start = g.rect;
        let Some(w) = desk.os.win_mut(id) else { return };
        let (least_w, least_h) = w.app.def().least;
        let mut out = start;
        if edges.contains('e') {
            out.w = (start.w + dx).max(least_w).min(width - start.x);
        }
        if edges.contains('s') {
            out.h = (start.h + dy).max(least_h).min(height - start.y);
        }
        if edges.contains('w') {
            let wide = (start.w - dx).max(least_w);
            out.x = (start.x + (start.w - wide)).max(0.0);
            out.w = start.x + start.w - out.x;
        }
        if edges.contains('n') {
            let tall = (start.h - dy).max(least_h);
            out.y = (start.y + (start.h - tall)).max(0.0);
            out.h = start.y + start.h - out.y;
        }
        w.rect = out;
        if drag.phase == "up" {
            *grab = None;
            desk.os.set_rect(id, out);
        }
    }
}

/// The layer above the desktop: the snap preview and the windows.
pub fn layer(desk: &Desk, states: &[(u32, State)]) -> Html {
    let peek = if desk.os.peek { "ds-os-windows ds-os-windows--peek" } else { "ds-os-windows" };
    html! {
        div class=(peek) data-key="windows" style="bottom:var(--ds-tb)" {
            @if let Some(snap) = desk.os.snap_preview {
                @let side = match snap { Snap::Left => "left", Snap::Right => "right", Snap::Max => "max" };
                div class={ "ds-snap-preview ds-snap-preview--" (side) } aria-hidden="true" {}
            }
            @for (id, state) in states {
                @if let Some(win) = desk.os.win(*id) {
                    (window(desk, win, state))
                }
            }
        }
    }
}

fn window(desk: &Desk, win: &Win, state: &State) -> Html {
    let t = desk.words();
    let def = win.app.def();
    let id = win.id;
    let compact = desk.compact();
    let active = desk.os.active == Some(id);
    let title = win.title.clone().unwrap_or_else(|| app_title(t, win.app).to_owned());
    let maximised = compact || win.max;
    let snapped = win.snap.filter(|_| !maximised);
    let resizable = def.resizable && !maximised && snapped.is_none() && !compact;
    let flags = [
        (active, " ds-os-win--active"),
        (maximised, " ds-os-win--max"),
        (snapped == Some(Snap::Left), " ds-os-win--snap-left"),
        (snapped == Some(Snap::Right), " ds-os-win--snap-right"),
        (compact, " ds-os-win--compact"),
        (win.min, " ds-os-win--min"),
    ];
    let mut class = String::from("ds-os-win");
    flags.iter().filter(|f| f.0).for_each(|f| class.push_str(f.1));
    let style = if maximised || snapped.is_some() {
        format!("z-index:{}", win.z)
    } else {
        let r = win.rect;
        let px = |n: f64| kit::js::short(n);
        format!("z-index:{};left:{}px;top:{}px;width:{}px;height:{}px", win.z, px(r.x), px(r.y), px(r.w), px(r.h))
    };
    let heading = format!("ds-win-{id}");
    let glass = if active { "window glass active" } else { "window glass" };
    let bar = if active { "title-bar active" } else { "title-bar" };
    let body = if def.flush { "ds-os-body ds-os-body--flush" } else { "ds-os-body" };
    let restored = win.max || win.snap.is_some();
    html! {
        div class=(class) data-key={ "w" (id) } role="dialog" aria-modal="false" aria-labelledby=(heading) tabindex="-1"
            data-app=(def.name) style=(style) data-down=(kit::act(&Msg::Focus(id)))
            aria-hidden=[win.min.then_some("true")] inert[win.min] {
            div class="win7 ds-win-frame" aria-hidden="true" { div class=(glass) {} }
            div class="win7 ds-os-head" {
                div class=(bar) data-drag=(kit::act(&Msg::TitleDrag(id, Drag::default()))) data-drag-all
                    data-twice=(kit::act(&Msg::TitleTwice(id))) {
                    div class="title-bar-text ds-os-title" { (icon(def.icon, 16)) h2 id=(heading) { (title) } }
                    div class="title-bar-controls" {
                        button type="button" class="is-minimize" aria-label=(t.s("win-minimize", "Minimize window"))
                            data-do=(kit::act(&Msg::Minimize(id))) {}
                        @if !compact && def.resizable {
                            button type="button" class={ (if restored { "is-restore" } else { "is-maximize" }) }
                                aria-label=(if restored {
                                    t.s("win-restore", "Restore window")
                                } else {
                                    t.s("win-maximize", "Maximize window")
                                })
                                data-do=(kit::act(&Msg::Maximize(id))) {}
                        }
                        button type="button" class="is-close" aria-label=(t.s("win-close", "Close window"))
                            data-do=(kit::act(&Msg::Close(id))) {}
                    }
                }
            }
            div class=(body) { (apps::view(state, desk, win)) }
            @if resizable {
                @for edge in EDGES {
                    div class={ "ds-os-resize ds-os-resize--" (edge) } aria-hidden="true" data-drag-all
                        data-drag=(kit::act(&Msg::Resize(id, edge.to_owned(), Drag::default()))) {}
                }
            }
        }
    }
}
