//! The album sheets (`CollectionPage.tsx`): each slides in once, and a row of the ladder lights its garment on the
//! plate.

use std::rc::Rc;

use brand::{all, on, set_attr, within};

use super::enter;

pub fn start() {
    for sheet in all(".al-sheet") {
        enter(&sheet, 0.9, "0px 0px -12% 0px");
        // The rows and the plate's garments are in the same order, innermost first.
        let layers = Rc::new(within(&sheet, ".plate [data-garment]"));
        for (i, row) in within(&sheet, ".al-ladder tr").into_iter().enumerate() {
            let light = {
                let layers = layers.clone();
                Rc::new(move |hot: bool| {
                    for (j, layer) in layers.iter().enumerate() {
                        let opacity = if i == j { "1" } else { "0.22" };
                        let style = hot.then(|| format!("opacity:{opacity};transition:opacity 160ms"));
                        set_attr(layer, "style", style.as_deref());
                    }
                })
            };
            on(&row, "mouseenter", {
                let light = light.clone();
                move |_| light(true)
            });
            on(&row, "mouseleave", move |_| light(false));
        }
    }
}
