//! `engine/input.ts` without the DOM (`ui` fills it from `cx.hands` and touch).

use super::types::InputState;

pub fn create_input_state() -> InputState {
    InputState::default()
}
