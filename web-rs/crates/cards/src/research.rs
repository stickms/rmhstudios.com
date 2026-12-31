use std::sync::Arc;

use bytes::Bytes;

use crate::{Env, Undrawn};

pub async fn card(
    env: &Arc<Env>,
    key: &str,
    kind_words: &str,
    title: &str,
    lines: &[String],
    path: &str,
) -> Result<Bytes, Undrawn> {
    let _ = (env, key, kind_words, title, lines, path);
    Err(Undrawn::Failed("not written yet".into()))
}
