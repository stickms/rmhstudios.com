//! What the apps hold.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::types::{Driver, Earnings, Place, Ride};

/// One address field (`LocationSearch`).
#[derive(Clone, Copy)]
pub struct Search {
    /// `pickup`, `dropoff` or `place`: what its `data-act`s name.
    pub name: &'static str,
    pub value: RwSignal<Option<Place>>,
    pub query: RwSignal<String>,
    pub results: RwSignal<Vec<Place>>,
    pub loading: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub locating: RwSignal<bool>,
    pub open: RwSignal<bool>,
    /// Latest wins.
    pub turn: RwSignal<u32>,
}

impl Search {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            value: RwSignal::new(None),
            query: RwSignal::default(),
            results: RwSignal::default(),
            loading: RwSignal::new(false),
            error: RwSignal::new(None),
            locating: RwSignal::new(false),
            open: RwSignal::new(false),
            turn: RwSignal::new(0),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sharing {
    Idle,
    On,
    Denied,
    Unavailable,
}

/// `ActiveRidePanel`: the trip in flight.
#[derive(Clone, Copy)]
pub struct Live {
    /// The ride the panel is for.
    pub focus: RwSignal<Option<String>>,
    pub ride: RwSignal<Option<Ride>>,
    pub driving: RwSignal<bool>,
    pub loading: RwSignal<bool>,
    pub busy: RwSignal<bool>,
    /// The stars being sent.
    pub rating: RwSignal<Option<u8>>,
    pub hover: RwSignal<u8>,
    pub sharing: RwSignal<Sharing>,
    pub draft: RwSignal<String>,
    pub sending: RwSignal<bool>,
    pub tip: RwSignal<Option<f64>>,
    pub custom: RwSignal<String>,
    pub tipping: RwSignal<bool>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            focus: RwSignal::new(None),
            ride: RwSignal::new(None),
            driving: RwSignal::new(false),
            loading: RwSignal::new(true),
            busy: RwSignal::new(false),
            rating: RwSignal::new(None),
            hover: RwSignal::new(0),
            sharing: RwSignal::new(Sharing::Idle),
            draft: RwSignal::default(),
            sending: RwSignal::new(false),
            tip: RwSignal::new(None),
            custom: RwSignal::default(),
            tipping: RwSignal::new(false),
        }
    }
}

/// What the server leaves for the browser to draw the rider app from.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct RideBoot {
    /// None for a visitor.
    pub user: Option<String>,
    pub rides: Vec<Ride>,
    pub places: Vec<Place>,
    /// The map widget's address.
    pub map: Option<String>,
}

#[derive(Clone, Copy)]
pub struct Rider {
    pub user: StoredValue<Option<String>>,
    pub rides: RwSignal<Vec<Ride>>,
    pub loading_rides: RwSignal<bool>,
    pub places: RwSignal<Vec<Place>>,
    pub pickup: Search,
    pub dropoff: Search,
    pub class: RwSignal<String>,
    pub notes: RwSignal<String>,
    pub scheduling: RwSignal<bool>,
    pub scheduled_for: RwSignal<String>,
    /// The earliest the picker takes.
    pub min_time: RwSignal<String>,
    /// Road distance in metres and driving time in seconds.
    pub route: RwSignal<Option<(f64, f64)>>,
    pub routing: RwSignal<bool>,
    pub submitting: RwSignal<bool>,
    /// The fare figure as it rolls.
    pub shown: RwSignal<f64>,
    pub live: Live,
    pub adding: RwSignal<bool>,
    pub place_name: RwSignal<String>,
    pub place: Search,
    pub saving: RwSignal<bool>,
}

pub const ACTIVE: [&str; 3] = ["REQUESTED", "ACCEPTED", "IN_PROGRESS"];

