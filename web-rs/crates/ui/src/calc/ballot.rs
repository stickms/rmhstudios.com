//! A ranked ballot's row, ranked and not (`SortableList`, `RankedBallot`). The server draws it (`ui/post/polls.rs`) and
//! the browser moves one to the other (`browser/post_extras.rs`).

pub const BALLOT_ON: &str = "flex items-center gap-2 px-3 py-2 text-site-text";
pub const BALLOT_OFF: &str = "flex items-center gap-2 border-b border-site-border py-2 last:border-b-0";
pub const NAME_ON: &str = "t-body min-w-0 flex-1 break-words";
pub const NAME_OFF: &str = "t-body min-w-0 flex-1 break-words text-site-text-muted";
