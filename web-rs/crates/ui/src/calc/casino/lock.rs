//! A press that asks the hub to move coins or to act is not sent again until the hub has answered it: what it was about
//! changes, an error comes, the socket is new, or it has been silent too long.

use serde_json::Value;

use super::Table;

/// After this the hub is taken not to have heard, and a new press is a new wish.
pub const PATIENCE_MS: f64 = 10_000.0;

#[derive(Clone, Debug, Default)]
pub struct Lock {
    held: Option<(&'static str, String, f64)>,
}

/// What must wait for its answer. A chip on a board is not in it: two presses are two chips, as laid.
fn guarded(event: &str, table: &Table) -> Option<&'static str> {
    match event {
        "create_room" | "join_room" => Some("room"),
        "leave_room" => Some("leave"),
        "place_bet" if table.game == super::Game::Blackjack => Some("bet"),
        "take_insurance" | "decline_insurance" => Some("insurance"),
        "hit" | "stand" | "double_down" | "split" | "fold" | "check" | "call" | "raise" | "all_in" => Some("turn"),
        "sit_in" | "sit_out" | "rebuy" => Some("seat"),
        _ => None,
    }
}

/// What the answer to `kind` would change.
fn about(kind: &str, table: &Table) -> String {
    let store = &table.store;
    let mine = table.mine();
    let parts: Vec<&Value> = match kind {
        "room" | "leave" => vec![store.get("roomInfo")],
        "bet" => vec![store.get("tablePhase"), store.get("roundNumber"), &mine["status"], &mine["bet"]],
        "insurance" => vec![store.get("tablePhase"), store.get("roundNumber"), &mine["insuranceBet"]],
        "turn" => vec![
            store.get("tablePhase"),
            store.get("phase"),
            store.get("roundNumber"),
            store.get("handNumber"),
            store.get("currentTurnUserId"),
            &mine["hand"],
            &mine["splitHands"],
            &mine["activeSplitIndex"],
            &mine["status"],
            &mine["currentBet"],
            &mine["folded"],
            &mine["allIn"],
        ],
        _ => vec![&mine["sittingOut"], &mine["totalChips"]],
    };
    parts.iter().map(|value| value.to_string()).collect::<Vec<_>>().join("\n")
}

impl Lock {
    /// Whether `event` may go now, and if it is one that waits, that it has gone.
    pub fn send(&mut self, event: &str, table: &Table, now: f64) -> bool {
        let Some(kind) = guarded(event, table) else { return true };
        if self.held(table, now) {
            return false;
        }
        self.held = Some((kind, about(kind, table), now));
        true
    }

    pub fn held(&mut self, table: &Table, now: f64) -> bool {
        let still = self
            .held
            .as_ref()
            .is_some_and(|(kind, was, since)| now - since < PATIENCE_MS && *was == about(kind, table));
        if !still {
            self.held = None;
        }
        still
    }

    /// An error answers whatever was asked, and a new socket will hear of nothing sent on the old one.
    pub fn release(&mut self) {
        self.held = None;
    }
}
