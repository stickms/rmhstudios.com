//! /rmh-cars/drive, the driver's application and cockpit. A visitor is asked to sign in.

use leptos::prelude::*;
use site_ui::Page;
use site_ui::pages::{Answers, Head, PAGE, drawn};
use site_ui::viewer::Viewer;

use super::shell::{boot, frame, map_src};
use crate::app::state::{Cockpit, DriveBoot};
use crate::app::types::{DriverAnswer, Rides};

const TITLE: &str = "Drive with RMH | RMH Cars";
const DESCRIPTION: &str =
    "Apply to drive for RMH Cars. A reviewer checks your details and licence before your first ride.";

pub static PAGES: &[Page] = &[Page {
    path: "/rmh-cars/drive",
    route: "/rmh-cars/drive",
    title: TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["cars_drive", "cars_shell"],
    member_asks: Some(|_| {
        vec![
            "/api/rideshare/driver".into(),
            "/api/rideshare/rides?scope=available".into(),
            "/api/rideshare/rides?scope=driving".into(),
        ]
    }),
    data: Some("cars-map"),
    draw: |address, answers| {
        let head = Head {
            title: TITLE.into(),
            description: DESCRIPTION.into(),
            path: address.path.to_string(),
            no_canonical: true,
            ..Head::default()
        };
        Some(drawn(draw(answers)?)?.with_head(head))
    },
    ..PAGE
}];

fn draw(answers: &Answers) -> Option<AnyView> {
    let viewer = expect_context::<StoredValue<Viewer>>();
    let user = viewer.with_value(|v| v.user.as_ref().map(|u| u.id.clone()));
    let mut from = DriveBoot { user, map: map_src(answers), ..DriveBoot::default() };
    if from.user.is_some() {
        from.driver = answers.found::<DriverAnswer>(0)?.driver;
        // Only an approved driver is listed anything, and the browser asks again if these did not come.
        if from.driver.as_ref().is_some_and(|d| d.status == "APPROVED") {
            from.available = answers.found::<Rides>(1).map(|r| r.rides);
            from.driving = answers.found::<Rides>(2).map(|r| r.rides);
        }
    }
    let app = crate::app::drive::view(Cockpit::new(from.clone()));
    Some(frame(
        view! {
            <div data-cars-app="drive" style="display:contents">{app}</div>
            {boot(&from)}
        }
        .into_any(),
    ))
}
