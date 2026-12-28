//! The globe's maths, with no DOM: the physics, where the pins sit, the dock gestures and the keyboard rules
//! (`lib/globe/`, `lib/fluid.ts`, `lib/dough.ts`, `lib/trackball.ts`). `browser::globe` binds them to the page.

pub mod cosmos;
pub mod dough;
pub mod engine;
pub mod fluid;
pub mod gesture;
pub mod keys;
pub mod math;
pub mod points;
pub mod trackball;
