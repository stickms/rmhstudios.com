//! A vibe page: `/v/$slug`, where it runs and its owner changes it (anybody else remixes it), and `/v/new`, where one is
//! built. The sandboxed frames, the bridge to the page's store, the build stream and every call are the TypeScript React
//! runs, in `js/host.ts`; `app` is the screens, which tell it what to do and hear what happened. React
//! (`app/routes/v.$slug.tsx`, `v.new.tsx`) shows the same and answers when Rust is turned off.

pub mod app;
#[cfg(target_arch = "wasm32")]
mod device;
mod icons;
mod view;

pub use app::{App, Msg};

kit::page!(App);
