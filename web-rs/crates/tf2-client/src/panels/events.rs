//! The animations of the HUD (`scripts/hudanimations_*.txt`) that the game starts as the match goes: the pulse of a
//! cross that is low, the Medi Gun that is ready, a disguise that comes in, the words under a clock.

use source_sim::constants::TF_CLASS_MEDIC;
use tf2_hud::play::animations as changes;
use tf2_hud::state::State as Test;

use super::clocks::{Tag, tags};
use crate::hud::State;
use crate::hud::state::{Conditions, Local};

/// They pulse for as long as they are up.
const PULSES: [(Tag, &str); 2] =
    [(Tag::Overtime, "OvertimeLabelPulseRed"), (Tag::SuddenDeath, "SuddenDeathLabelPulseRed")];

/// A state, and the same as the editor has it.
pub type Seen<'a> = (&'a State, &'a Test);

/// A race's cart that is close to the end flashes.
fn alarm(state: &State) -> bool {
    state.round.payloads.len() > 1 && state.round.payloads.iter().any(|cart| cart.alarm)
}

/// Those to stop: what they are about is gone.
pub fn stops(before: Option<Seen>, now: Seen) -> Vec<&'static str> {
    let Some((before, _)) = before else { return Vec::new() };
    let (before, now) = (tags(before), tags(now.0));
    let gone = |(tag, _): &&(Tag, &str)| before.contains(tag) && !now.contains(tag);
    PULSES.iter().filter(gone).map(|(_, event)| *event).collect()
}

/// Those to start.
pub fn starts(before: Option<Seen>, now: Seen) -> Vec<&'static str> {
    // For these the editor has switches of its own. Here the match says when.
    let ours = |event: &&str| *event != "DamagedPlayer" && !event.starts_with("HudMedicCharged");
    let mut out: Vec<&'static str> = changes(before.map(|(_, test)| test), now.1).into_iter().filter(ours).collect();
    let was = before.and_then(|(state, _)| state.local.as_ref());
    let is = now.0.local.as_ref();

    fn alive(local: Option<&Local>) -> bool {
        local.is_some_and(|local| local.alive)
    }
    // Each time he comes back, and as a disguise comes, changes or goes.
    fn mask(local: Option<&Local>) -> Option<&Conditions> {
        Some(&local?.conditions).filter(|own| alive(local) && own.disguised)
    }
    let (old, new) = (mask(was), mask(is));
    if alive(is) && was.is_some() && !alive(was) {
        out.push("HudSpyDisguiseHide");
    }
    let looks = |own: &Conditions| (own.disguise_class, own.disguise_team);
    if new.is_some() && new.map(looks) != old.map(looks) {
        out.push("HudSpyDisguiseFadeIn");
    } else if old.is_some() && new.is_none() && alive(is) {
        out.push("HudSpyDisguiseFadeOut");
    }
    // Ready, and for as long as it is let out.
    let charged = |local: Option<&Local>| {
        local.is_some_and(|local| {
            let full = local.meters.uber.unwrap_or(0.0) >= 1.0 || local.meters.uber_deployed;
            local.alive && local.cls == TF_CLASS_MEDIC && full
        })
    };
    if charged(is) != charged(was) {
        out.push(if charged(is) { "HudMedicCharged" } else { "HudMedicChargedStop" });
    }
    let Some((before, _)) = before else { return out };
    let now = now.0;
    // The player hurt somebody.
    let newest = |state: &State| state.damage_numbers.iter().map(|number| number.id).max().unwrap_or(-1);
    if newest(now) > newest(before) {
        out.push("DamagedPlayer");
    }
    // A flag flies up to the panel when he takes it, and again when he loses it.
    let carries = |state: &State| state.round.flags.iter().any(|flag| flag.carried_by_local);
    if carries(before) != carries(now) {
        out.push("FlagOutline");
    }
    let (old, new) = (tags(before), tags(now));
    out.extend(PULSES.iter().filter(|(tag, _)| new.contains(tag) && !old.contains(tag)).map(|(_, event)| *event));
    match (alarm(before), alarm(now)) {
        (false, true) => out.push("HudCartAlarmPulse"),
        (true, false) => out.push("HudCartAlarmPulseStop"),
        _ => {}
    }
    out
}
