//! Signalling glue for both ends of a host and member connection (`transport/peer-admission.ts`).

use std::rc::Rc;

use super::super::schema::utf16_len;
use super::super::seams::{HubLike, PeerSignalIn, SignalOut};
use crate::net::events::{C2S, Candidate, Sdp, SdpKind, SignalDown, SignalUp};
use crate::net::limits::balatro;
use crate::p2p::{IceCandidateLike, RelayPair, SdpType, SessionDescriptionLike, relay_pair};

/// A connection's signal as the hub payload, or None when it cannot travel (null candidate, oversize).
pub fn signal_payload(s: &SignalOut, to: Option<&str>) -> Option<SignalUp> {
    let to = to.map(str::to_owned);
    if let Some(d) = &s.description {
        if utf16_len(&d.sdp) as usize > balatro::SDP_MAX_LENGTH {
            return None;
        }
        let kind = match d.kind {
            SdpType::Offer => SdpKind::Offer,
            SdpType::Answer => SdpKind::Answer,
        };
        return Some(SignalUp { to, description: Some(Sdp { kind, sdp: d.sdp.clone() }), candidate: None });
    }
    let c = s.candidate.as_ref()?.as_ref()?;
    if utf16_len(&c.candidate) as usize > balatro::CANDIDATE_MAX_LENGTH {
        return None;
    }
    let candidate = Candidate {
        candidate: c.candidate.clone(),
        sdp_mid: c.sdp_mid.as_ref().map(|m| m.chars().take(64).collect()),
        sdp_m_line_index: c.sdp_m_line_index.filter(|&line| line <= 64),
    };
    Some(SignalUp { to, description: None, candidate: Some(candidate) })
}

/// The hub's signal as a connection takes it.
pub fn signal_in(s: &SignalDown) -> PeerSignalIn {
    PeerSignalIn {
        description: s.description.as_ref().map(|d| SessionDescriptionLike {
            kind: match d.kind {
                SdpKind::Offer => SdpType::Offer,
                SdpKind::Answer => SdpType::Answer,
            },
            sdp: d.sdp.clone(),
        }),
        candidate: s.candidate.as_ref().map(|c| {
            Some(IceCandidateLike {
                candidate: c.candidate.clone(),
                sdp_mid: c.sdp_mid.clone(),
                sdp_m_line_index: c.sdp_m_line_index,
                username_fragment: None,
            })
        }),
    }
}

/// A relay channel pair for `slot`, sending through the hub.
pub fn hub_relay_pair(hub: &Rc<dyn HubLike>, slot: u8) -> RelayPair {
    let hub = hub.clone();
    relay_pair(
        slot,
        Rc::new(move |packet, _| {
            hub.emit(C2S::Relay(packet));
            true
        }),
    )
}
