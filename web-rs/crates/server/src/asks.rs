//! The answers pages are drawn from. Those that are the same for every signed-out reader are kept about as long as
//! Cloudflare keeps the page: one that is past it is used again while a new one is fetched.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use http::{HeaderMap, header};
use site_ui::pages::{Answer, Answers};

use crate::proxy::Upstream;

/// After this React draws the page.
const TIMEOUT: Duration = Duration::from_secs(15);
const FRESH: Duration = Duration::from_secs(30);
const STALE: Duration = Duration::from_secs(150);
/// Searches make any number of addresses. The oldest answers go first.
const MOST: usize = 512;

pub struct Asks {
    app: Arc<Upstream>,
    kept: Arc<Mutex<HashMap<String, Entry>>>,
}

struct Entry {
    at: Instant,
    renewing: bool,
    answer: Answer,
}

impl Asks {
    pub fn new(app: Arc<Upstream>) -> Self {
        Self { app, kept: Arc::default() }
    }

    /// The answers to `paths`, all asked at once. `shared` ones are nobody's in particular. None if one did not come.
    /// `{me}` in a path is the reader's own id, asked for first; `-`, which is nobody's, for a session that has ended.
    pub async fn answers(&self, paths: &[String], reader: &HeaderMap, shared: bool) -> Option<Answers> {
        let me = if paths.iter().any(|path| path.contains("{me}")) {
            self.app.viewer(reader).await?.viewer.user.map(|user| user.id)
        } else {
            None
        };
        let me = me.as_deref().unwrap_or("-");
        let one = async |path: &String| {
            let path = &path.replace("{me}", me);
            if shared { self.shared(path, reader).await } else { self.app.get(path, reader).await }
        };
        let answers = tokio::time::timeout(TIMEOUT, join_all(paths.iter().map(one))).await.ok()?;
        answers.into_iter().collect::<Option<Vec<_>>>().map(Answers)
    }

    /// [`Asks::answers`], then whatever `then` names from them.
    pub async fn answers_then(
        &self,
        paths: &[String],
        then: Option<impl Fn(&Answers) -> Vec<String>>,
        reader: &HeaderMap,
        shared: bool,
    ) -> Option<Answers> {
        let mut answers = self.answers(paths, reader, shared).await?;
        if let Some(then) = then {
            let more = then(&answers);
            answers.0.extend(self.answers(&more, reader, shared).await?.0);
        }
        Some(answers)
    }

    async fn shared(&self, path: &str, reader: &HeaderMap) -> Option<Answer> {
        let mut nobody = reader.clone();
        nobody.remove(header::COOKIE);
        let mut renew = false;
        if let Some(entry) = lock(&self.kept).get_mut(path)
            && entry.at.elapsed() < STALE
        {
            if entry.at.elapsed() < FRESH || entry.renewing {
                return Some(entry.answer.clone());
            }
            entry.renewing = true;
            renew = true;
        }
        if !renew {
            return fetch(&self.app, &self.kept, path, &nobody).await;
        }
        let (app, kept, path) = (self.app.clone(), self.kept.clone(), path.to_owned());
        let old = lock(&kept).get(&path).map(|entry| entry.answer.clone());
        tokio::spawn(async move {
            let new = tokio::time::timeout(TIMEOUT, fetch(&app, &kept, &path, &nobody)).await;
            if !matches!(new, Ok(Some(_)))
                && let Some(entry) = lock(&kept).get_mut(&path)
            {
                entry.renewing = false;
            }
        });
        old
    }
}

/// Asks, and keeps the answer unless the app failed.
async fn fetch(app: &Upstream, kept: &Mutex<HashMap<String, Entry>>, path: &str, reader: &HeaderMap) -> Option<Answer> {
    let answer = app.get(path, reader).await?;
    if matches!(answer.status, 200 | 404 | 410) {
        let mut kept = lock(kept);
        if kept.len() >= MOST && !kept.contains_key(path) {
            kept.retain(|_, entry| entry.at.elapsed() < STALE);
            if kept.len() >= MOST
                && let Some(oldest) = kept.iter().min_by_key(|(_, entry)| entry.at).map(|(path, _)| path.clone())
            {
                kept.remove(&oldest);
            }
        }
        kept.insert(path.to_owned(), Entry { at: Instant::now(), renewing: false, answer: answer.clone() });
    }
    Some(answer)
}

fn lock(kept: &Mutex<HashMap<String, Entry>>) -> MutexGuard<'_, HashMap<String, Entry>> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}
