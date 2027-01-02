//! The site's own controls (`components/ui/`). A page puts them together on the server; what needs script is in
//! `islands/` or `browser/`, which draw some of these as text.

#[cfg(feature = "ssr")]
mod ad;
#[cfg(feature = "ssr")]
pub mod astray;
pub mod button;
pub mod composer_row;
#[cfg(feature = "ssr")]
mod empty;
#[cfg(feature = "ssr")]
pub mod feed;
pub mod history;
#[cfg(feature = "ssr")]
pub mod home_updates;
pub mod keys;
pub mod markdown;
#[cfg(feature = "ssr")]
mod plan;
#[cfg(feature = "ssr")]
pub mod post;
#[cfg(feature = "ssr")]
mod tabs;
#[cfg(feature = "ssr")]
mod time;

#[cfg(feature = "ssr")]
pub use ad::ad;
#[cfg(feature = "ssr")]
pub use button::ButtonLink;
pub use button::{Size, Variant};
#[cfg(feature = "ssr")]
pub use composer_row::ComposerRow;
#[cfg(feature = "ssr")]
pub use empty::EmptyState;
#[cfg(feature = "ssr")]
pub use plan::plan;
#[cfg(feature = "ssr")]
pub use post::{Badges, Post, PostCard, User};
#[cfg(feature = "ssr")]
pub use tabs::{PageTabs, Tab};
#[cfg(feature = "ssr")]
pub use time::RelativeTime;
