//! The library of books and the library of games, as their front pages draw them, and what a member reads on
//! (`lib/library/front.server.ts`, `lib/games/library-page.server.ts`, `lib/reading/subscriptions.server.ts`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/library/front", front).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/games/library", games).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/reading/subscriptions", subscriptions).limit(READ),
    ]
}

#[derive(Serialize)]
struct Front {
    books: Vec<Book>,
    posts: Vec<Log>,
    collections: Vec<Collection>,
    albums: Vec<Album>,
    playlists: Option<Vec<Playlist>>,
    reading: Option<Reading>,
}

/// `LibraryBook`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Book {
    slug: String,
    filename: String,
    url: String,
    title: String,
    description: String,
    pages: i32,
    format: &'static str,
    cover_url: Option<String>,
    hue: u32,
    toc: Vec<Chapter>,
    source: &'static str,
    id: String,
    uploaded_by: Option<Named>,
    curated: bool,
    position: i32,
    created_at: At,
    hidden: bool,
    reported: bool,
}

#[derive(Clone, Serialize)]
struct Chapter {
    title: String,
    page: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<f64>,
}

#[derive(Clone, Serialize)]
struct Named {
    handle: Option<String>,
    name: Option<String>,
}

/// The columns `Book::read` wants of `library_document d left join "user" u`.
const BOOK: &str = r#"d.id, d.slug, d.title, d.description, d.pages, d.format, coalesce(d."coverKey", '') <> '',
    d.official, d.position, d.reported, d."createdAt", u.id is not null, u.handle, u.name"#;
const BOOKS: &str = r#"library_document d left join "user" u on u.id = d."uploadedByUserId" where not d.hidden"#;

impl Book {
    /// `mapDocToBook`. A shelf does not read the chapters.
    fn read(row: &Row, chapters: Option<js::Json>) -> Result<Book, Fail> {
        let id: String = row.try_get(0)?;
        let format = if row.try_get::<_, &str>(5)? == "epub" { "epub" } else { "pdf" };
        let by_member: bool = row.try_get(11)?;
        Ok(Book {
            slug: row.try_get(1)?,
            filename: format!("{id}.{format}"),
            url: format!("/api/library/file/{id}"),
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            pages: row.try_get(4)?,
            format,
            cover_url: cover(&id, row.try_get(6)?),
            hue: hue(&id),
            toc: chapters
                .as_ref()
                .and_then(js::Json::as_array)
                .unwrap_or_default()
                .iter()
                .filter_map(chapter)
                .collect(),
            source: "upload",
            uploaded_by: if by_member {
                Some(Named { handle: row.try_get(12)?, name: row.try_get(13)? })
            } else {
                None
            },
            curated: row.try_get(7)?,
            position: row.try_get(8)?,
            created_at: row.try_get(10)?,
            hidden: false,
            reported: row.try_get(9)?,
            id,
        })
    }
}

fn cover(id: &str, has: bool) -> Option<String> {
    has.then(|| format!("/api/library/cover/{id}"))
}

/// The colour of a book without a cover, from its id.
fn hue(id: &str) -> u32 {
    id.encode_utf16().fold(0, |hue, unit| (hue * 31 + u32::from(unit)) % 360)
}

/// One line of the contents, read as `String(title)` and `Number(page)` read it.
fn chapter(entry: &js::Json) -> Option<Chapter> {
    if !matches!(entry, js::Json::Object(_) | js::Json::Array(_)) {
        return None;
    }
    let missing = |name: &str| entry.get(name).filter(|value| !value.is_null());
    let title = missing("title").map(string).unwrap_or_default();
    let page = missing("page").map_or(0.0, number);
    let depth = entry.get("depth").and_then(js::Json::as_f64);
    (!title.is_empty() && page.is_finite()).then_some(Chapter { title, page, depth })
}

