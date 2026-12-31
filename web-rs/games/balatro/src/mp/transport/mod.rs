//! The star of peer links (`mp/transport`). The seams are [`super::seams`]; the browser's connector is
//! `crate::p2p::webrtc_connector`.

pub mod host_star;
pub mod member;
pub mod peer_admission;
pub mod wire_link;
