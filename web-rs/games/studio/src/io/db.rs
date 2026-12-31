//! IndexedDB, as `lib/studio/project-store.ts` keeps it, so that React's projects and samples open here and ours
//! there: database `rmh-studio-db` version 1, stores `projects`, `samples` and `presets` keyed by `id`.

use std::cell::RefCell;

use js_sys::{Array, ArrayBuffer, JSON, Object, Promise, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransactionMode};

use crate::engine::types::{Project, ProjectMeta, SampleMeta};

const NAME: &str = "rmh-studio-db";
const VERSION: u32 = 1;

thread_local! {
    static DB: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
}

async fn done(request: IdbRequest) -> Result<JsValue, JsValue> {
    let promise = Promise::new(&mut |resolve, reject| {
        let from = request.clone();
        let ok = Closure::once_into_js(move || {
            let _ = resolve.call1(&JsValue::NULL, &from.result().unwrap_or(JsValue::UNDEFINED));
        });
        let failed = Closure::once_into_js(move || drop(reject.call0(&JsValue::NULL)));
        request.set_onsuccess(Some(ok.unchecked_ref()));
        request.set_onerror(Some(failed.unchecked_ref()));
    });
    JsFuture::from(promise).await
}

async fn open() -> Result<IdbDatabase, JsValue> {
    if let Some(db) = DB.with_borrow(Clone::clone) {
        return Ok(db);
    }
    let factory = web_sys::window().and_then(|w| w.indexed_db().ok().flatten()).ok_or(JsValue::NULL)?;
    let request: IdbOpenDbRequest = factory.open_with_u32(NAME, VERSION)?;
    let from = request.clone();
    let upgrade = Closure::once_into_js(move || {
        let Ok(db) = from.result() else { return };
        let db: IdbDatabase = db.unchecked_into();
        let have = db.object_store_names();
        for store in ["projects", "samples", "presets"] {
            if !have.contains(store) {
                let options = web_sys::IdbObjectStoreParameters::new();
                options.set_key_path(&store_key());
                let _ = db.create_object_store_with_optional_parameters(store, &options);
            }
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let db: IdbDatabase = done(request.clone().unchecked_into()).await?.unchecked_into();
    // Clearing this device deletes the database; let it go instead of holding the delete.
    let held = db.clone();
    let changed = Closure::once_into_js(move || {
        held.close();
        DB.set(None);
    });
    db.set_onversionchange(Some(changed.unchecked_ref()));
    DB.set(Some(db.clone()));
    Ok(db)
}

fn store_key() -> JsValue {
    "id".into()
}

async fn store(name: &str, mode: IdbTransactionMode) -> Result<IdbObjectStore, JsValue> {
    open().await?.transaction_with_str_and_mode(name, mode)?.object_store(name)
}

async fn get(name: &str, id: &str) -> Result<Option<JsValue>, JsValue> {
    let found = done(store(name, IdbTransactionMode::Readonly).await?.get(&id.into())?).await?;
    Ok((!found.is_undefined()).then_some(found))
}

async fn all(name: &str) -> Result<Vec<JsValue>, JsValue> {
    let found = done(store(name, IdbTransactionMode::Readonly).await?.get_all()?).await?;
    Ok(Array::from(&found).iter().collect())
}

async fn put(name: &str, row: &JsValue) -> Result<(), JsValue> {
    done(store(name, IdbTransactionMode::Readwrite).await?.put(row)?).await.map(drop)
}

pub(crate) async fn delete(name: &str, id: &str) -> Result<(), JsValue> {
    done(store(name, IdbTransactionMode::Readwrite).await?.delete(&id.into())?).await.map(drop)
}

fn field(row: &JsValue, name: &str) -> JsValue {
    Reflect::get(row, &name.into()).unwrap_or(JsValue::UNDEFINED)
}
fn text(row: &JsValue, name: &str) -> String {
    field(row, name).as_string().unwrap_or_default()
}
fn row(fields: &[(&str, JsValue)]) -> JsValue {
    let out = Object::new();
    for (name, value) in fields {
        let _ = Reflect::set(&out, &(*name).into(), value);
    }
    out.into()
}

pub(crate) async fn save_project(project: &Project) -> Result<(), JsValue> {
    let data = kit::json::write(project).ok_or(JsValue::NULL)?;
    let row = row(&[
        ("id", project.id.as_str().into()),
        ("name", project.name.as_str().into()),
        ("data", data.into()),
        ("updatedAt", js_sys::Date::now().into()),
    ]);
    put("projects", &row).await
}

pub(crate) async fn load_project(id: &str) -> Result<Option<Project>, JsValue> {
    let Some(row) = get("projects", id).await? else { return Ok(None) };
    kit::json::read(&text(&row, "data")).map(Some).ok_or(JsValue::NULL)
}

pub(crate) async fn list_projects() -> Result<Vec<ProjectMeta>, JsValue> {
    let mut list: Vec<ProjectMeta> = all("projects")
        .await?
        .iter()
        .map(|row| ProjectMeta {
            id: text(row, "id"),
            name: text(row, "name"),
            updated_at: field(row, "updatedAt").as_f64().unwrap_or(0.0),
        })
        .collect();
    list.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
    Ok(list)
}

pub(crate) async fn save_sample(meta: &SampleMeta, buffer: &ArrayBuffer) -> Result<(), JsValue> {
    let object = JSON::parse(&kit::json::write(meta).ok_or(JsValue::NULL)?)?;
    let row = row(&[
        ("id", meta.id.as_str().into()),
        ("name", meta.name.as_str().into()),
        ("buffer", buffer.into()),
        ("meta", object),
    ]);
    put("samples", &row).await
}

pub(crate) async fn load_sample(id: &str) -> Result<Option<ArrayBuffer>, JsValue> {
    Ok(get("samples", id).await?.map(|row| field(&row, "buffer").unchecked_into()))
}

pub(crate) async fn list_samples() -> Result<Vec<SampleMeta>, JsValue> {
    let rows = all("samples").await?;
    Ok(rows
        .iter()
        .filter_map(|row| kit::json::read(&JSON::stringify(&field(row, "meta")).ok()?.as_string()?))
        .collect())
}
