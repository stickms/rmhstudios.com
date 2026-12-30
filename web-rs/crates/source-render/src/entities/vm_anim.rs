//! View-model sequence selection (render/entities/vm-anim.ts): the weapon's view-model activity and its change
//! counter to the arms' sequence, played through the animator's transitions. The item's own table is tried, then the
//! role's (s_viewmodelacttable), then the base activity. A looping sequence already playing for the activity is never
//! restarted; an activity the arms do not have changes nothing.

use super::acttables::viewmodel_row;
use super::animator::{Animator, Seq, SequenceOptions};
use super::game::WeaponLook;

/// Blend time for a STUDIO_SNAP view-model change: a predicted view model changes at tick boundaries.
pub const VM_SNAP_BLEND: f64 = 0.05;

/// The activities to try for a base one, best first.
pub fn vm_activity_candidates(base: &str, weapon: Option<&WeaponLook>) -> Vec<String> {
    let own = weapon.and_then(|w| w.vm_activities.get(base)).map(String::as_str);
    let role = weapon.and_then(|w| viewmodel_row(&w.role, base));
    let mut out: Vec<String> = Vec::new();
    for a in [own, role, Some(base)].into_iter().flatten() {
        if !a.is_empty() && !out.iter().any(|o| o == a) {
            out.push(a.to_owned());
        }
    }
    out
}

/// The arms' sequence for a base activity: a weighted one of the first activity found.
pub fn resolve_vm_sequence(anim: &mut Animator, base: &str, weapon: Option<&WeaponLook>) -> Option<(String, Seq)> {
    let set = anim.set().clone();
    vm_activity_candidates(base, weapon).into_iter().find_map(|act| {
        let roll = anim.random.next_f64();
        let seq = set.select_weighted_sequence(&act, roll)?.clone();
        Some((act, seq))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VmPlayResult {
    /// No such activity.
    None,
    /// Re-sent: the playing loop goes on.
    Continue,
    /// The same sequence from the start, cross-faded.
    Restart,
    /// Another sequence, cross-faded.
    Change,
}

/// Plays a base view-model activity on the arms; `restart`: the weapon's counter moved.
pub fn play_vm_activity(
    anim: &mut Animator,
    base: &str,
    weapon: Option<&WeaponLook>,
    restart: bool,
) -> VmPlayResult {
    if base.is_empty() {
        return VmPlayResult::None;
    }
    let Some((activity, seq)) = resolve_vm_sequence(anim, base, weapon) else { return VmPlayResult::None };
    anim.snap_blend = VM_SNAP_BLEND;
    let again = SequenceOptions { restart: true, ..Default::default() };
    if let Some(main) = &anim.main {
        let listed =
            anim.set().activities.get(&activity).is_some_and(|l| l.iter().any(|e| e.seq == main.seq.name));
        if main.seq.looping && listed {
            return VmPlayResult::Continue;
        }
        if std::sync::Arc::ptr_eq(&main.seq, &seq) {
            if seq.looping || !restart {
                return VmPlayResult::Continue;
            }
            anim.set_sequence(Some(&seq), again);
            return VmPlayResult::Restart;
        }
    }
    anim.set_sequence(Some(&seq), again);
    VmPlayResult::Change
}