/// `String(value)`.
pub(super) fn string(value: &js::Json) -> String {
    match value {
        js::Json::Null => "null".to_owned(),
        js::Json::String(text) => text.clone(),
        js::Json::Object(_) => "[object Object]".to_owned(),
        js::Json::Array(items) => {
            let item = |item: &js::Json| if item.is_null() { String::new() } else { string(item) };
            items.iter().map(item).collect::<Vec<_>>().join(",")
        }
        js::Json::Bool(_) | js::Json::Number(_) => {
            js::stringify(value).ok().and_then(|text| String::from_utf8(text).ok()).unwrap_or_default()
        }
    }
}

/// `Number(value)`.
pub(super) fn number(value: &js::Json) -> f64 {
    match value {
        js::Json::Number(value) => *value,
        js::Json::Null => 0.0,
        js::Json::Bool(value) => f64::from(*value),
        other => js::number(&string(other)),
    }
}

#[derive(Serialize)]
struct Log {
    slug: String,
    title: String,
    date: String,
    description: String,
    tags: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Collection {
    id: String,
    slug: String,
    title: String,
    description: String,
    official: bool,
    cover_url: Option<String>,
    owner_user_id: Option<String>,
    owner: Option<Named>,
    books: Vec<Book>,
    can_edit: bool,
}

#[derive(Serialize)]
struct Album {
    id: String,
    title: String,
    cover: String,
    /// Two more pictures of it.
    prints: Vec<String>,
    /// What a search looks through.
    words: String,
    images: usize,
    videos: usize,
    total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playlist {
    id: String,
    name: String,
    kind: String,
    item_count: i32,
    updated_at: At,
    role: &'static str,
}

#[derive(Serialize)]
struct Reading {
    books: Vec<Unfinished>,
    goal: Option<Goal>,
    year: i64,
}

/// A book somebody is in the middle of (`ContinueBook`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Unfinished {
    pub(super) slug: String,
    pub(super) title: String,
    cover_url: Option<String>,
    hue: u32,
    page: i32,
    pages: i32,
    pub(super) percent: f64,
    /// Milliseconds since 1970.
    pub(super) updated_at: i64,
}

#[derive(Serialize)]
pub(super) struct Goal {
    year: i32,
    unit: String,
    target: i32,
    books: i64,
    pages: i64,
    done: i64,
}

async fn front(ctx: Ctx, (): ()) -> Result<Json<Front>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let (books, posts, collections, albums, playlists, reading) = tokio::try_join!(
        // An admin manages the hidden ones too.
        books(&ctx, ctx.is_admin()),
        logs(&ctx),
        collections(&ctx, viewer),
        albums(&ctx),
        async {
            match viewer {
                Some(viewer) => playlists(&ctx, viewer).await.map(Some),
                None => Ok(None),
            }
        },
        async {
            let Some(viewer) = viewer else { return Ok(None) };
            let year = At::now().date().0;
            let (books, goal) = tokio::try_join!(continue_reading(&ctx, viewer, 6), goal(&ctx, viewer, year))?;
            Ok(Some(Reading { books, goal, year }))
        },
    )?;
    Ok(Json(Front { books, posts, collections, albums, playlists, reading }))
}

