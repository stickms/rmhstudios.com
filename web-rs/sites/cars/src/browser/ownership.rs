//! The service book's tabs and the class sorter (`OwnershipPage.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{all, one, set_attr};

use super::{attr, controls, first, last_text, text};
use crate::data::{self, BODIES};

pub fn start() {
    controls::tabs("book", |id| {
        for panel in all(".ow-pagebody") {
            set_attr(&panel, "hidden", (panel.id() != format!("ow-panel-{id}")).then_some(""));
        }
    });
    let seats = Rc::new(Cell::new(4usize));
    let kind = Rc::new(RefCell::new(String::from("petrol")));
    let sort: Rc<dyn Fn()> = {
        let (seats, kind) = (seats.clone(), kind.clone());
        Rc::new(move || {
            let Some(table) = one(".ow-table") else { return };
            for row in all(".ow-table tbody tr") {
                let slug = attr(&row, "data-slug");
                let Some(body) = data::index_of(&slug).and_then(|i| BODIES.get(i)) else { continue };
                let ok = data::fits(body.slug, body.seats, &kind.borrow(), seats.get());
                set_attr(&row, "data-fit", Some(if ok { "yes" } else { "no" }));
                if let Some(mark) = first(&row, ".ow-fit-mark") {
                    text(&mark, if ok { "✓" } else { "✗" });
                }
                if let Some(cell) = first(&row, ".ow-fit") {
                    last_text(&cell, &attr(&table, if ok { "data-fits" } else { "data-fits-not" }));
                }
            }
        })
    };
    controls::tabs("seats", {
        let sort = sort.clone();
        move |id| {
            seats.set(id.parse().unwrap_or(4));
            sort();
        }
    });
    controls::tabs("kind", move |id| {
        id.clone_into(&mut kind.borrow_mut());
        sort();
    });
}
