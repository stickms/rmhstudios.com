//! The answers of `/api/rideshare/**` (`lib/rideshare/rideshare.contract.ts`), as far as the pages read them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Person {
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Vehicle {
    pub vehicle_make: String,
    pub vehicle_model: String,
    pub vehicle_color: String,
    pub license_plate: String,
    pub last_lat: Option<f64>,
    pub last_lng: Option<f64>,
    pub location_updated_at: Option<String>,
    pub rating_count: f64,
    pub rating_total: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Driving {
    pub name: Option<String>,
    pub rideshare_driver: Option<Vehicle>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub sender_id: String,
    pub content: String,
}

/// A listed ride and the live snapshot of one: what either does not send stays empty.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ride {
    pub id: String,
    pub ride_class: String,
    pub status: String,
    pub pickup_label: String,
    pub pickup_lat: f64,
    pub pickup_lng: f64,
    pub dropoff_label: String,
    pub dropoff_lat: f64,
    pub dropoff_lng: f64,
    pub distance_meters: Option<f64>,
    pub duration_seconds: Option<f64>,
    pub estimated_fare_cents: f64,
    pub tip_cents: f64,
    pub scheduled_for: Option<String>,
    pub notes: Option<String>,
    pub accepted_at: Option<String>,
    pub completed_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub rating_by_rider: Option<u8>,
    pub rating_by_driver: Option<u8>,
    pub rider: Person,
    pub driver: Option<Driving>,
    pub messages: Vec<Message>,
    pub chat_closed: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Rides {
    pub rides: Vec<Ride>,
}

#[derive(Deserialize)]
pub struct Sync {
    pub ride: Ride,
    pub role: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Place {
    /// The saved place's id and name; empty for any other place.
    pub id: String,
    pub saved: String,
    pub label: String,
    pub lat: f64,
    pub lng: f64,
}

#[derive(Deserialize)]
pub struct SavedPlace {
    pub id: String,
    pub label: String,
    pub address: String,
    pub lat: f64,
    pub lng: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Places {
    pub places: Vec<SavedPlace>,
}

impl Places {
    pub fn list(self) -> Vec<Place> {
        let place = |p: SavedPlace| Place { id: p.id, saved: p.label, label: p.address, lat: p.lat, lng: p.lng };
        self.places.into_iter().map(place).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Driver {
    pub status: String,
    pub vehicle_make: String,
    pub vehicle_model: String,
    pub vehicle_year: f64,
    pub vehicle_color: String,
    pub license_plate: String,
    pub vehicle_class: String,
    pub seats: f64,
    pub is_online: bool,
    pub rating_avg: Option<f64>,
    pub rejection_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DriverAnswer {
    pub driver: Option<Driver>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trip {
    pub id: String,
    pub ride_class: String,
    pub pickup_label: String,
    pub dropoff_label: String,
    pub estimated_fare_cents: f64,
    pub tip_cents: f64,
    pub driver_earnings_cents: f64,
    pub rating_by_rider: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Earnings {
    pub total_trips: f64,
    pub total_distance_meters: f64,
    pub gross_fares_cents: f64,
    pub tips_cents: f64,
    pub service_fee_cents: f64,
    pub insurance_cents: f64,
    pub week_trips: f64,
    pub week_earnings_cents: f64,
    pub earnings_cents: f64,
    pub rating_count: f64,
    pub rating_avg: Option<f64>,
    pub recent: Vec<Trip>,
}