/// `listAllBooks`, or with `all` `listAllBooksForAdmin`: the hidden ones too, each with its contents.
async fn books(app: &App, all: bool) -> Result<Vec<Book>, Fail> {
    if all {
        let sql = format!(
            r#"select {BOOK}, d.toc, d.hidden from library_document d
                left join "user" u on u.id = d."uploadedByUserId"
                order by d.position, d.title collate "en-x-icu", d."createdAt" desc"#
        );
        let rows = app.db.all("libraryDocument.shelfOfAll", &sql, &[]).await?;
        let book = |row: &Row| Ok(Book { hidden: row.try_get(15)?, ..Book::read(row, row.try_get(14)?)? });
        return rows.iter().map(book).collect();
    }
    // By the shelf's own order, then by title.
    let sql =
        format!(r#"select {BOOK} from {BOOKS} order by d.position, d.title collate "en-x-icu", d."createdAt" desc"#);
    app.db.all("libraryDocument.shelf", &sql, &[]).await?.iter().map(|row| Book::read(row, None)).collect()
}

async fn logs(app: &App) -> Result<Vec<Log>, Fail> {
    let sql = r#"select slug, title, date, description, tags from blog_post
        where status = 'published' and "publishedAt" <= $1 and not "newsroomOnly" order by date desc"#;
    let log = |row: &Row| {
        Ok(Log {
            slug: row.try_get(0)?,
            title: row.try_get(1)?,
            date: row.try_get(2)?,
            description: row.try_get(3)?,
            tags: row.try_get::<_, Option<_>>(4)?.unwrap_or_default(),
        })
    };
    app.db.all("blogPost.list", sql, &[&At::now()]).await?.iter().map(log).collect()
}

pub(super) async fn collections(ctx: &Ctx, viewer: Option<&str>) -> Result<Vec<Collection>, Fail> {
    let sql = r#"select c.id, c.slug, c.title, c.description, c.official, coalesce(c."coverKey", '') <> '',
            c."ownerUserId", u.id is not null, u.handle, u.name,
            array(select i."bookSlug" from library_collection_item i where i."collectionId" = c.id order by i.position)
        from library_collection c left join "user" u on u.id = c."ownerUserId"
        where not c.hidden order by c.official desc, c.position, c."createdAt" desc"#;
    let rows = ctx.db.all("libraryCollection.list", sql, &[]).await?;
    let slugs = rows.iter().map(|row| Ok(row.try_get(10)?)).collect::<Result<Vec<Vec<String>>, Fail>>()?;
    let mut books: HashMap<String, Book> = HashMap::new();
    let mut wanted: Vec<String> = slugs.iter().flatten().cloned().collect();
    wanted.sort_unstable();
    wanted.dedup();
    if !wanted.is_empty() {
        let sql = format!("select {BOOK}, d.toc from {BOOKS} and d.slug = any($1)");
        for row in &ctx.db.all("libraryDocument.ofCollections", &sql, &[&wanted]).await? {
            let book = Book::read(row, row.try_get(14)?)?;
            books.insert(book.slug.clone(), book);
        }
    }
    let collection = |(row, slugs): (&Row, Vec<String>)| {
        let id: String = row.try_get(0)?;
        let owner: Option<String> = row.try_get(6)?;
        let is_owned: bool = row.try_get(7)?;
        Ok(Collection {
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            official: row.try_get(4)?,
            cover_url: cover(&id, row.try_get(5)?),
            owner: if is_owned { Some(Named { handle: row.try_get(8)?, name: row.try_get(9)? }) } else { None },
            books: slugs.iter().filter_map(|slug| books.get(slug).cloned()).collect(),
            can_edit: viewer.is_some_and(|viewer| ctx.is_admin() || owner.as_deref() == Some(viewer)),
            owner_user_id: owner,
            id,
        })
    };
    rows.iter().zip(slugs).map(collection).collect()
}

async fn albums(app: &App) -> Result<Vec<Album>, Fail> {
    let sql = r#"select a.id, a.slug, a.title, a.description, s."thumbKey", s.alt, s.type = 'video'
        from album a join album_slide s on s."albumId" = a.id
        order by a.position, a."createdAt", a.id, s.position"#;
    // `albumAssetUrl`.
    let url = |key: &str| {
        let name = key.strip_prefix("albums/").unwrap_or(key);
        match app.build.cdn.as_str() {
            "" => format!("/api/albums/asset/{name}"),
            cdn => format!("{cdn}/albums/{name}"),
        }
    };
    let mut albums: Vec<(String, Album)> = Vec::new();
    for row in &app.db.all("album.list", sql, &[]).await? {
        let (key, thumb): (String, String) = (row.try_get(0)?, url(row.try_get(4)?));
        if albums.last().is_none_or(|(known, _)| *known != key) {
            let album = Album {
                id: row.try_get(1)?,
                title: row.try_get(2)?,
                cover: thumb.clone(),
                prints: Vec::new(),
                words: row.try_get(3)?,
                images: 0,
                videos: 0,
                total: 0,
            };
            albums.push((key, album));
        }
        if let Some((_, album)) = albums.last_mut() {
            if matches!(album.total, 1 | 2) {
                album.prints.push(thumb);
            }
            album.words.push(' ');
            album.words.push_str(row.try_get(5)?);
            *if row.try_get(6)? { &mut album.videos } else { &mut album.images } += 1;
            album.total += 1;
        }
    }
    Ok(albums.into_iter().map(|(_, album)| album).collect())
}

async fn playlists(app: &App, viewer: &str) -> Result<Vec<Playlist>, Fail> {
    let sql = r#"select p.id, p.name, p.kind, p."itemCount", p."updatedAt", p."userId" = $1 from playlist p
        where p.kind = 'video' and (p."userId" = $1 or exists (select 1 from playlist_collaborator c
            where c."playlistId" = p.id and c."userId" = $1)) order by p."updatedAt" desc"#;
    let playlist = |row: &Row| {
        Ok(Playlist {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            kind: row.try_get(2)?,
            item_count: row.try_get(3)?,
            updated_at: row.try_get(4)?,
            role: if row.try_get(5)? { "owner" } else { "collaborator" },
        })
    };
    app.db.all("playlist.own", sql, &[&viewer]).await?.iter().map(playlist).collect()
}

pub(super) async fn goal(app: &App, viewer: &str, year: i64) -> Result<Option<Goal>, Fail> {
    let sql = r#"select g.year, g.unit::text, g.target, count(e.id), coalesce(sum(e.pages), 0)
        from reading_goal g left join reading_shelf_entry e on e."userId" = g."userId" and e.shelf = 'read'
            and e."finishedAt" >= $3 and e."finishedAt" < $4
        where g."userId" = $1 and g.year = $2 group by g.id"#;
    let start = |year: i64| At::parse(&format!("{year:04}-01-01")).ok_or_else(|| Fail::broke("no such year"));
    let args: [&dyn Arg; 4] = [&viewer, &(year as i32), &start(year)?, &start(year + 1)?];
    let Some(row) = app.db.one("readingGoal.progress", sql, &args).await? else { return Ok(None) };
    let (unit, books, pages): (String, i64, i64) = (row.try_get(1)?, row.try_get(3)?, row.try_get(4)?);
    let done = if unit == "books" { books } else { pages };
    Ok(Some(Goal { year: row.try_get(0)?, unit, target: row.try_get(2)?, books, pages, done }))
}

/// `listContinueReading`: the books they opened last and have not finished.
pub(super) async fn continue_reading(app: &App, viewer: &str, most: usize) -> Result<Vec<Unfinished>, Fail> {
    let sql = r#"select d.id, d.slug, d.title, coalesce(d."coverKey", '') <> '', d.pages, m.page, m.location, m."updatedAt"
        from (select "docSlug", page, location, "updatedAt", id from library_reader_mark
            where "userId" = $1 and kind = 'place' and "deletedAt" is null order by "updatedAt" desc, id limit 24) as m
        join library_document d on d.slug = m."docSlug" and not d.hidden
        order by m."updatedAt" desc, m.id"#;
    let mut books = Vec::new();
    for row in &app.db.all("libraryReaderMark.places", sql, &[&viewer]).await? {
        let (id, pages, page): (&str, i32, i32) = (row.try_get(0)?, row.try_get(4)?, row.try_get(5)?);
        let percent = row.try_get::<_, Option<&str>>(6)?.and_then(percent_of_place);
        let percent = percent.unwrap_or_else(|| percent_read(page, pages));
        if percent < 95.0 {
            books.push(Unfinished {
                slug: row.try_get(1)?,
                title: row.try_get(2)?,
                cover_url: cover(id, row.try_get(3)?),
                hue: hue(id),
                page,
                pages,
                percent,
                updated_at: row.try_get::<_, At>(7)?.0,
            });
        }
    }
    books.truncate(most);
    Ok(books)
}

/// How far through an EPUB a place is, which the place says itself: `e1:2:7/310:455` is 45.5%.
fn percent_of_place(place: &str) -> Option<f64> {
    let (section, rest) = place.strip_prefix("e1:")?.split_once(':')?;
    let (at, rest) = rest.split_once('/')?;
    let (of, through) = rest.split_once(':')?;
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let is_place = [section, at, of, through].into_iter().all(is_number);
    is_place.then(|| (js::number(through) / 10.0 + 0.5).floor().min(100.0))
}

fn percent_read(page: i32, pages: i32) -> f64 {
    if pages <= 0 || page <= 0 {
        return 0.0;
    }
    (f64::from(page.min(pages)) / f64::from(pages) * 100.0 + 0.5).floor()
}

#[derive(Serialize)]
struct GamesFront {
    member: Option<Shelves>,
}

/// `LibraryPage`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shelves {
    recent_ids: Vec<String>,
    collections: Vec<Shelf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    playtime: Option<Playtime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    friends: Option<Friends>,
    pending_trades: i64,
}

