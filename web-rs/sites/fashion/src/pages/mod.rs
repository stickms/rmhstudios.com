//! The site's pages, as `rmh-web` finds them: whole documents written as text, in the frame React's `Layout.tsx` and
//! `shared.tsx` give them.

mod appointments;
mod atelier;
mod collection;
mod collections;
mod copy;
mod frame;
mod home;
mod labels;
mod lookbook;
mod maison;
mod studio;
#[cfg(test)]
mod tests;

use site_ui::Address;
use site_ui::pages::{Answers, Drawn, Head, Kept, PAGE, Page};

const fn page(path: &'static str, route: &'static str, title: &'static str, description: &'static str) -> Page {
    Page { path, route, title, description, kept: Kept::Shortly, script: false, bare: true, ..PAGE }
}

/// A page that reads its query asks for nothing, so that it is drawn for each address: a page with nothing to ask is
/// kept by its path alone.
fn nothing(_: &Address) -> Vec<String> {
    Vec::new()
}

pub static PAGES: &[Page] = &[
    Page {
        draw: |at, _| frame::draw(&at.path, "index", home::draw(&at.path)),
        ..page(
            "/rmh-fashion",
            "brand:fashion/index",
            "RMH Fashion: a wardrobe cut to the one who wears it",
            "The couture house of RMH Studios. Four collections and sixteen looks, every garment cut from the body outward and dressable on a 3D figure you design.",
        )
    },
    Page {
        draw: |at, _| frame::draw(&at.path, "maison", maison::draw(&at.path)),
        ..page(
            "/rmh-fashion/maison",
            "brand:fashion/maison",
            "The Maison — RMH Fashion",
            "A house with three rules: the body first, thickness as the order of dressing, one place for one thing.",
        )
    },
    Page {
        draw: |at, _| frame::draw(&at.path, "plan", collections::draw(&at.path)),
        ..page(
            "/rmh-fashion/collections",
            "brand:fashion/plan",
            "Collections — RMH Fashion",
            "Galerie des Glaces, Petit Trianon, Fêtes de nuit and Orangerie: four collections, sixteen looks.",
        )
    },
    Page { draw: album, ..page("/rmh-fashion/collections/:id", "brand:fashion/album", "RMH Fashion", "") },
    Page {
        draw: |at, _| frame::draw(&at.path, "atelier", atelier::draw(&at.path)),
        ..page(
            "/rmh-fashion/atelier",
            "brand:fashion/atelier",
            "Atelier — RMH Fashion",
            "How a garment is made from a body in six steps: measure, cover, thicken, loft, dress and dye.",
        )
    },
    Page {
        draw: |at, _| frame::draw(&at.path, "studio", studio::draw(at.query("look"))),
        asks: Some(nothing),
        ..page(
            "/rmh-fashion/studio",
            "brand:fashion/studio",
            "Studio — RMH Fashion",
            "The fitting room: a 3D figure you design, the whole wardrobe and every dye. Turn it, dress it, poke it.",
        )
    },
    Page {
        draw: |at, _| frame::draw(&at.path, "lookbook", lookbook::draw(&at.path)),
        ..page(
            "/rmh-fashion/lookbook",
            "brand:fashion/lookbook",
            "Lookbook — RMH Fashion",
            "All sixteen looks from four collections on a light table: a contact sheet with a loupe that reads the layers.",
        )
    },
    Page {
        draw: |at, _| frame::draw(&at.path, "board", appointments::draw(at.query("salon"))),
        asks: Some(nothing),
        ..page(
            "/rmh-fashion/appointments",
            "brand:fashion/appointments",
            "Salons and appointments — RMH Fashion",
            "Three salons and the fitting book: a fitting, a made-to-measure consultation or a studio walkthrough.",
        )
    },
];

/// `/rmh-fashion/collections/:id`. None for an id that is no collection.
fn album(at: &Address, _: &Answers) -> Option<Drawn> {
    let (id, name, scene) = match at.param("id") {
        "galerie-des-glaces" => ("galerie-des-glaces", "Galerie des Glaces", "album-glaces"),
        "petit-trianon" => ("petit-trianon", "Petit Trianon", "album-trianon"),
        "fetes-de-nuit" => ("fetes-de-nuit", "Fêtes de nuit", "album-nuit"),
        "orangerie" => ("orangerie", "Orangerie", "album-orangerie"),
        _ => return None,
    };
    let head = Head {
        title: format!("{name} — RMH Fashion"),
        description: format!("{name}: four looks from RMH Fashion, each dressable on a 3D figure."),
        path: format!("/rmh-fashion/collections/{id}"),
        ..Head::default()
    };
    Some(frame::draw(&at.path, scene, collection::draw(&at.path, id))?.with_head(head))
}
