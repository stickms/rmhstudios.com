//! The light table (`LookbookPage.tsx`): marking frames, walking them with the arrows, and the loupe that reads the
//! layers under it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use brand::{all, document, on, one, set_attr, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::{attr, child, computed, create, focus, set_style};

struct Frame {
    li: Element,
    button: Element,
    /// The loupe's frame count, so that only the latest move is read.
    moved: Cell<u32>,
    lens: RefCell<Option<Element>>,
}

impl Frame {
    fn open(&self) -> Option<Element> {
        if let Some(lens) = self.lens.borrow().clone() {
            return Some(lens);
        }
        let plate = child(&self.button, ".lb-paper .plate")?;
        let (lens, paper, read) =
            (create("span", "lb-lens")?, create("span", "lb-paper lb-paper-zoom")?, create("span", "lb-read fx-caps")?);
        set_attr(&lens, "aria-hidden", Some("true"));
        paper.append_child(&plate.clone_node_with_deep(true).ok()?).ok()?;
        lens.append_child(&paper).ok()?;
        lens.append_child(&read).ok()?;
        self.button.append_child(&lens).ok()?;
        *self.lens.borrow_mut() = Some(lens.clone());
        Some(lens)
    }

    fn close(&self) {
        self.moved.set(self.moved.get() + 1);
        if let Some(lens) = self.lens.borrow_mut().take() {
            lens.remove();
        }
    }

    /// Puts the lens at `(px, py)` of the frame, and reads what is under the window's `(cx, cy)`.
    fn place(self: &Rc<Self>, px: f64, py: f64, cx: f64, cy: f64) {
        let size = self.button.get_bounding_client_rect();
        set_style(&self.li, "--fw", &format!("{}px", size.width()));
        set_style(&self.li, "--fh", &format!("{}px", size.height()));
        set_style(&self.li, "--lx", &format!("{px}px"));
        set_style(&self.li, "--ly", &format!("{py}px"));
        let turn = self.moved.get() + 1;
        self.moved.set(turn);
        let frame = self.clone();
        brand::frame(move |_| {
            if frame.moved.get() == turn {
                frame.read(cx, cy);
            }
        });
    }

    /// Lights the garment under the lens centre and says what it is.
    fn read(&self, cx: f64, cy: f64) {
        let hits = document().elements_from_point(cx as f32, cy as f32);
        let garment = hits.iter().filter_map(|h| h.dyn_into::<Element>().ok()).find_map(|h| {
            h.closest(".lb-lens").ok().flatten()?;
            h.closest("[data-garment]").ok().flatten()
        });
        for lit in within(&self.li, ".lb-lens [data-garment]") {
            set_attr(&lit, "data-lit", None);
        }
        let id = garment.as_ref().map(|g| attr(g, "data-garment")).unwrap_or_default();
        if let Some(garment) = &garment {
            set_attr(garment, "data-lit", Some("true"));
        }
        let reads = attr(&self.button, "data-reads");
        let said = reads.lines().filter_map(|l| l.split_once('\t')).find(|(g, _)| *g == id).map_or("", |(_, s)| s);
        if let Some(read) = child(&self.li, ".lb-read") {
            read.set_text_content(Some(said));
        }
    }
}

pub fn start() {
    let Some(sheet) = one(".lb-sheet") else { return };
    let buttons = Rc::new(within(&sheet, ".lb-plate"));
    let marked: Rc<RefCell<BTreeSet<usize>>> = Rc::default();
    for (i, li) in all(".lb-frame").into_iter().enumerate() {
        let Some(button) = buttons.get(i).cloned() else { return };
        let frame = Rc::new(Frame { li, button: button.clone(), moved: Cell::new(0), lens: RefCell::new(None) });
        on(&button, "click", {
            let (frame, marked) = (frame.clone(), marked.clone());
            move |_| {
                let to = !marked.borrow_mut().remove(&i);
                if to {
                    marked.borrow_mut().insert(i);
                }
                mark(&frame, to);
                count(marked.borrow().len());
            }
        });
        on(&button, "keydown", {
            let buttons = buttons.clone();
            move |e| arrow(&buttons, i, &e)
        });
        on(&button, "pointermove", {
            let frame = frame.clone();
            move |e| {
                let Some(e) = e.dyn_ref::<PointerEvent>() else { return };
                if e.pointer_type() == "touch" || brand::still() || frame.open().is_none() {
                    return;
                }
                let r = frame.button.get_bounding_client_rect();
                let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
                frame.place(x - r.left(), y - r.top(), x, y);
            }
        });
        on(&button, "focus", {
            let frame = frame.clone();
            move |_| {
                let visible = frame.button.matches(":focus-visible").unwrap_or(false);
                if brand::still() || !visible || frame.open().is_none() {
                    return;
                }
                let r = frame.button.get_bounding_client_rect();
                let (x, y) = (r.width() / 2.0, r.height() * 0.36);
                frame.place(x, y, r.left() + x, r.top() + y);
            }
        });
        for event in ["pointerleave", "blur"] {
            let frame = frame.clone();
            on(&button, event, move |_| frame.close());
        }
    }
}

/// The grease-pencil ring and the word, never the ring alone.
fn mark(frame: &Frame, to: bool) {
    set_attr(&frame.li, "data-marked", to.then_some("true"));
    set_attr(&frame.button, "aria-pressed", Some(if to { "true" } else { "false" }));
    for old in within(&frame.li, ".lb-ring, .lb-flag") {
        old.remove();
    }
    if !to {
        return;
    }
    let copy = |template: &str, into: &Element| {
        let holder = create("span", "")?;
        holder.set_inner_html(&one(template)?.inner_html());
        holder.first_element_child().inspect(|made| {
            let _ = into.prepend_with_node_1(made);
        })
    };
    // The ring goes after the paper, under the lens.
    if let (Some(paper), Some(ring)) = (child(&frame.button, ".lb-paper"), copy("template[data-ring]", &frame.button)) {
        let _ = paper.after_with_node_1(&ring);
    }
    if let Some(acts) = child(&frame.li, ".lb-acts") {
        copy("template[data-flag]", &acts);
    }
}

fn count(marked: usize) {
    if let Some(line) = one(".lb-count") {
        let text = attr(&line, "data-count")
            .replace("{{n}}", &marked.to_string())
            .replace("{{total}}", &attr(&line, "data-total"));
        line.set_text_content(Some(&text));
    }
}

/// Arrow keys walk the frames in reading order, row by row.
fn arrow(buttons: &[Element], at: usize, e: &web_sys::Event) {
    let Some(key) = e.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
    let Some(here) = buttons.get(at) else { return };
    let rtl = computed(here, "direction") == "rtl";
    let cols = here.closest(".lb-strip").ok().flatten();
    let cols = cols.map_or(1, |s| computed(&s, "grid-template-columns").split(' ').count()) as isize;
    let step = match key.as_str() {
        "ArrowLeft" => {
            if rtl {
                1
            } else {
                -1
            }
        }
        "ArrowRight" => {
            if rtl {
                -1
            } else {
                1
            }
        }
        "ArrowUp" => -cols,
        "ArrowDown" => cols,
        "Home" => -(at as isize),
        "End" => buttons.len() as isize,
        _ => return,
    };
    let to = (at as isize + step).clamp(0, buttons.len() as isize - 1) as usize;
    if to != at
        && let Some(button) = buttons.get(to)
    {
        e.prevent_default();
        focus(button);
    }
}