impl Rider {
    pub fn new(boot: RideBoot) -> Self {
        let live = Live::default();
        live.focus.set(boot.rides.iter().find(|r| ACTIVE.contains(&r.status.as_str())).map(|r| r.id.clone()));
        Self {
            user: StoredValue::new(boot.user),
            rides: RwSignal::new(boot.rides),
            loading_rides: RwSignal::new(false),
            places: RwSignal::new(boot.places),
            pickup: Search::new("pickup"),
            dropoff: Search::new("dropoff"),
            class: RwSignal::new("RMH_X".into()),
            notes: RwSignal::default(),
            scheduling: RwSignal::new(false),
            scheduled_for: RwSignal::default(),
            min_time: RwSignal::default(),
            route: RwSignal::new(None),
            routing: RwSignal::new(false),
            submitting: RwSignal::new(false),
            shown: RwSignal::new(0.0),
            live,
            adding: RwSignal::new(false),
            place_name: RwSignal::default(),
            place: Search::new("place"),
            saving: RwSignal::new(false),
        }
    }

    pub fn search(self, name: &str) -> Search {
        match name {
            "pickup" => self.pickup,
            "dropoff" => self.dropoff,
            _ => self.place,
        }
    }
}

/// The same for the driver app.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct DriveBoot {
    pub user: Option<String>,
    pub driver: Option<Driver>,
    /// The open requests and the driver's own trips, for an approved driver. None when they did not come.
    pub available: Option<Vec<Ride>>,
    pub driving: Option<Vec<Ride>>,
    pub map: Option<String>,
}

/// The application's fields, in the order of the form.
pub const FIELDS: [&str; 7] =
    ["vehicleMake", "vehicleModel", "vehicleYear", "vehicleColor", "licensePlate", "licenseNumber", "seats"];

#[derive(Clone, Copy)]
pub struct Cockpit {
    pub user: StoredValue<Option<String>>,
    pub driver: RwSignal<Option<Driver>>,
    pub available: RwSignal<Vec<Ride>>,
    pub driving: RwSignal<Vec<Ride>>,
    pub loading: RwSignal<bool>,
    pub link_ok: RwSignal<bool>,
    pub busy: RwSignal<Option<String>>,
    pub online: RwSignal<bool>,
    pub toggling: RwSignal<bool>,
    pub live: Live,
    pub earnings: RwSignal<Option<Earnings>>,
    pub earnings_loading: RwSignal<bool>,
    pub take_home: RwSignal<f64>,
    pub form: [RwSignal<String>; 7],
    pub class: RwSignal<String>,
    pub submitting: RwSignal<bool>,
}

impl Cockpit {
    pub fn new(boot: DriveBoot) -> Self {
        let live = Live::default();
        live.focus.set(boot.driving.as_ref().and_then(|rides| rides.first()).map(|r| r.id.clone()));
        let rejected = boot.driver.as_ref().filter(|d| d.status == "REJECTED");
        let form = std::array::from_fn(|at| {
            RwSignal::new(match (rejected, at) {
                (Some(d), 0) => d.vehicle_make.clone(),
                (Some(d), 1) => d.vehicle_model.clone(),
                (Some(d), 2) => d.vehicle_year.to_string(),
                (Some(d), 3) => d.vehicle_color.clone(),
                (Some(d), 4) => d.license_plate.clone(),
                (Some(d), 6) => d.seats.to_string(),
                (None, 6) => "4".into(),
                _ => String::new(),
            })
        });
        let class = rejected.map(|d| d.vehicle_class.clone()).filter(|c| !c.is_empty());
        Self {
            user: StoredValue::new(boot.user),
            online: RwSignal::new(boot.driver.as_ref().is_some_and(|d| d.is_online)),
            loading: RwSignal::new(boot.available.is_none()),
            available: RwSignal::new(boot.available.unwrap_or_default()),
            driving: RwSignal::new(boot.driving.unwrap_or_default()),
            driver: RwSignal::new(boot.driver),
            link_ok: RwSignal::new(true),
            busy: RwSignal::new(None),
            toggling: RwSignal::new(false),
            live,
            earnings: RwSignal::new(None),
            earnings_loading: RwSignal::new(true),
            take_home: RwSignal::new(0.0),
            form,
            class: RwSignal::new(class.unwrap_or_else(|| "RMH_X".into())),
            submitting: RwSignal::new(false),
        }
    }
}
