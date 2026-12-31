//! Making the pool, and how a bot looks: `createBot`, `dressNewBot`, the refresh run.

use site_api::cache;
use site_api::fail::Fail;
use site_api::id;
use site_api::js::At;
use tokio::sync::OnceCell;

use super::config::{self, AvatarKind, Settings};
use super::persona::{self, TABLES};
use super::prompts::Queries;
use super::{Bots, limited};

struct Profile {
    id: String,
    handle: String,
    name: String,
    image: Option<String>,
    bio: String,
    banner: Option<String>,
    persona: String,
    created: At,
}

/// A change to a bot's profile; what is None stays.
#[derive(Default)]
struct Patch {
    name: Option<String>,
    persona: Option<String>,
    image: Option<String>,
    bio: Option<String>,
    banner: Option<(String, i32)>,
}

impl Patch {
    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.persona.is_none()
            && self.image.is_none()
            && self.bio.is_none()
            && self.banner.is_none()
    }
}

/// The persona's searches, asked of the model at most once.
struct Searches<'a> {
    persona: &'a str,
    found: OnceCell<Queries>,
}

impl<'a> Searches<'a> {
    fn of(persona: &'a str) -> Self {
        Searches { persona, found: OnceCell::new() }
    }

    async fn get(&self, bots: &Bots<'_>) -> &Queries {
        let asked =
            async { if self.persona.is_empty() { Queries::default() } else { bots.image_queries(self.persona).await } };
        self.found.get_or_init(|| asked).await
    }
}

fn take(budget: &mut i64) -> bool {
    if *budget <= 0 {
        return false;
    }
    *budget -= 1;
    true
}

