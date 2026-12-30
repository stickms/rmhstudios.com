//! Entities as they are drawn (render/entities): the animation, the poses, and what is built from the game's state.
//! Everything here is maths and data, tested natively; drawing is behind [`draw::DrawList`].

pub mod acttables;
pub mod animator;
pub mod math;
pub mod player_anim_state;
