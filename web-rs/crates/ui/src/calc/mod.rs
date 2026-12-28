//! The arithmetic behind the behaviours and islands, apart from the DOM so that it can be tested natively.

#[cfg(any(feature = "hydrate", test))]
pub mod altimeter;
#[cfg(any(feature = "hydrate", test))]
pub mod device_data;
#[cfg(any(feature = "hydrate", test))]
pub mod grow;
#[cfg(any(feature = "hydrate", test))]
pub mod margin;
pub mod placement;
#[cfg(any(feature = "hydrate", test))]
pub mod report;
#[cfg(any(feature = "hydrate", test))]
pub mod tab_title;
#[cfg(any(feature = "hydrate", test))]
pub mod vitals;
