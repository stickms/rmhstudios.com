//! The fields of a `FeedItem` (`lib/feed-types.ts`) that a card draws.

use serde::Deserialize;

use crate::dates::Moment;

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
    pub is_verified: bool,
    pub is_admin: bool,
    pub is_bot: bool,
    pub cosmetics: Option<Cosmetics>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Cosmetics {
    pub name_color: Option<Paint>,
    pub avatar_frame: Option<Paint>,
    pub post_flair: Option<Paint>,
    pub badge: Option<Badge>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Badge {
    pub art: Option<String>,
    pub emoji: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Flair {
    pub name: String,
    pub color: String,
}

/// A badge's drawing (`BadgeArt`), as the build drew it: what is inside its `svg`.
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Art {
    pub view_box: String,
    pub inner: String,
}

/// Every drawn badge, by its catalogue id (`scripts/web-rs/data.ts`, `post-badges`).
#[derive(Deserialize, Default)]
pub struct Badges(pub std::collections::HashMap<String, Art>);

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Paint {
    pub color: Option<String>,
    pub gradient: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Poll {
    pub question: String,
    pub multi_select: bool,
    pub ranked: bool,
    pub quiz: bool,
    pub total_votes: u64,
    pub options: Vec<Choice>,
    pub my_votes: Vec<String>,
    /// A ranked poll: the reader's ballot, best first.
    pub my_ranking: Vec<String>,
    pub closes_at: Option<String>,
    pub ended: bool,
    pub extended: bool,
    pub result: Option<Count>,
    pub correct_option_id: Option<String>,
    pub explanation: Option<String>,
    pub extend_days: Vec<u8>,
}

/// An ended ranked poll, counted (`RankedResultView`).
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Count {
    pub winner_option_id: Option<String>,
    pub rounds: Vec<Round>,
    pub exhausted: Option<u64>,
    pub percent_only: bool,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Round {
    pub tally: std::collections::HashMap<String, u64>,
    pub eliminated_option_id: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    pub id: String,
    pub text: String,
    pub vote_count: u64,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Reaction {
    pub emoji: String,
    pub count: u64,
    pub reacted_by_me: bool,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Post {
    pub id: String,
    pub actual_id: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub created_at: String,
    pub content: Option<String>,
    pub user: Option<User>,
    /// None: the author hides the counts.
    pub like_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub repost_count: Option<u64>,
    pub view_count: Option<u64>,
    pub liked: bool,
    pub reposted: bool,
    pub pinned: bool,
    #[serde(default)]
    pub bookmarked: bool,
    pub edited: bool,
    pub locked: bool,
    pub unlock_price: Option<u64>,
    pub original: Option<Box<Post>>,
    pub reposted_by: Option<User>,
    pub thread_reply_count: Option<u64>,
    pub deleted_at: Option<String>,
    pub poll: Option<Poll>,
    pub gif_url: Option<String>,
    pub gif_alt: Option<String>,
    pub image_urls: Vec<String>,
    pub image_alts: Vec<String>,
    pub is_sensitive: bool,
    pub content_warning: Option<String>,
    pub reactions: Vec<Reaction>,
    pub is_take: bool,
    pub has_note: bool,
    pub has_embed: bool,
    pub has_vibe: bool,
    pub has_trade: bool,
    pub community_slug: Option<String>,
    pub series_id: Option<String>,
    pub expires_at: Option<String>,
    pub reply_control: Option<String>,
    pub pinned_reply_id: Option<String>,
    pub deleted_by_admin: bool,
    pub community_flair: Option<Flair>,
    // What only a release has (`ui/feed`).
    pub href: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub banner_path: Option<String>,
    pub image_path: Option<String>,
    pub icon_path: Option<String>,
    pub tags: Vec<String>,
    pub category: Option<String>,
}

impl Post {
    /// Whether this is a post, which the card draws whole. Anything else in a list (a release) is not the card's.
    pub fn can_draw(&self) -> bool {
        self.kind.as_deref().is_none_or(|kind| kind == "rmhark")
            && self.original.as_ref().is_none_or(|original| original.can_draw())
    }
}

impl Poll {
    pub fn open(&self, now: Moment) -> bool {
        !self.ended && self.closes_at.as_deref().and_then(Moment::read).is_none_or(|at| at.ms() > now.ms())
    }
}