impl Bots<'_> {
    /// One time in five a general subject even when the persona has its own.
    fn query<'a>(&self, list: &'a [String], general: &'a [String]) -> &'a str {
        if list.is_empty() || self.rng.next() < 0.2 {
            config::pick(general, self.rng.next())
        } else {
            self.rng.item(list)
        }
    }

    /// A new avatar of a freshly drawn kind.
    async fn new_avatar(
        &self,
        bot: &str,
        handle: &str,
        name: &str,
        searches: &Searches<'_>,
        budget: &mut i64,
        again: bool,
    ) -> Option<String> {
        match config::avatar_kind(self.rng.next()) {
            AvatarKind::Cartoon => {
                let seed = format!("{handle}-{}", self.ctx.now.0);
                let (style, background) = (self.rng.next(), self.rng.next());
                return Some(config::cartoon_url(&seed, style, background));
            }
            AvatarKind::Initials => {
                let name = if name.is_empty() { handle } else { name };
                return Some(config::initials_url(name, self.rng.next()));
            }
            AvatarKind::Photo => {}
        }
        if !take(budget) {
            return None;
        }
        let queries = searches.get(self).await;
        let query = self.query(&queries.avatar, &TABLES.avatar_queries);
        let photo = self.stock_avatar(bot, query).await;
        if photo.is_some() || !again || !take(budget) {
            return photo;
        }
        let query = config::pick(&TABLES.avatar_queries, self.rng.next());
        self.stock_avatar(bot, query).await
    }

    async fn new_banner(&self, bot: &str, searches: &Searches<'_>, budget: &mut i64) -> Option<(String, i32)> {
        if !take(budget) {
            return None;
        }
        let queries = searches.get(self).await;
        let query = self.query(&queries.banner, &TABLES.banner_queries);
        self.stock_banner(bot, query).await
    }

    async fn update_profile(&self, bot: &str, patch: &Patch) -> Result<(), Fail> {
        let db = &self.ctx.db;
        if patch.name.is_some() || patch.image.is_some() || patch.persona.is_some() {
            db.all(
                "jobs.bots.user",
                r#"update "user" set name = coalesce($2, name), image = coalesce($3, image),
                     "botPersona" = coalesce($4, "botPersona"), "updatedAt" = $5 where id = $1 and "isBot""#,
                &[&bot, &patch.name, &patch.image, &patch.persona, &self.ctx.now],
            )
            .await?;
        }
        if patch.bio.is_some() || patch.banner.is_some() {
            let (url, size) = patch.banner.as_ref().map(|(url, size)| (url.clone(), *size)).unzip();
            db.all(
                "jobs.bots.profile",
                r#"insert into user_profile (id, "userId", bio, "bannerUrl", "bannerSizeBytes", "updatedAt")
                   values ($1, $2, $3, $4, $5, $6)
                   on conflict ("userId") do update set bio = coalesce($3, user_profile.bio),
                     "bannerUrl" = coalesce($4, user_profile."bannerUrl"),
                     "bannerSizeBytes" = coalesce($5, user_profile."bannerSizeBytes"), "updatedAt" = $6"#,
                &[&id::cuid(), &bot, &patch.bio, &url, &size, &self.ctx.now],
            )
            .await?;
        }
        // The feed's cached author carries the name and the avatar.
        self.ctx.app().await?.cache.drop_key(&cache::display_key(bot)).await;
        Ok(())
    }

    /// Writes a change, then deletes the pictures it replaced.
    async fn apply(&self, b: &Profile, patch: Patch) -> Result<bool, Fail> {
        if patch.is_empty() {
            return Ok(false);
        }
        self.update_profile(&b.id, &patch).await?;
        if patch.image.is_some() {
            self.remove_avatar(b.image.as_deref()).await;
        }
        if patch.banner.is_some() {
            self.remove_banner(b.banner.as_deref()).await;
        }
        Ok(true)
    }

    async fn unique_handle(&self, suggested: &str) -> Result<String, Fail> {
        let mut handle = config::sanitize_handle(suggested);
        for _ in 0..6 {
            let taken =
                self.ctx.db.one("jobs.bots.handle", r#"select 1 from "user" where handle = $1"#, &[&handle]).await?;
            if taken.is_none() {
                return Ok(handle);
            }
            let suffix = self.rng.below(9000) + 100;
            handle = format!("{}{suffix}", &handle[..handle.len().min(14)]);
        }
        Ok(format!("{}{}", &handle[..handle.len().min(10)], self.ctx.now.0 % 100_000))
    }

    /// A new bot: a persona, a profile in its voice, and its first look.
    async fn create_bot(&self) -> Result<(), Fail> {
        let spec = persona::roll(&self.rng);
        let said = self.profile(&spec).await?;
        let handle = self.unique_handle(&said.handle).await?;
        let persona = spec.compose();
        let (style, background) = (self.rng.next(), self.rng.next());
        // A cartoon, never the old placeholder, which would count as still waiting for its first update.
        let image = config::cartoon_url(&handle, style, background);
        let bio: String = said.bio.chars().take(160).collect();
        let bot = id::cuid();
        let tx = self.ctx.db.begin().await?;
        tx.all(
            "jobs.bots.create",
            r#"insert into "user" (id, name, handle, image, "isBot", "botPersona", "updatedAt")
               values ($1, $2, $3, $4, true, $5, $6)"#,
            &[&bot, &said.name, &handle, &image, &persona, &self.ctx.now],
        )
        .await?;
        tx.all(
            "jobs.bots.create.profile",
            r#"insert into user_profile (id, "userId", bio, "updatedAt") values ($1, $2, $3, $4)"#,
            &[&id::cuid(), &bot, &bio, &self.ctx.now],
        )
        .await?;
        tx.commit().await?;
        println!("[bots] created {handle}");
        if let Err(why) = self.dress(&bot, &handle, &said.name, &persona).await {
            eprintln!("[bots] look failed: {why:?}");
        }
        Ok(())
    }

    /// The first look: an avatar of a drawn kind and, two times in three, a banner.
    async fn dress(&self, bot: &str, handle: &str, name: &str, persona: &str) -> Result<(), Fail> {
        if !self.cfg.refresh {
            return Ok(());
        }
        let (mut budget, searches, mut patch) = (2, Searches::of(persona), Patch::default());
        patch.image = self.new_avatar(bot, handle, name, &searches, &mut budget, false).await;
        if config::wants_banner(self.rng.next()) {
            patch.banner = self.new_banner(bot, &searches, &mut budget).await;
        }
        if !patch.is_empty() {
            self.update_profile(bot, &patch).await?;
        }
        Ok(())
    }

    async fn create_one(&self) {
        if let Err(why) = self.create_bot().await {
            eprintln!("[bots] create failed: {why:?}");
        }
    }

    /// Tops the pool up, at most one batch a pass. A lower target never deletes a bot.
    pub async fn maintain_pool(&self, s: Settings) -> Result<(), Fail> {
        let row = self.ctx.db.one("jobs.bots.count", r#"select count(*) from "user" where "isBot""#, &[]).await?;
        let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
        if count >= s.target {
            return Ok(());
        }
        let make = s.batch.min(s.target - count);
        println!("[bots] minting {make}: {count} of {}", s.target);
        limited(self.cfg.concurrency, (0..make).map(|_| self.create_one()).collect()).await;
        Ok(())
    }

    /// Bots on the old placeholder get a new avatar and maybe a banner.
    async fn first_updates(&self, pending: &[&Profile]) {
        let mut budget = 6;
        for b in pending.iter().take(4) {
            let persona = persona::prompt_persona(&b.persona, &b.id);
            let searches = Searches::of(&persona);
            let mut patch = Patch {
                image: self.new_avatar(&b.id, &b.handle, &b.name, &searches, &mut budget, true).await,
                ..Patch::default()
            };
            // Still a placeholder: tried again next run, and drift keeps waiting.
            if patch.image.is_none() {
                continue;
            }
            if b.banner.is_none() && config::wants_banner(self.rng.next()) {
                patch.banner = self.new_banner(&b.id, &searches, &mut budget).await;
            }
            if let Err(why) = self.apply(b, patch).await {
                eprintln!("[bots] first update failed: {why:?}");
            }
        }
    }

    /// A bot from before name styles gets one, and a name written in it.
    async fn restyle(&self, pending: &[&Profile]) {
        let tasks = pending.iter().take(8).map(|b| self.restyle_one(b)).collect();
        limited(self.cfg.concurrency, tasks).await;
    }

    async fn restyle_one(&self, b: &Profile) {
        let style = persona::name_style(self.rng.next());
        let persona = persona::with_name_style(&b.persona, style);
        let done = async {
            let name = self.styled_name(&persona::prompt_persona(&persona, &b.id), &b.name).await?;
            let patch = Patch { name: Some(name), persona: Some(persona), ..Patch::default() };
            self.update_profile(&b.id, &patch).await
        };
        if let Err(why) = done.await {
            eprintln!("[bots] restyle failed: {why:?}");
        }
    }

    async fn profiles(&self) -> Result<Vec<Profile>, Fail> {
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.profiles",
                r#"select u.id, coalesce(u.handle, u.id), coalesce(u.name, ''), u.image, coalesce(p.bio, ''),
                     p."bannerUrl", coalesce(u."botPersona", ''), u."createdAt"
                   from "user" u left join user_profile p on p."userId" = u.id where u."isBot""#,
                &[],
            )
            .await?;
        rows.iter()
            .map(|row| {
                Ok(Profile {
                    id: row.try_get(0)?,
                    handle: row.try_get(1)?,
                    name: row.try_get(2)?,
                    image: row.try_get(3)?,
                    bio: row.try_get(4)?,
                    banner: row.try_get(5)?,
                    persona: row.try_get(6)?,
                    created: row.try_get(7)?,
                })
            })
            .collect()
    }

    /// `runRefreshTick`: the one-time passes while a bot waits for one, else the slow drift.
    pub async fn refresh(&self) -> Result<(), Fail> {
        if !self.cfg.refresh || config::is_peak(self.ctx.now) {
            return Ok(());
        }
        let bots = self.rng.shuffled(self.profiles().await?);
        let looks: Vec<&Profile> = bots.iter().filter(|b| config::needs_first_update(b.image.as_deref())).collect();
        let names: Vec<&Profile> =
            bots.iter().filter(|b| !b.persona.is_empty() && !persona::has_name_style(&b.persona)).collect();
        if !looks.is_empty() || !names.is_empty() {
            if !looks.is_empty() {
                self.first_updates(&looks).await;
            }
            if !names.is_empty() {
                self.restyle(&names).await;
            }
            return Ok(());
        }
        let mut budget = self.cfg.refresh_images;
        for b in &bots {
            if b.persona.is_empty() || self.ctx.now.0 - b.created.0 < config::REFRESH_MIN_AGE {
                continue;
            }
            let avatar = config::drifts(self.cfg.avatar_days, &self.rng);
            let banner = config::drifts(self.cfg.banner_days, &self.rng);
            let bio = config::drifts(self.cfg.bio_days, &self.rng);
            let name = config::drifts(self.cfg.name_days, &self.rng);
            // A bot with no banner drifting into one gets it only as often as a new bot does.
            let banner = banner && (b.banner.is_some() || config::wants_banner(self.rng.next()));
            if !avatar && !banner && !bio && !name {
                continue;
            }
            let persona = persona::prompt_persona(&b.persona, &b.id);
            let searches = Searches::of(&persona);
            let mut patch = Patch::default();
            if avatar {
                let image = self.new_avatar(&b.id, &b.handle, &b.name, &searches, &mut budget, false).await;
                patch.image = image.filter(|image| Some(image) != b.image.as_ref());
            }
            if banner {
                patch.banner = self.new_banner(&b.id, &searches, &mut budget).await;
            }
            if bio {
                let said = self.bio(&persona, &b.bio).await.ok().filter(|said| !said.is_empty() && *said != b.bio);
                patch.bio = said.map(|said| said.chars().take(160).collect());
            }
            if name && !b.name.is_empty() {
                patch.name = self.name_variant(&persona, &b.name).await.ok().filter(|said| *said != b.name);
            }
            if let Err(why) = self.apply(b, patch).await {
                eprintln!("[bots] refresh failed: {why:?}");
            }
        }
        Ok(())
    }
}
