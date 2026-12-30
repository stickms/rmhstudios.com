//! RMH Strategies: daily puzzles, reputation, the safehouse, incidents and Sahur mode. `engine` has the sums the pages
//! do, `ui` the pages. The React version (`features/doctrine/`, `app/routes/strategies*`) asks the server for the same
//! things and answers when Rust is turned off. Every rule about XP, scores and who may see what is the server's.

pub mod engine;
pub mod host;
pub mod ui;

kit::page!(ui::Doctrine);
