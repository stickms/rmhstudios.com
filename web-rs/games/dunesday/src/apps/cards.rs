//! What the two card games share (`os/apps/cards.tsx`): the deck, the table with its piles, dragging and slides, and
//! the menus and dialogs. Minesweeper takes its menu and its measuring from here too.

pub mod chrome;
pub mod deck;
pub mod table;
#[cfg(test)]
mod tests;
