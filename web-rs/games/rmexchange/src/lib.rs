//! RMexcHange: a simulated exchange in play money. `engine` has the screen's sums and checks, the React version's
//! (`features/rmexchange/`) function for function; `store` what the site and the exchange's stream send; `app` what is
//! pressed; `chart` and `ui` what is seen. The exchange itself is `exchange/`, and it decides every outcome.

pub mod app;
pub mod chart;
pub mod engine;
pub mod store;
pub mod ui;
pub mod when;

pub use app::Msg;

kit::page!(app::App);
