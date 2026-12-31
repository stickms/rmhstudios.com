//! The lobby (`mp/lobby`): its state machine, the host and member roles and the session runtime.

pub mod context;
pub mod lobby_host;
pub mod lobby_member;
pub mod lobby_reducer;
pub mod runtime;

#[cfg(test)]
mod tests;
