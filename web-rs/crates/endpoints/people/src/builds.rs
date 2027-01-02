//! What members have built and show each other (`lib/api/routes/user-builds.*.server.ts`, `lib/builds`).

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio_postgres::Row;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ};
use crate::people::{self, Person};
use crate::ranking::{self, MOST_RANKED, Rankable, Sort};
use crate::reply::{Json, Reply};
use crate::session;

const CATEGORIES: Cached = Cached::public(60).shared(300).stale(3600);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/user-builds/categories", categories).for_whom(Who::Unasked).cached(CATEGORIES),
        // These look who it is themselves (`reader`).
        endpoint(Method::GET, "/api/user-builds", builds).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/user-builds/$id", build).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/user-builds/$id/insights", insights).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/user-builds/featured", featured).for_whom(Who::Anybody),
        // Node's wrapper looks at nothing here, so the handler does, as Node's does.
        endpoint(Method::POST, "/api/user-builds/$id/like", like).for_whom(Who::Unasked),
    ]
}

/// `rateLimit(ip, { prefix: 'build-like' })`.
const LIKING: Limit = Limit::new("build-like", 100.0, 60_000);

#[derive(Serialize)]
struct Featured {
    builds: Vec<Front>,
}

/// A card of the front page, which says less than the others and in another order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Front {
    id: String,
    slug: String,
    title: String,
    description: String,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    featured: bool,
    technologies: Any,
    like_count: i32,
    comment_count: i32,
    view_count: i32,
    published_at: Option<At>,
    user: Arc<Person>,
    category: Option<Category>,
    tags: Vec<String>,
    liked: bool,
}

