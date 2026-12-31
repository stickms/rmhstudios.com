//! `rebuildAllContributorScores` (`lib/communities/contributors.server.ts`).

use site_api::fail::Fail;

use crate::Ctx;

const STAR_POST_POINTS: i32 = 3;
const CHALLENGE_WIN_POINTS: i32 = 10;

/// One community's table, replaced whole.
async fn rebuild(ctx: &Ctx, community: &str) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    tx.all(
        "jobs.contributors.clear",
        r#"delete from community_contributor_score where "communityId" = $1"#,
        &[&community],
    )
    .await?;
    tx.all(
        "jobs.contributors.fill",
        r#"insert into community_contributor_score ("communityId", "userId", "starPosts", "challengeWins", score, "updatedAt")
           select $1, "userId", sum(stars)::int4, sum(wins)::int4, sum(stars * $2 + wins * $3)::int4, $4
           from (
             select r."userId", count(*)::int4 as stars, 0 as wins
             from community_star_post s join rmheet r on r.id = s."postId"
             join community c on c.id = s."communityId"
             where s."communityId" = $1 and s."starCount" >= c."starThreshold" and r."deletedAt" is null
             group by r."userId"
             union all
             select e."userId", 0, count(*)::int4
             from community_challenge c join community_challenge_entry e on e.id = c."winnerEntryId"
             where c."communityId" = $1 group by e."userId"
           ) t group by "userId""#,
        &[&community, &STAR_POST_POINTS, &CHALLENGE_WIN_POINTS, &ctx.now],
    )
    .await?;
    tx.commit().await?;
    ctx.app().await?.cache.drop_key(&format!("community:contributors:v2:{community}")).await;
    Ok(())
}

/// Every community with a starred post or a challenge. One that fails is logged and the rest go on.
pub async fn contributors(ctx: &Ctx) -> Result<(), Fail> {
    let mut after = String::new();
    loop {
        let batch = ctx
            .db
            .all(
                "jobs.contributors.batch",
                r#"select c.id from community c where c.id > $1
                     and (exists (select 1 from community_star_post s where s."communityId" = c.id)
                       or exists (select 1 from community_challenge h where h."communityId" = c.id))
                   order by c.id limit 100"#,
                &[&after],
            )
            .await?;
        for row in &batch {
            let community: String = row.try_get(0)?;
            if let Err(error) = rebuild(ctx, &community).await {
                eprintln!("contributor rebuild error: {community} {error:?}");
            }
            after = community;
        }
        if batch.len() < 100 || *ctx.stopping.borrow() {
            break;
        }
    }
    Ok(())
}
