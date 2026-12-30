//! The cutting mat (`AtelierPage.tsx`): the step crossing the middle of the screen sets the panel's worksheet, and the
//! last step's dyes change its plate.

use std::cell::Cell;
use std::rc::Rc;

use brand::{all, on, one, set_attr};

use super::{attr, child};

pub fn start() {
    let Some(root) = one(".at") else { return };
    let steps = Rc::new(all(".at-step"));
    let Some(panel) = one(".at-panel .at-ws") else { return };
    let active = Rc::new(Cell::new(0));
    // The panel shows the plate and caption of one step's own worksheet. The chalk marks are the same on every step:
    // the sheet shows those of `data-step`.
    let show = {
        let (steps, active) = (steps.clone(), active.clone());
        Rc::new(move || {
            let i: usize = active.get();
            let Some(step) = steps.get(i) else { return };
            set_attr(&panel, "data-step", Some(&i.to_string()));
            if let (Some(from), Some(to)) = (child(step, ".at-inline .at-paper"), child(&panel, ".at-paper")) {
                to.set_inner_html(&from.inner_html());
            }
            if let (Some(from), Some(to)) = (child(step, ".at-inline .at-cap"), child(&panel, ".at-cap")) {
                to.set_text_content(from.text_content().as_deref());
            }
        })
    };
    brand::observe(&steps, "-48% 0px -48% 0px", {
        let (steps, active, root, show) = (steps.clone(), active.clone(), root.clone(), show.clone());
        move |element, seen| {
            let Ok(i) = attr(&element, "data-step-i").parse::<usize>() else { return };
            if !seen || i == active.get() {
                return;
            }
            active.set(i);
            set_attr(&root, "data-active", Some(&i.to_string()));
            for (j, step) in steps.iter().enumerate() {
                set_attr(step, "data-on", (i == j).then_some("true"));
            }
            show();
        }
    });
    let buttons = Rc::new(all(".at-dye"));
    for (k, button) in buttons.iter().enumerate() {
        let (buttons, steps, active, show) = (buttons.clone(), steps.clone(), active.clone(), show.clone());
        on(button, "click", move |_| {
            for (j, other) in buttons.iter().enumerate() {
                set_attr(other, "aria-pressed", Some(if j == k { "true" } else { "false" }));
            }
            let dyed = one(&format!("template[data-dye=\"{k}\"]"));
            let last = steps.last().and_then(|step| child(step, ".at-inline .at-paper"));
            if let (Some(dyed), Some(paper)) = (dyed, last) {
                paper.set_inner_html(&dyed.inner_html());
                if active.get() == steps.len() - 1 {
                    show();
                }
            }
        });
    }
}
