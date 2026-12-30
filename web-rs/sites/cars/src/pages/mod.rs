//! The site's pages, as `rmh-web` finds them. `/rmh-cars/ride` and `/rmh-cars/drive` are live apps and stay React's.

mod fares;
mod frame;
mod heritage;
mod home;
mod model;
mod ownership;
mod parts;
mod rideshare;
mod safety;
mod showroom;

use leptos::prelude::*;
use site_ui::pages::{Drawn, Head, Kept, PAGE, drawn};
use site_ui::{Address, Page};

use crate::data;

/// What each of these pages is, but for its words and its drawing.
const OF_CARS: Page = Page { kept: Kept::Shortly, bare: true, script: false, ..PAGE };

fn shell(address: &Address, page: AnyView) -> Option<Drawn> {
    drawn(frame::frame(&address.path, page))
}

/// The head of each model's page (`MODEL_HEAD` in `lib/rmh-cars/site.ts`).
const MODEL_HEAD: [(&str, &str); 7] = [
    ("RMH-X, the hackney of the Mews", "The everyday five-door: four seats, the shape the whole fleet is drawn from."),
    ("RMH-Comfort, the brougham", "A long-wheelbase saloon with the cabin set back and a real boot."),
    ("RMH-Black, the state landau", "The executive saloon: the longest bonnet in the fleet under the lowest roof."),
    ("RMH-Green, the Hummingbird", "A one-box battery electric whose cabin starts at the nose."),
    ("RMH-XL, the charabanc", "Three rows and six seats under the tallest roof on the road fleet."),
    ("RMH-Bike, the dandy horse", "A pedal-assist e-bike for one, the smallest body in the Mews."),
    ("RMH-Heli, the balloon", "A five-blade helicopter transfer: the one member of the Mews that leaves the road."),
];

pub static PAGES: &[Page] = &[
    Page {
        path: "/rmh-cars",
        route: "brand:cars/index",
        title: "RMH Cars: the Royal Mews",
        description: "Seven coachbuilt bodies, one rideshare. Tour the showroom, read the tariff, request a ride or drive for RMH.",
        draw: |address, _| shell(address, home::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/models",
        route: "brand:cars/models",
        title: "The showroom | RMH Cars",
        description: "All seven bodies of the RMH fleet, turnable in 3D and drawn to one scale, from the e-bike to the helicopter.",
        draw: |address, _| shell(address, showroom::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/models/:model",
        route: "brand:cars/model",
        title: "The showroom | RMH Cars",
        description: "All seven bodies of the RMH fleet, turnable in 3D and drawn to one scale, from the e-bike to the helicopter.",
        draw: |address, _| {
            let index = data::index_of(address.param("model"))?;
            let (title, description) = MODEL_HEAD[index];
            let head = Head {
                title: format!("{title} | RMH Cars"),
                description: description.to_owned(),
                path: address.path.to_string(),
                ..Head::default()
            };
            shell(address, model::page(index)).map(|page| page.with_head(head))
        },
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/rideshare",
        route: "brand:cars/rideshare",
        title: "Rideshare, the hire coach | RMH Cars",
        description: "Seven ride classes, an upfront fare and a vetted driver. Request a ride or drive.",
        draw: |address, _| shell(address, rideshare::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/fares",
        route: "brand:cars/fares",
        title: "The tariff | RMH Cars",
        description: "Every fare is $2.50 flag-fall, $1.20 a kilometre and $0.22 a minute, times the class.",
        draw: |address, _| shell(address, fares::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/safety",
        route: "brand:cars/safety",
        title: "Safety on the road | RMH Cars",
        description: "Reports within 30 days, two-way blocks, a chat that closes itself and vetted drivers.",
        draw: |address, _| shell(address, safety::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/ownership",
        route: "brand:cars/ownership",
        title: "Ownership and service | RMH Cars",
        description: "What a driver’s own car needs to join the Mews, what it earns, and the care that keeps it there.",
        draw: |address, _| shell(address, ownership::page()),
        ..OF_CARS
    },
    Page {
        path: "/rmh-cars/heritage",
        route: "brand:cars/heritage",
        title: "From coach-house to kerb | RMH Cars",
        description: "The carriages each model descends from, and the words they left behind.",
        draw: |address, _| shell(address, heritage::page()),
        ..OF_CARS
    },
];

#[cfg(test)]
mod tests {
    use site_ui::Address;
    use site_ui::i18n::Locale;
    use site_ui::pages::Answers;

    use super::*;

    fn draw(pattern: &str, path: &str) -> Option<(u16, String, Option<String>)> {
        let page = PAGES.iter().find(|page| page.path == pattern)?;
        let address = Address::matched(page.path, path, None)?;
        Owner::new().with(|| {
            provide_context(Locale::ENGLISH);
            let drawn = (page.draw)(&address, &Answers::default())?;
            Some((drawn.status, drawn.view.to_html(), drawn.head.map(|head| head.title)))
        })
    }

    #[test]
    fn every_page_draws_and_no_other_model() {
        let models = crate::data::BODIES
            .iter()
            .map(|body| ("/rmh-cars/models/:model", format!("/rmh-cars/models/{}", body.slug)));
        let pages = PAGES.iter().filter(|page| !page.path.contains(':')).map(|page| (page.path, page.path.to_owned()));
        for (pattern, path) in pages.chain(models) {
            let Some((status, html, _)) = draw(pattern, &path) else { panic!("{path} draws") };
            assert_eq!(status, 200);
            assert!(html.contains("rmhc-root"), "{path}");
            if let Ok(folder) = std::env::var("CARS_DUMP") {
                let name = path.trim_start_matches("/rmh-cars").trim_start_matches('/').replace("models/", "model-");
                let name = if name.is_empty() { "index".to_owned() } else { name };
                let _ = std::fs::write(format!("{folder}/{name}.html"), html);
            }
        }
        assert!(draw("/rmh-cars/models/:model", "/rmh-cars/models/barge").is_none());
    }
}
