//! The studio with no page in it: the document, every action on it, and the app's state machines (`lib/studio`).
//!
//! The screens hold one [`app::App`], change `app.store` with its actions, call the app for what needs the browser,
//! pass every [`app::Event`] to [`app::App::hear`] and end each update with [`app::App::drive`].

pub mod app;
pub mod clipboard;
pub mod constants;
pub mod edit;
pub mod export;
pub mod grid;
pub mod history;
pub mod jam;
pub mod keybinds;
pub mod midi;
pub mod project;
pub mod record;
pub mod samples;
pub mod session;
pub mod store;
pub mod time;
pub mod types;
pub mod words;
