//! The boards of RMH Music, kept for a while, and dropped when who is on them changes.

use crate::endpoint::Ctx;
use crate::js::{At, DAY};

/// `dropLearnerBoardCaches`: today's and yesterday's boards of RMH Music, and the member's friends.
pub async fn drop_boards(ctx: &Ctx, member: &str) {
    let now = At::now();
    for at in [now, now.plus(-DAY)] {
        let date: String = at.to_string().chars().take(10).collect();
        let key = format!("rmhmusic:board:{date}");
        if let Some(redis) = &ctx.redis {
            redis.incr_by(&format!("{key}:gen"), 1, std::time::Duration::from_millis(3 * DAY as u64)).await;
        }
        ctx.cache.drop_key(&key).await;
    }
    ctx.cache.drop_key(&format!("rmhmusic:friends:{member}")).await;
}
