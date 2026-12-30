//! Entities as they are drawn (render/entities): the animation, the poses, and what is built from the game's state.
//! Everything here is maths and data, tested natively; drawing is behind [`draw::DrawList`].

pub mod acttables;
pub mod animator;
pub mod common;
pub mod context;
pub mod corpse;
pub mod draw;
pub mod game;
pub mod gl_draw;
pub mod loadout_models;
pub mod math;
pub mod model_asset;
pub mod model_instance;
pub mod model_material;
pub mod objects;
pub mod player_anim_state;
pub mod player_renderer;
pub mod ragdoll;
pub mod renderer;
pub mod sp_viewmodel;
pub mod viewmodel;
pub mod vm_anim;
