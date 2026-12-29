//! One post of the feed (`components/feed/RMHarkCard.tsx`), drawn on the server. `browser/post.rs` is what works on it.

mod card;
mod kinds;
mod model;
mod text;

pub use card::PostCard;
pub use model::{Badges, Post, User};