async fn featured(ctx: Ctx, query: Query) -> Result<Json<Featured>, Fail> {
    let limit = js::page_size(query.first("limit"), 6, 20);
    let viewer = ctx.member().map(|user| user.id.as_str());
    let found = cards(&ctx, viewer, |sql| {
        let most = sql.arg(limit);
        sql.push(&format!(
            r#" and b.visibility = 'PUBLIC' and b.featured order by b."publishedAt" desc, b.id limit {most}"#
        ));
    })
    .await?;
    let builds = found.into_iter().map(|card| Front {
        id: card.id,
        slug: card.slug,
        title: card.title,
        description: card.description,
        thumbnail_url: card.thumbnail_url,
        thumbnail_alt: card.thumbnail_alt,
        repo_url: card.repo_url,
        demo_url: card.demo_url,
        featured: card.featured,
        technologies: card.technologies,
        like_count: card.like_count,
        comment_count: card.comment_count,
        view_count: card.view_count,
        published_at: card.published_at,
        user: card.user,
        category: card.category,
        tags: card.tags,
        liked: card.liked,
    });
    Ok(Json(Featured { builds: builds.collect() }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Liked {
    liked: bool,
    like_count: i32,
}

/// Likes a build, or takes the like back. The session, the ban and the limit in Node's handler's order.
async fn like(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(known) = session::of(&ctx, &ctx.cookie(), false).await? else {
        return Ok(Reply::error(401, "Unauthorized"));
    };
    let me = known.user;
    if !me.is_admin && me.banned_until.is_some_and(|until| until > At::now()) {
        return Ok(Reply::code(403, "ACCOUNT_SUSPENDED", "Your account is suspended"));
    }
    if let Some(refused) = ctx.limiter.check_here(&LIKING, &ctx.ip()) {
        return Ok(refused);
    }
    let id = ctx.param("id");
    let sql = "select visibility::text from user_build where id = $1";
    let found = ctx.db.one("userBuild.visibility", sql, &[&id]).await?;
    // A private build answers as a missing one.
    if found.map(|row| row.try_get::<_, String>(0)).transpose()?.is_none_or(|visibility| visibility == "PRIVATE") {
        return Ok(Reply::error(404, "Build not found"));
    }
    let sql = r#"select id from build_like where "buildId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("buildLike.own", sql, &[&id, &me.id]).await?;
    let existing = existing.map(|row| row.try_get::<_, String>(0)).transpose()?;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let liked = existing.is_none();
    match existing {
        Some(like) => {
            if tx
                .all("buildLike.delete", "delete from build_like where id = $1 returning id", &[&like])
                .await?
                .is_empty()
            {
                return Err(Fail::broke("the like is gone"));
            }
        }
        None => {
            let sql = r#"insert into build_like (id, "buildId", "userId", "createdAt") values ($1, $2, $3, $4)"#;
            tx.all("buildLike.create", sql, &[&id::cuid(), &id, &me.id, &now]).await?;
        }
    }
    let sql = r#"update user_build set "likeCount" = "likeCount" + $2, "updatedAt" = $3 where id = $1
        returning "likeCount""#;
    let step: i32 = if liked { 1 } else { -1 };
    let row = tx.one("userBuild.liked", sql, &[&id, &step, &now]).await?;
    let like_count = row.ok_or_else(|| Fail::broke("the build is gone"))?.try_get(0)?;
    tx.commit().await?;
    Reply::json(&Liked { liked, like_count })
}

#[derive(Serialize)]
struct Categories {
    categories: Vec<CategoryOfAll>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CategoryOfAll {
    id: String,
    name: String,
    slug: String,
    description: Option<String>,
    icon_name: Option<String>,
    color: Option<String>,
    build_count: i64,
}

async fn categories(ctx: Ctx, (): ()) -> Result<Json<Categories>, Fail> {
    let sql = r#"select c.id, c.name, c.slug, c.description, c."iconName", c.color,
            (select count(*) from user_build b where b."categoryId" = c.id and b.visibility = 'PUBLIC')
        from build_category c order by c.position asc"#;
    let category = |row: &Row| {
        Ok(CategoryOfAll {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            slug: row.try_get(2)?,
            description: row.try_get(3)?,
            icon_name: row.try_get(4)?,
            color: row.try_get(5)?,
            build_count: row.try_get(6)?,
        })
    };
    let rows = ctx.db.all("buildCategory.all", sql, &[]).await?;
    Ok(Json(Categories { categories: rows.iter().map(category).collect::<Result<_, Fail>>()? }))
}

/// Who asks, and whether they are an admin, for an endpoint that is anybody's to Node's wrapper. When it cannot be found
/// out it is nobody.
async fn reader(ctx: &Ctx) -> Option<(String, bool)> {
    match session::of(ctx, &ctx.cookie(), true).await {
        Ok(known) => known.map(|known| (known.user.id, known.user.is_admin)),
        Err(error) => {
            eprintln!("[api] who reads builds: {error:?}");
            None
        }
    }
}

/// `validateRmhCodeToken`: whose command line this is. Nobody's when its token was taken back, has ended or is a banned
/// member's.
async fn command_line(ctx: &Ctx) -> Result<Option<String>, Fail> {
    let Some(token) = ctx.header("x-rmhcode-token").filter(|token| !token.is_empty()) else { return Ok(None) };
    let digest: String = Sha256::digest(token.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
    let sql = r#"select t.id, t."revokedAt", t."expiresAt", u.id, u."bannedUntil"
        from rmhcode_token t join "user" u on u.id = t."userId" where t.token = $1"#;
    let Some(row) = ctx.db.one("rmhCodeToken.byToken", sql, &[&digest]).await? else { return Ok(None) };
    let (id, revoked, ends): (String, Option<At>, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let (member, banned): (String, Option<At>) = (row.try_get(3)?, row.try_get(4)?);
    let now = At::now();
    if revoked.is_some() || ends < now || banned.is_some_and(|until| until > now) {
        return Ok(None);
    }
    // That it was used is worth knowing and nothing more.
    let sql = r#"update rmhcode_token set "lastUsedAt" = $2 where id = $1"#;
    if let Err(error) = ctx.db.all("rmhCodeToken.used", sql, &[&id, &now]).await {
        eprintln!("[api] a token's last use: {error:?}");
    }
    Ok(Some(member))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    id: String,
    name: String,
    slug: String,
    color: Option<String>,
    icon_name: Option<String>,
}

const CATEGORY: &str = r#"c.id, c.name, c.slug, c.color, c."iconName""#;

impl Category {
    fn read(row: &Row, skip: usize) -> Result<Option<Category>, Fail> {
        let Some(id) = row.try_get(skip)? else { return Ok(None) };
        Ok(Some(Category {
            id,
            name: row.try_get(skip + 1)?,
            slug: row.try_get(skip + 2)?,
            color: row.try_get(skip + 3)?,
            icon_name: row.try_get(skip + 4)?,
        }))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Card>,
    next_cursor: Option<String>,
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: String,
    slug: String,
    title: String,
    description: String,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    visibility: String,
    featured: bool,
    technologies: Any,
    like_count: i32,
    comment_count: i32,
    view_count: i32,
    created_at: At,
    published_at: Option<At>,
    user: Arc<Person>,
    category: Option<Category>,
    tags: Vec<String>,
    liked: bool,
}

/// The cards of the builds that `rest` finds: all that follows `from user_build b where true`.
async fn cards(app: &App, viewer: Option<&str>, rest: impl FnOnce(&mut Sql)) -> Result<Vec<Card>, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select b.id, b.slug, b.title, b.description, b."thumbnailUrl", b."thumbnailAlt", b."repoUrl", b."demoUrl",
            b.visibility::text, b.featured, b.technologies, b."likeCount", b."commentCount", b."viewCount",
            b."createdAt", b."publishedAt", b."userId", coalesce(b.price, 0) > 0,
            array(select t.name::text from build_tag t where t."buildId" = b.id), {CATEGORY}"#
    ));
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            for table in ["build_like", "build_unlock"] {
                sql.push(&format!(
                    r#", exists (select 1 from {table} m where m."buildId" = b.id and m."userId" = {viewer})"#
                ));
            }
        }
        None => drop(sql.push(", false, false")),
    }
    sql.push(r#" from user_build b left join build_category c on c.id = b."categoryId" where true"#);
    rest(&mut sql);
    let rows = sql.all(&app.db, "userBuild.cards").await?;
    let makers = rows.iter().map(|row| Ok(row.try_get(16)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(app, &makers).await?;
    rows.iter()
        .zip(&makers)
        .map(|(row, maker)| {
            // The code and the demo of a build that costs are what one pays for.
            let is_open = !row.try_get::<_, bool>(17)? || viewer == Some(maker) || row.try_get(25)?;
            let paid = |at: usize| Ok::<_, Fail>(row.try_get::<_, Option<String>>(at)?.filter(|_| is_open));
            Ok(Card {
                id: row.try_get(0)?,
                slug: row.try_get(1)?,
                title: row.try_get(2)?,
                description: row.try_get(3)?,
                thumbnail_url: row.try_get(4)?,
                thumbnail_alt: row.try_get(5)?,
                repo_url: paid(6)?,
                demo_url: paid(7)?,
                visibility: row.try_get(8)?,
                featured: row.try_get(9)?,
                technologies: row.try_get(10)?,
                like_count: row.try_get(11)?,
                comment_count: row.try_get(12)?,
                view_count: row.try_get(13)?,
                created_at: row.try_get(14)?,
                published_at: row.try_get(15)?,
                user: people.get(maker).cloned().ok_or_else(|| Fail::broke("a build's maker is not there"))?,
                category: Category::read(row, 19)?,
                tags: row.try_get(18)?,
                liked: row.try_get(24)?,
            })
        })
        .collect()
}

async fn builds(ctx: Ctx, query: Query) -> Result<Json<Page>, Fail> {
    let given = |name: &str| query.first(name).filter(|text| !text.is_empty());
    let limit = js::page_size(query.first("limit"), 20, 50);
    let (viewer, is_admin) = match reader(&ctx).await {
        Some((id, is_admin)) => (Some(id), is_admin),
        // An admin's command line is no admin here.
        None => (command_line(&ctx).await?, false),
    };
    let viewer = viewer.as_deref();

    let filter = |sql: &mut Sql| {
        let maker = given("userId");
        // Whoever has the link may see one that is not listed, but it is on no list but its maker's own and an admin's.
        if maker.is_none() || maker != viewer {
            sql.push(if is_admin {
                " and b.visibility in ('PUBLIC', 'UNLISTED')"
            } else {
                " and b.visibility = 'PUBLIC'"
            });
        }
        sql.push(r#" and not b."isCurated""#);
        if query.first("curated") == Some("true") {
            sql.push(" and b.featured");
        }
        if let Some(maker) = maker {
            let maker = sql.arg(maker.to_owned());
            sql.push(&format!(r#" and b."userId" = {maker}"#));
        }
        if let Some(category) = given("category") {
            let category = sql.arg(category.to_owned());
            sql.push(&format!(r#" and b."categoryId" = {category}"#));
        }
        if let Some(technology) = given("technology") {
            let technology = sql.arg(Any::Array(vec![Any::String(technology.to_owned())]));
            sql.push(&format!(" and jsonb_typeof(b.technologies) = 'array' and b.technologies @> {technology}"));
        }
        if let Some(search) = given("search") {
            let search = sql.arg(format!("%{search}%"));
            sql.push(&format!(" and (b.title ilike {search} or b.description ilike {search})"));
        }
    };

    if given("sort") == Some("best") {
        let mut sql = Sql::new(
            r#"select b.id, b."likeCount", b."commentCount", b."viewCount", coalesce(b."publishedAt", b."createdAt")
                from user_build b where true"#,
        );
        filter(&mut sql);
        sql.push(&format!(r#" order by b."createdAt" desc, b.id desc limit {MOST_RANKED}"#));
        let rows = sql.all(&ctx.db, "userBuild.ranked").await?;
        let rows = rows.iter().map(|row| {
            let count = |at: usize| Ok::<_, Fail>(f64::from(row.try_get::<_, i32>(at)?));
            Ok(Rankable {
                id: row.try_get(0)?,
                engagement: count(1)? + count(2)? * 1.5 + count(3)? * 0.05,
                created_at: row.try_get(4)?,
            })
        });
        let rows = rows.collect::<Result<Vec<_>, Fail>>()?;
        let (ids, next_cursor) = ranking::page(rows, Sort::Best, query.first("cursor"), limit as usize);
        let mut items = cards(&ctx, viewer, |sql| {
            let ids = sql.arg(ids.clone());
            sql.push(&format!(" and b.id = any({ids})"));
        })
        .await?;
        ranking::in_order(&ids, &mut items, |card| &card.id);
        return Ok(Json(Page { items, has_more: next_cursor.is_some(), next_cursor }));
    }

    let key = match given("sort") {
        Some("popular") => r#""likeCount""#,
        Some("views") => r#""viewCount""#,
        _ => r#""createdAt""#,
    };
    let mut items = cards(&ctx, viewer, |sql| {
        filter(sql);
        if let Some(cursor) = given("cursor") {
            // From the beginning when what it names is gone.
            let cursor = sql.arg(cursor.to_owned());
            sql.push(&format!(
                r#" and (not exists (select 1 from user_build k where k.id = {cursor})
                    or (b.{key}, b.id) < (select k.{key}, k.id from user_build k where k.id = {cursor}))"#
            ));
        }
        let most = sql.arg(limit + 1);
        sql.push(&format!(" order by b.{key} desc, b.id desc limit {most}"));
    })
    .await?;
    let has_more = items.len() as i64 > limit;
    items.truncate(limit as usize);
    let next_cursor = items.last().filter(|_| has_more).map(|card| card.id.clone());
    Ok(Json(Page { items, next_cursor, has_more }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    id: String,
    slug: String,
    title: String,
    description: String,
    readme: Option<String>,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    screenshots: Vec<Screenshot>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    price: i32,
    locked: bool,
    unlocked: bool,
    visibility: String,
    featured: bool,
    is_curated: bool,
    technologies: Vec<Any>,
    game_id: Option<String>,
    like_count: i32,
    comment_count: i32,
    view_count: i32,
    created_at: At,
    updated_at: At,
    published_at: Option<At>,
    user: Arc<Person>,
    category: Option<Category>,
    tags: Vec<String>,
    versions: Vec<Version>,
    liked: bool,
    is_owner: bool,
}

#[derive(Serialize)]
struct Screenshot {
    url: String,
    width: i32,
    height: i32,
    description: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    version: String,
    changelog: Option<String>,
    commit_hash: Option<String>,
    created_at: At,
}

/// `findBuild`: by its id, else by its slug.
async fn find(app: &App, name: &str) -> Result<Option<Row>, Fail> {
    let sql = |by: &str| {
        format!(
            r#"select b.id, b.slug, b.title, b.description, b.readme, b."thumbnailUrl", b."thumbnailAlt", b."repoUrl",
                b."demoUrl", coalesce(b.price, 0), b.visibility::text, b.featured, b."isCurated", b.technologies,
                b."gameId", b."likeCount", b."commentCount", b."viewCount", b."createdAt", b."updatedAt",
                b."publishedAt", b."userId", array(select t.name::text from build_tag t where t."buildId" = b.id),
                {CATEGORY}
            from user_build b left join build_category c on c.id = b."categoryId" where b.{by} = $1"#
        )
    };
    match app.db.one("userBuild.byId", &sql("id"), &[&name]).await? {
        Some(row) => Ok(Some(row)),
        None => app.db.one("userBuild.bySlug", &sql("slug"), &[&name]).await,
    }
}

async fn build(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let not_found = || Ok(Reply::error(404, "Build not found"));
    let (viewer, is_admin) = reader(&ctx).await.map_or((None, false), |(id, is_admin)| (Some(id), is_admin));
    let Some(row) = find(&ctx, ctx.param("id")).await? else { return not_found() };
    let (id, maker): (String, String) = (row.try_get(0)?, row.try_get(21)?);
    let is_owner = viewer.as_ref() == Some(&maker) || is_admin;
    let visibility: String = row.try_get(10)?;
    if !is_owner && visibility == "PRIVATE" {
        return not_found();
    }
    let price: i32 = row.try_get(9)?;
    let has = async |sql: &str| match &viewer {
        Some(viewer) => ctx.db.one("userBuild.ofViewer", sql, &[&id, viewer]).await.map(|row| row.is_some()),
        None => Ok(false),
    };
    let pictures = r#"select url, width, height, description from build_screenshot where "buildId" = $1
        order by position asc, id asc"#;
    let versions = r#"select id, version, changelog, "commitHash", "createdAt" from build_version where "buildId" = $1
        order by "createdAt" desc, id desc limit 20"#;
    let args: [&dyn Arg; 1] = [&id];
    let makers = [maker.clone()];
    let (liked, bought, pictures, versions, people) = tokio::try_join!(
        has(r#"select id from build_like where "buildId" = $1 and "userId" = $2"#),
        has(r#"select id from build_unlock where "buildId" = $1 and "userId" = $2"#),
        ctx.db.all("buildScreenshot.ofBuild", pictures, &args),
        ctx.db.all("buildVersion.ofBuild", versions, &args),
        people::fresh(&ctx, &makers),
    )?;
    let unlocked = is_owner || price <= 0 || bought;
    let locked = price > 0 && !unlocked;
    let paid = |at: usize| Ok::<_, Fail>(row.try_get::<_, Option<String>>(at)?.filter(|_| !locked));
    let technologies: Any = row.try_get(13)?;
    let screenshot = |row: &Row| {
        Ok(Screenshot {
            url: row.try_get(0)?,
            width: row.try_get(1)?,
            height: row.try_get(2)?,
            description: row.try_get(3)?,
        })
    };
    let version = |row: &Row| {
        Ok(Version {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            changelog: row.try_get(2)?,
            commit_hash: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    };
    Reply::json(&Build {
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        readme: paid(4)?,
        thumbnail_url: row.try_get(5)?,
        thumbnail_alt: row.try_get(6)?,
        screenshots: pictures.iter().map(screenshot).collect::<Result<_, Fail>>()?,
        repo_url: paid(7)?,
        demo_url: paid(8)?,
        price,
        locked,
        unlocked,
        visibility,
        featured: row.try_get(11)?,
        is_curated: row.try_get(12)?,
        technologies: technologies
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter(|one| one.as_str().is_some())
            .cloned()
            .collect(),
        game_id: row.try_get(14)?,
        like_count: row.try_get(15)?,
        comment_count: row.try_get(16)?,
        view_count: row.try_get(17)?,
        created_at: row.try_get(18)?,
        updated_at: row.try_get(19)?,
        published_at: row.try_get(20)?,
        user: people.get(&maker).cloned().ok_or_else(|| Fail::broke("a build's maker is not there"))?,
        category: Category::read(&row, 23)?,
        tags: row.try_get(22)?,
        versions: versions.iter().map(version).collect::<Result<_, Fail>>()?,
        liked,
        is_owner,
        id,
    })
}

/// How many days.
struct Range(i64);

impl Input for Range {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Range(match given.query.one_of("range", &["7", "30", "90"])? {
            Some("7") => 7,
            Some("90") => 90,
            _ => 30,
        }))
    }
}

/// First views, likes, comments, unlocks and the coins these brought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct Counts {
    views: f64,
    likes: f64,
    comments: f64,
    unlocks: f64,
    coins: f64,
}

impl Counts {
    fn activity(&self) -> f64 {
        self.likes + self.comments + self.unlocks
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    title: String,
    range: i64,
    has_views: bool,
    totals: Totals,
    days: Vec<Day>,
    releases: Vec<Release>,
    biggest_days: Vec<BigDay>,
}

#[derive(Serialize)]
struct Totals {
    views: Compared,
    likes: Compared,
    comments: Compared,
    unlocks: Compared,
    coins: Compared,
}

#[derive(Serialize)]
struct Compared {
    value: f64,
    previous: f64,
    change: f64,
    fraction: Option<f64>,
}

impl Compared {
    fn new(value: f64, previous: f64) -> Compared {
        let change = value - previous;
        Compared { value, previous, change, fraction: (previous > 0.0).then_some(change / previous) }
    }
}

#[derive(Clone, Serialize)]
struct Day {
    day: String,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Clone, Serialize)]
struct Release {
    day: String,
    version: String,
}

#[derive(Serialize)]
struct BigDay {
    #[serde(flatten)]
    day: Day,
    releases: Vec<String>,
}

async fn insights(ctx: Ctx, Range(range): Range) -> Result<Reply, Fail> {
    let not_found = || Ok(Reply::code(404, "BUILD_NOT_FOUND", "Build not found"));
    let name = ctx.param("id");
    let find = async |by: &str| {
        let sql = format!(r#"select id, "userId", title, "isCurated" from user_build where {by} = $1"#);
        ctx.db.one("userBuild.insights", &sql, &[&name]).await
    };
    let row = match find("id").await? {
        Some(row) => Some(row),
        None => find("slug").await?,
    };
    let Some(row) = row else { return not_found() };
    let (id, maker): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    // To everybody else it is not there.
    if !ctx.member().is_some_and(|me| me.is_admin || me.id == maker) {
        return not_found();
    }
    let has_views = !row.try_get::<_, bool>(3)?;

    let today = At::now().0.div_euclid(DAY);
    let first = today + 1 - range;
    let (from, until) = (At((first - range) * DAY), At((today + 1) * DAY));
    let count = async |table: &str, more: &str, coins: &str| {
        let sql = format!(
            r#"select date_trunc('day', "createdAt"), count(*)::float8, {coins} from {table}
                where "buildId" = $1 and "createdAt" >= $2 and "createdAt" < $3{more} group by 1"#
        );
        let rows = ctx.db.all("userBuild.days", &sql, &[&id, &from, &until]).await?;
        let day = |row: &Row| Ok((row.try_get::<_, At>(0)?.0.div_euclid(DAY), (row.try_get(1)?, row.try_get(2)?)));
        rows.iter().map(day).collect::<Result<HashMap<i64, (f64, f64)>, Fail>>()
    };
    let views = async { if has_views { count("build_view", "", "0::float8").await } else { Ok(HashMap::new()) } };
    // Numbered as readers sort them.
    let releases = r#"select "createdAt", version, row_number() over (order by version collate "en-x-icu") from (
            select "createdAt", version from build_version where "buildId" = $1
            order by "createdAt" desc, id desc limit 20) v"#;
    let args: [&dyn Arg; 1] = [&id];
    let (views, likes, comments, unlocks, releases) = tokio::try_join!(
        views,
        count("build_like", "", "0::float8"),
        count("build_comment", r#" and "deletedAt" is null"#, "0::float8"),
        count("build_unlock", "", r#"coalesce(sum("pricePaid"), 0)::float8"#),
        ctx.db.all("buildVersion.latest", releases, &args),
    )?;
    let on = |day: i64| {
        let of = |counts: &HashMap<i64, (f64, f64)>| counts.get(&day).copied().unwrap_or_default();
        let (unlocks, coins) = of(&unlocks);
        Counts { views: of(&views).0, likes: of(&likes).0, comments: of(&comments).0, unlocks, coins }
    };
    let sum = |days: std::ops::Range<i64>, of: fn(&Counts) -> f64| days.map(|day| of(&on(day))).sum::<f64>();
    let total = |of: fn(&Counts) -> f64| Compared::new(sum(first..today + 1, of), sum(first - range..first, of));

    let written = |day: i64| At(day * DAY).to_string()[..10].to_owned();
    let mut markers = releases
        .iter()
        .map(|row| Ok((row.try_get::<_, At>(0)?.0.div_euclid(DAY), row.try_get(2)?, row.try_get(1)?)))
        .collect::<Result<Vec<(i64, i64, String)>, Fail>>()?;
    markers.retain(|(day, ..)| (first..=today).contains(day));
    markers.sort();
    let mut big: Vec<(i64, Counts)> = (first..=today).rev().map(|day| (day, on(day))).collect();
    let score = |counts: &Counts| if has_views { counts.views } else { counts.activity() };
    big.retain(|(_, counts)| score(counts) > 0.0);
    // The later of two equal days comes first already.
    big.sort_by(|(_, a), (_, b)| score(b).total_cmp(&score(a)).then_with(|| b.activity().total_cmp(&a.activity())));
    let insights = Insights {
        title: row.try_get(2)?,
        range,
        has_views,
        totals: Totals {
            views: total(|day| day.views),
            likes: total(|day| day.likes),
            comments: total(|day| day.comments),
            unlocks: total(|day| day.unlocks),
            coins: total(|day| day.coins),
        },
        days: (first..=today).map(|day| Day { day: written(day), counts: on(day) }).collect(),
        releases: markers
            .iter()
            .map(|(day, _, version)| Release { day: written(*day), version: version.clone() })
            .collect(),
        biggest_days: big
            .into_iter()
            .take(5)
            .map(|(day, counts)| BigDay {
                day: Day { day: written(day), counts },
                releases: markers.iter().filter(|(on, ..)| *on == day).map(|(.., version)| version.clone()).collect(),
            })
            .collect(),
    };
    Ok(Reply::json(&insights)?.header(header::CACHE_CONTROL, "private, no-store"))
}
