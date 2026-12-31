//! Gabriel's Horn: a bluffing game of three dice you cannot see and cards you would rather not hold. The table is the
//! hub's (`features/gabriels-horn/server/`): it deals, rolls, keeps the clock and plays the bots, and sends each seat
//! only what that seat may see. `engine` has what the page itself has to know of the rules, `ui` the screens. The React
//! version (`features/gabriels-horn/ui/`) says the same in the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Horn);
