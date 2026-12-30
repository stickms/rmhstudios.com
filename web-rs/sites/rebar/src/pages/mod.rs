//! The restaurant's pages, as `rmh-web` finds them.

mod cellar;
mod course;
mod house;
mod index;
mod kitchen;
mod menu;
mod private_dining;
mod reservations;
mod rooms;
mod visit;

use site_ui::pages::{Kept, PAGE, Page};

pub static PAGES: &[Page] = &[
    Page {
        path: "/rebar-rutabaga",
        route: "brand:rebar/index",
        title: "Rebar & Rutabaga | Nine spherified courses in a Göteborg rebar foundry",
        description: "Molecular gastronomy in a decommissioned 1963 rebar foundry. Nine courses, every one a sphere, under twenty-four bulbs at nine per cent. Two stars.",
        kept: Kept::Shortly,
        bare: true,
        draw: index::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/menu",
        route: "brand:rebar/menu",
        title: "The menu — Rebar & Rutabaga",
        description: "Nine courses, every one set into a sphere: birch-sap caviar to a 400-day rutabaga to gravel you can eat. 1,450 kronor; wine pairing 950, juice 650.",
        kept: Kept::Shortly,
        bare: true,
        draw: menu::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/menu/:course",
        route: "brand:rebar/course",
        title: "Rebar & Rutabaga",
        description: "One of nine spherified courses at Rebar & Rutabaga.",
        kept: Kept::Shortly,
        bare: true,
        draw: course::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/kitchen",
        route: "brand:rebar/kitchen",
        title: "The kitchen — Rebar & Rutabaga",
        description: "Six ways to set a liquid into a sphere, the brigade that does it nine times a guest, and the producers who send what goes in.",
        kept: Kept::Shortly,
        bare: true,
        draw: kitchen::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/rooms",
        route: "brand:rebar/rooms",
        title: "The rooms — Rebar & Rutabaga",
        description: "The weighbridge, the foundry hall under twenty-four bulbs at nine per cent, the calcium bath behind glass and the pattern shop.",
        kept: Kept::Shortly,
        bare: true,
        draw: rooms::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/private-dining",
        route: "brand:rebar/private",
        title: "Private dining — Rebar & Rutabaga",
        description: "The pattern shop seats ten at one steel table; the whole foundry hall seats twenty-two on Tuesdays, when the room is otherwise dark.",
        kept: Kept::Shortly,
        bare: true,
        draw: private_dining::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/cellar",
        route: "brand:rebar/cellar",
        title: "The cellar — Rebar & Rutabaga",
        description: "Eight pours for nine courses, a juice pairing pressed in the kitchen, and 1,400 bottles kept at 11 °C in the foundry’s old oil store.",
        kept: Kept::Shortly,
        bare: true,
        draw: cellar::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/house",
        route: "brand:rebar/house",
        title: "The house — Rebar & Rutabaga",
        description: "A 1963 rebar foundry in Göteborg that bent steel for thirty-five years, now a two-star kitchen that sets every course into a sphere.",
        kept: Kept::Shortly,
        bare: true,
        draw: house::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/visit",
        route: "brand:rebar/visit",
        title: "Visit — Rebar & Rutabaga",
        description: "Verkstadsgatan 4, Göteborg. How to find the foundry, when the doors open, what to wear, and what the room asks of you.",
        kept: Kept::Shortly,
        bare: true,
        draw: visit::draw,
        ..PAGE
    },
    Page {
        path: "/rebar-rutabaga/reservations",
        route: "brand:rebar/reservations",
        title: "Reservations — Rebar & Rutabaga",
        description: "Take a table: two seatings a night, Wednesday to Saturday, 1,450 kronor a guest. Bookings open on the first of each month for the month after next.",
        kept: Kept::Shortly,
        bare: true,
        draw: reservations::draw,
        ..PAGE
    },
];
