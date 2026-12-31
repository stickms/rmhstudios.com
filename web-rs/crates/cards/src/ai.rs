use std::sync::Arc;

use bytes::Bytes;

use crate::{Env, Undrawn};

pub async fn card(
    env: &Arc<Env>,
    file: &str,
    eyebrow: &str,
    title: &str,
    subtitle: &str,
    path: &str,
    art: Option<&str>,
) -> Result<Bytes, Undrawn> {
    let _ = (env, file, eyebrow, title, subtitle, path, art);
    Err(Undrawn::Failed("not written yet".into()))
}
