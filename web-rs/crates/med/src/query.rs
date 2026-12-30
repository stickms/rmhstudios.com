//! What a page asks of the site's API, on both sides. The server draws from the answers it was given, sends them along,
//! and the browser starts from them: the first drawing of both is the same, and asks for nothing twice.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use serde::de::DeserializeOwned;

use crate::web::{self, Failure};

/// The answers that came with the page: an address to its JSON.
#[derive(Clone, Default)]
pub struct Cache(pub Arc<HashMap<String, Arc<str>>>);

impl Cache {
    pub fn read<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        let text = self.0.get(path)?;
        serde_json::from_str(text).map_err(|error| eprintln(path, &error)).ok()
    }
}

fn eprintln(path: &str, error: &serde_json::Error) {
    #[cfg(feature = "ssr")]
    eprintln!("[rmh-web] {path} is not what the page expects: {error}");
    #[cfg(not(feature = "ssr"))]
    let _ = (path, error);
}

/// One `GET` a component is drawn from. All of it is `Copy`, so a view's closures take it as it is.
pub struct Query<T: 'static> {
    /// The last answer. While another is on its way it stays (`stale`), as `keepPreviousData` does.
    pub data: RwSignal<Option<Arc<T>>>,
    pub error: RwSignal<Option<Failure>>,
    pub stale: RwSignal<bool>,
    again: RwSignal<u32>,
}

impl<T> Clone for Query<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Query<T> {}

impl<T: Send + Sync + 'static> Query<T> {
    /// Asks again: the retry of an error, a live signal, a change that was saved.
    pub fn refetch(&self) {
        self.again.update(|n| *n += 1);
    }
}

/// The answer to `path()`, which is asked again whenever what `path` reads changes. None asks for nothing.
pub fn use_query<T>(path: impl Fn() -> Option<String> + Send + Sync + 'static) -> Query<T>
where
    T: DeserializeOwned + Send + Sync + 'static,
{
    let cache = use_context::<Cache>().unwrap_or_default();
    let first = untrack(&path);
    let initial = first.as_deref().and_then(|path| cache.read::<T>(path)).map(Arc::new);
    // What the data on screen answers.
    let held = StoredValue::new(initial.as_ref().and(first));
    let query = Query {
        data: RwSignal::new(initial),
        error: RwSignal::new(None),
        stale: RwSignal::new(false),
        again: RwSignal::new(0),
    };
    // Answers that come out of order are dropped.
    let asked = StoredValue::new(0_u32);
    Effect::new(move |before: Option<u32>| {
        let again = query.again.get();
        let Some(path) = path() else { return again };
        let retry = before.is_some_and(|before| before != again);
        if !retry && held.with_value(|held| held.as_deref() == Some(path.as_str())) {
            // Back to what is on screen: whatever was asked in between is no longer wanted.
            asked.update_value(|n| *n += 1);
            query.stale.set(false);
            query.error.set(None);
            return again;
        }
        asked.update_value(|n| *n += 1);
        let this = asked.get_value();
        query.stale.set(true);
        web::spawn(async move {
            let answer = web::get::<T>(&path).await;
            if asked.try_get_value() != Some(this) {
                return;
            }
            match answer {
                Ok(data) => {
                    held.set_value(Some(path));
                    query.error.set(None);
                    query.data.set(Some(Arc::new(data)));
                }
                Err(error) => query.error.set(Some(error)),
            }
            query.stale.set(false);
        });
        again
    });
    query
}
