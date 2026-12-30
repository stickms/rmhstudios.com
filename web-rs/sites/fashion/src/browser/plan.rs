//! The walk on the plan draws as the plan is scrolled past (`CollectionsPage.tsx`).

use brand::{one, passive, set_attr, window};

use super::{coalesced, viewport};

pub fn start() {
    let (Some(frame), Some(path)) = (one(".pl-frame"), one("#pl-walk-mask path")) else { return };
    if brand::still() {
        return;
    }
    let draw = move || {
        let r = frame.get_bounding_client_rect();
        let p = ((viewport().1 * 0.62 - r.top()) / (r.height() * 0.95)).clamp(0.16, 1.0);
        set_attr(&path, "stroke-dashoffset", Some(&(1.0 - p).to_string()));
    };
    draw();
    let draw = coalesced(draw);
    passive(&window(), "scroll", move |_| draw());
}
