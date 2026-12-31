//! What these pages ask of the browser: the drafts it keeps, and a zip the reader picked.

use kit::Live;
use kit::cx::Line;
use tf2_ui::page::{Say, attach};

pub fn open(say: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    attach(say, command)
}

#[cfg(not(target_arch = "wasm32"))]
fn command(_name: &str, _data: &str, _say: &Say) {}

#[cfg(target_arch = "wasm32")]
fn command(name: &str, data: &str, say: &Say) {
    use wasm_bindgen_futures::spawn_local;
    let say = say.clone();
    match name {
        "drafts" => spawn_local(async move {
            let drafts: Vec<_> = tf2_ui::page::list()
                .await
                .into_iter()
                .map(|kept| crate::Draft {
                    id: kept.id,
                    name: kept.meta.name,
                    updated: kept.updated_at,
                    files: kept.files as u32,
                })
                .collect();
            tell(&say, "drafts", &drafts);
        }),
        "forget" => {
            if let Some(id) = kit::json::read::<String>(data) {
                spawn_local(async move { tf2_ui::page::delete(&id).await });
            }
        }
        "import" => spawn_local(async move {
            match import(&say).await {
                Ok(id) => tell(&say, "imported", &id),
                Err(why) => tell(&say, "refused", &why),
            }
        }),
        _ => {}
    }
}

#[cfg(target_arch = "wasm32")]
fn tell(say: &Say, name: &str, data: &impl serde::Serialize) {
    if let Some(data) = kit::json::write(data) {
        say(Live::Event(name.into(), data));
    }
}

/// A zip as a draft of its own, which the editor then opens. The error is what the zip lacks, or none.
#[cfg(target_arch = "wasm32")]
async fn import(say: &Say) -> Result<String, Option<String>> {
    use tf2_hud::drafts::Draft;
    use tf2_hud::project::Meta;
    use tf2_hud::project::base::{BUNDLED, Index, LIVE};
    use tf2_ui::page::{fetch, picked, read_file, save};

    let file = picked().into_iter().next().ok_or(None)?;
    let bytes = read_file(&file).await.ok_or(None)?;
    let mut list = fetch(&[LIVE, "/manifest.json"].concat()).await;
    if list.is_none() {
        list = fetch(&[BUNDLED, "/manifest.json"].concat()).await;
    }
    let list = list.and_then(|list| Index::read(&String::from_utf8(list).ok()?));
    let found = tf2_hud::zip::import(&bytes, list.as_ref(), tf2_hud::zip::LIMITS).map_err(|no| Some(no.message))?;
    if !found.warnings.is_empty() {
        tell(say, "warned", &found.warnings);
    }
    let name = file.name();
    let name = name.strip_suffix(".zip").or_else(|| name.strip_suffix(".ZIP")).unwrap_or(&name);
    let meta = Meta { name: if name.is_empty() { Meta::default().name } else { name.to_owned() }, ..Meta::default() };
    let id = kit::browser::window().crypto().map(|crypto| crypto.random_uuid()).map_err(|_| None)?;
    let draft =
        Draft { id: id.clone(), meta, updated_at: js_sys::Date::now(), overlay: found.overlay, remote_id: None };
    // Without a place to keep it the editor could not open it.
    if save(&draft).await { Ok(id) } else { Err(None) }
}
