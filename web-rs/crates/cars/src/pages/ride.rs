//! /rmh-cars/ride, the rider app. A visitor is asked to sign in.

use leptos::prelude::*;
use site_ui::Page;
use site_ui::pages::{Answers, Head, PAGE, drawn};
use site_ui::viewer::Viewer;

use super::shell::{boot, frame, map_src};
use crate::app::state::{RideBoot, Rider};
use crate::app::types::{Places, Rides};

const TITLE: &str = "Request a ride | RMH Cars";
const DESCRIPTION: &str =
    "Set a pickup and a drop-off, then ask for a ride with RMH Cars now or schedule one for later.";

pub static PAGES: &[Page] = &[Page {
    path: "/rmh-cars/ride",
    route: "/rmh-cars/ride",
    title: TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["cars_ride", "cars_shell"],
    member_asks: Some(|_| vec!["/api/rideshare/rides?scope=mine".into(), "/api/rideshare/places".into()]),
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
    let mut from = RideBoot { user, map: map_src(answers), ..RideBoot::default() };
    if from.user.is_some() {
        from.rides = answers.found::<Rides>(0)?.rides;
        // A failed read of the places leaves none, as React's page does.
        from.places = answers.found::<Places>(1).unwrap_or_default().list();
    }
    let app = crate::app::ride::view(Rider::new(from.clone()));
    Some(frame(
        view! {
            <div data-cars-app="ride" style="display:contents">{app}</div>
            {boot(&from)}
        }
        .into_any(),
    ))
}