#[derive(Serialize)]
struct Shelf {
    name: String,
    ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playtime {
    playtime_privacy: String,
    notice_dismissed: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Friends {
    followed: usize,
    in_game: Vec<InGame>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct InGame {
    user: Friend,
    game: Title,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    user_id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    game_id: String,
    title: String,
}

/// Something a friend did (`ActivityEvent`).
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    kind: &'static str,
    at: At,
    user: Friend,
    game_id: String,
    game_title: String,
    detail: Detail,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Detail {
    Text(String),
    Number(i64),
}

/// The member's own shelves of games and what their friends play. Nothing for somebody who is not signed in.
async fn games(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = match ctx.member() {
        Some(user) => Some(shelves(&ctx, &user.id).await?),
        None => None,
    };
    Ok(Reply::json(&GamesFront { member })?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn shelves(app: &App, me: &str) -> Result<Shelves, Fail> {
    let args: [&dyn Arg; 1] = [&me];
    let recent = r#"select "gameId" from game_playtime where "userId" = $1
        order by "lastPlayedAt" desc, "gameId" limit 10"#;
    // The favourites first, the others from A to Z.
    let collections = r#"select collection, array_agg("gameId" order by "gameId" collate "C") from game_collection_item
        where "userId" = $1 group by collection
        order by collection <> 'favorites', lower(collection collate "en-x-icu") collate "en-x-icu""#;
    let playtime = r#"select "playtimePrivacy", "playtimeNoticeDismissedAt" is not null from "user" where id = $1"#;
    let trades = r#"select count(*) from card_trade where "toId" = $1 and status = 'PENDING' and "expiresAt" > $2"#;
    let (now, playtime) = (At::now(), app.db.one("user.playtimeSettings", playtime, &args));
    let trades_args: [&dyn Arg; 2] = [&me, &now];
    let playtime = async {
        Ok(playtime.await.unwrap_or_else(|error| {
            eprintln!("[api] playtime settings: {error:?}");
            None
        }))
    };
    // The page does not wait for them: without them it asks again.
    let friends = async {
        match tokio::time::timeout(Duration::from_millis(150), friends(app, me)).await {
            Ok(Ok(friends)) => Ok(Some(friends)),
            Ok(Err(error)) => {
                eprintln!("[api] friends in games: {error:?}");
                Ok(None)
            }
            Err(_) => Ok(None),
        }
    };
    let (recent, collections, playtime, friends, trades) = tokio::try_join!(
        app.db.all("gamePlaytime.recent", recent, &args),
        app.db.all("gameCollectionItem.own", collections, &args),
        playtime,
        friends,
        app.db.one("cardTrade.pending", trades, &trades_args),
    )?;
    let shelf = |row: &Row| Ok(Shelf { name: row.try_get(0)?, ids: row.try_get(1)? });
    let playtime = playtime.map(|row| {
        let setting: String = row.try_get(0)?;
        let is_known = ["public", "followers", "private"].contains(&setting.as_str());
        Ok::<_, Fail>(Playtime {
            playtime_privacy: if is_known { setting } else { "public".to_owned() },
            notice_dismissed: row.try_get(1)?,
        })
    });
    Ok(Shelves {
        recent_ids: recent.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?,
        collections: collections.iter().map(shelf).collect::<Result<_, Fail>>()?,
        playtime: playtime.transpose()?,
        friends,
        pending_trades: trades.map_or(Ok(0), |row| row.try_get(0))?,
    })
}

/// `leaderboardHiddenUserIds`: who is on no board, by choice or because their account is closed.
async fn off_the_boards(app: &App) -> Result<Arc<Vec<String>>, Fail> {
    let load = async || {
        let chosen = r#"select "userId" from user_profile where "hideFromLeaderboards" order by id limit 5000"#;
        let closed = r#"select id from "user" where "bannedUntil" > $1 or "deletionScheduledAt" is not null
            order by id limit 5000"#;
        let now = At::now();
        let args: [&dyn Arg; 1] = [&now];
        let (chosen, closed) = tokio::try_join!(
            app.db.all("userProfile.offBoards", chosen, &[]),
            app.db.all("user.offBoards", closed, &args),
        )?;
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        for row in chosen.iter().chain(&closed) {
            let id: String = row.try_get(0)?;
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
        ids.truncate(5000);
        Ok(ids)
    };
    app.cache.get("leaderboard:hidden-users", Keep::ms(60_000).here(), load).await
}

/// Somebody they follow, and whether what they play may be seen.
struct Followed {
    friend: Friend,
    shows_play: bool,
}

/// `getFriendActivity`: whom of those they follow plays now, and what those did lately. A block between two, whoever
/// it is by, hides each from the other, and an account that is closed is not there.
async fn friends(app: &App, me: &str) -> Result<Friends, Fail> {
    let now = At::now();
    let sql = format!(
        r#"select u."playtimePrivacy", {} from (select f."followingId" from follow f join "user" t on t.id = f."followingId"
                where f."followerId" = $1 and t."deletionScheduledAt" is null
                    and (t."bannedUntil" is null or t."bannedUntil" <= $2)
                order by f."createdAt" desc, f.id limit 200) as m
            cross join {} where u.id = m."followingId" and u.id <> 'deleted-user'
                and u."banReason" is distinct from 'account_deleted'
                and not exists (select 1 from user_block b where (b."blockerId" = $1 and b."blockedId" = u.id)
                    or (b."blockerId" = u.id and b."blockedId" = $1))"#,
        people::COLUMNS,
        people::FROM,
    );
    let mut people: HashMap<String, Followed> = HashMap::new();
    for row in &app.db.all("follow.players", &sql, &[&me, &now]).await? {
        let person = Person::read(app, row, 1)?;
        let friend = Friend {
            user_id: person.id.clone(),
            name: person.name.or(person.handle.clone()).unwrap_or_else(|| "Player".to_owned()),
            handle: person.handle,
            image: person.image,
        };
        let shows_play = matches!(row.try_get(0)?, "public" | "followers");
        people.insert(person.id, Followed { friend, shows_play });
    }
    if people.is_empty() {
        return Ok(Friends::default());
    }
    let ids: Vec<String> = people.keys().cloned().collect();
    // Who is on no board shows nothing that would be on one.
    let hidden = off_the_boards(app).await?;
    let on_boards: Vec<String> = ids.iter().filter(|id| !hidden.contains(id)).cloned().collect();
    let (since, played_since) = (now.plus(-14 * DAY), now.plus(-7 * DAY));
    let achievements = r#"select "userId", "achievementId", "unlockedAt" from user_achievement
        where "userId" = any($1) and "unlockedAt" >= $2 order by "unlockedAt" desc, id limit 40"#;
    let badges = r#"select "userId", "gameId", foil, level::int, "craftedAt" from game_badge
        where "userId" = any($1) and "craftedAt" >= $2 order by "craftedAt" desc, "userId", "gameId", foil limit 40"#;
    let reviews = r#"select "userId", "gameId", stars, "createdAt" from game_review
        where "userId" = any($1) and "createdAt" >= $2 and "moderatedAt" is null order by "createdAt" desc, id limit 40"#;
    let threads = r#"select "authorId", "gameId", id, title, "createdAt" from game_thread
        where "authorId" = any($1) and "createdAt" >= $2 order by "createdAt" desc, id limit 40"#;
    let played = r#"select "userId", "gameId", sum(seconds), max(day) from (
            select "userId", "gameId", seconds, day from game_playtime_day where "userId" = any($1) and day >= $2::date
            order by "userId", "gameId", day limit 600) as lately
        group by "userId", "gameId""#;
    let live = r#"select "userId", "gameId" from game_playtime
        where "userId" = any($1) and "lastHeartbeatAt" >= $2 order by "lastHeartbeatAt" desc"#;
    let playing_since = now.plus(-90_000);
    let boards: [&dyn Arg; 2] = [&on_boards, &since];
    let all: [&dyn Arg; 2] = [&ids, &since];
    let (played_args, live_args): ([&dyn Arg; 2], [&dyn Arg; 2]) = ([&ids, &played_since], [&ids, &playing_since]);
    let (achievements, badges, reviews, threads, played, live) = tokio::try_join!(
        app.db.all("userAchievement.lately", achievements, &boards),
        app.db.all("gameBadge.lately", badges, &boards),
        app.db.all("gameReview.lately", reviews, &all),
        app.db.all("gameThread.lately", threads, &all),
        app.db.all("gamePlaytimeDay.lately", played, &played_args),
        app.db.all("gamePlaytime.now", live, &live_args),
    )?;

    let titles = &app.build.titles;
    let mut events: Vec<Event> = Vec::new();
    // What it is about has to be on the site still.
    let mut add = |by: &str, game: &str, kind, id: String, at, detail, thread_id| {
        if let (Some(person), Some(title)) = (people.get(by), titles.get(game)) {
            let (user, game_id, game_title) = (person.friend.clone(), game.to_owned(), title.title.clone());
            events.push(Event { id, kind, at, user, game_id, game_title, detail, thread_id });
        }
    };
    for row in &badges {
        let (by, game, foil): (&str, &str, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let level = Detail::Number(row.try_get::<_, i32>(3)?.into());
        add(by, game, "badge", format!("badge:{by}:{game}:{foil}"), row.try_get(4)?, level, None);
    }
    for row in &reviews {
        let (by, game): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
        let stars = Detail::Number(row.try_get::<_, i32>(2)?.into());
        add(by, game, "review", format!("review:{by}:{game}"), row.try_get(3)?, stars, None);
    }
    for row in &threads {
        let (by, game, id): (&str, &str, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let title = Detail::Text(row.try_get(3)?);
        add(by, game, "thread", format!("thread:{id}"), row.try_get(4)?, title, Some(id));
    }
    for row in &played {
        let (by, game): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
        if people.get(by).is_some_and(|person| person.shows_play) {
            let seconds = Detail::Number(row.try_get(2)?);
            add(by, game, "played", format!("played:{by}:{game}"), row.try_get(3)?, seconds, None);
        }
    }
    for row in &achievements {
        let (by, id): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
        if let (Some(person), Some(one)) = (people.get(by), app.build.achievements.iter().find(|one| one.id == id)) {
            events.push(Event {
                id: format!("ach:{by}:{id}"),
                kind: "achievement",
                at: row.try_get(2)?,
                user: person.friend.clone(),
                game_id: String::new(),
                game_title: String::new(),
                detail: Detail::Text(one.name.clone()),
                thread_id: None,
            });
        }
    }
    let mut playing = HashSet::new();
    let mut in_game = Vec::new();
    for row in &live {
        let (by, game): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        if let (Some(person), Some(title)) = (people.get(&by).filter(|person| person.shows_play), titles.get(&game))
            && playing.insert(by)
        {
            in_game.push(InGame {
                user: person.friend.clone(),
                game: Title { game_id: game, title: title.title.clone() },
            });
        }
    }
    Ok(Friends { followed: people.len(), in_game, events: newest(app, events).await? })
}

/// The thirty newest. What a day of play is dated by is the day, so many are of one moment, and those go by their ids
/// as `localeCompare` has them.
async fn newest(app: &App, events: Vec<Event>) -> Result<Vec<Event>, Fail> {
    if events.len() < 2 {
        return Ok(events);
    }
    let times: Vec<At> = events.iter().map(|event| event.at).collect();
    let ids: Vec<String> = events.iter().map(|event| event.id.clone()).collect();
    let sql = r#"select e.place from lateral unnest($1, $2) with ordinality as e(at, id, place)
        order by e.at desc, e.id collate "en-x-icu" limit 30"#;
    let order = app.db.all("activity.newest", sql, &[&times, &ids]).await?;
    order.iter().map(|row| Ok(events[row.try_get::<_, i64>(0)? as usize - 1].clone())).collect()
}

#[derive(Serialize)]
struct Subscriptions {
    subscriptions: Vec<Subscription>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Subscription {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) target: String,
    /// Of a story of the news, while there is one.
    pub(super) title: Option<String>,
    pub(super) in_app: bool,
    pub(super) email: bool,
    pub(super) created_at: At,
}

/// What they want to hear of when there is more to read.
async fn subscriptions(ctx: Ctx, (): ()) -> Result<Json<Subscriptions>, Fail> {
    let sql = r#"select r.id, r.kind, r.target, s.title, r."inApp", r.email, r."createdAt"
        from (select * from reading_subscription where "userId" = $1 order by "createdAt", id limit 100) as r
        left join news_story s on r.kind = 'news_story' and s.slug = r.target
        where r.kind in ('blog', 'blog_tag', 'news_category', 'news_story') order by r."createdAt", r.id"#;
    let rows = ctx.db.all("readingSubscription.own", sql, &[&ctx.me()?.id]).await?;
    let subscriptions = rows.iter().map(|row| {
        Ok(Subscription {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            target: row.try_get(2)?,
            title: row.try_get(3)?,
            in_app: row.try_get(4)?,
            email: row.try_get(5)?,
            created_at: row.try_get(6)?,
        })
    });
    Ok(Json(Subscriptions { subscriptions: subscriptions.collect::<Result<_, Fail>>()? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_says_how_far_through_it_is() {
        assert_eq!((percent_of_place("e1:2:7/310:455"), percent_of_place("e1:0:0/1:9999")), (Some(46.0), Some(100.0)));
        for other in ["", "c4:7", "e1:2:7/310", "e1:2:7/310:", "e1:2:-7/310:4", "e1:2:7/310:4:5"] {
            assert_eq!(percent_of_place(other), None, "{other}");
        }
        assert_eq!(
            [percent_read(1, 3), percent_read(0, 3), percent_read(9, 3), percent_read(1, 0)],
            [33.0, 0.0, 100.0, 0.0]
        );
    }

    #[test]
    fn chapters_are_read_as_javascript_reads_them() {
        let read = |json: &str| {
            let read = chapter(&js::Json::parse(json.as_bytes()).unwrap());
            read.map(|chapter| (chapter.title, chapter.page, chapter.depth))
        };
        assert_eq!(read(r#"{"title":"A","page":"12","depth":1}"#), Some(("A".into(), 12.0, Some(1.0))));
        assert_eq!(read(r#"{"title":7,"depth":"1"}"#), Some(("7".into(), 0.0, None)));
        assert_eq!((read(r#"{"title":"A","page":"x"}"#), read(r#"{"page":1}"#), read("3")), (None, None, None));
    }
}
