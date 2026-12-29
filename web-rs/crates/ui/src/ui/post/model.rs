//! The fields of a `FeedItem` (`lib/feed-types.ts`) that a card draws.

use serde::Deserialize;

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
    pub closes_at: Option<String>,
    pub ended: bool,
    pub extended: bool,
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
    pub series_id: Option<String>,
    pub expires_at: Option<String>,
    pub community_flair: Option<Flair>,
}

impl Post {
    /// Whether the card here is the whole of React's. A page with a post for which it is not is left to React.
    pub fn can_draw(&self) -> bool {
        let widget = self.has_embed || self.has_vibe || self.has_trade;
        let poll = self.poll.as_ref().is_some_and(|p| p.ranked || p.quiz);
        let gif = self.gif_url.as_deref().is_some_and(|url| super::card::gif_source(url).is_none());
        self.kind.as_deref().is_none_or(|kind| kind == "rmhark")
            && !(widget || poll || gif)
            && self.original.as_ref().is_none_or(|original| original.can_draw())
    }
}
