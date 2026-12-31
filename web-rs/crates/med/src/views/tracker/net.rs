//! The private pages' writes: the method, path and body React sends, and a refusal with its code.

use serde::de::DeserializeOwned;
use serde_json::Value;
use site_ui::i18n::{Locale, use_t};

/// A request that was refused (`status`) or got no answer (0).
#[derive(Clone, Debug, Default)]
pub struct Refused {
    pub status: u16,
    pub code: Option<String>,
    pub message: Option<String>,
}

impl Refused {
    /// The sentence to show (`useRefusalText`): the server's, else a generic line.
    pub fn text(&self) -> String {
        self.message.clone().unwrap_or_else(|| use_t("errors").s("generic", "Something went wrong").to_owned())
    }
}

/// As long as `api()` waits.
pub const WAIT: u32 = 15_000;

#[cfg(feature = "hydrate")]
async fn request<T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<wasm_bindgen::JsValue>,
    json: bool,
    ms: u32,
) -> Result<T, Refused> {
    let headers: &[(&str, &str)] = if json { &[("content-type", "application/json")] } else { &[] };
    let answer =
        site_ui::browser::api::raw(method, path, body, headers, Some(ms)).await.map_err(|_| Refused::default())?;
    let status = answer.status;
    if !answer.ok() {
        let word = |name: &str| answer.body[name].as_str().map(str::to_owned);
        return Err(Refused { status, code: word("code"), message: word("error").or_else(|| word("message")) });
    }
    serde_json::from_value(answer.body).map_err(|_| Refused { status, ..Refused::default() })
}

/// `method` with a JSON body, or with none.
pub async fn call<T: DeserializeOwned>(method: &str, path: &str, body: Option<Value>, ms: u32) -> Result<T, Refused> {
    #[cfg(feature = "hydrate")]
    {
        let json = body.is_some();
        request(method, path, body.map(|body| body.to_string().into()), json, ms).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (method, path, body, ms);
        Err(Refused::default())
    }
}

/// A write whose answer the page does not read.
pub async fn write(method: &str, path: &str, body: Option<Value>) -> Result<(), Refused> {
    call::<Value>(method, path, body, WAIT).await.map(|_| ())
}

/// The file the member chose, which lives only in their browser.
#[cfg(feature = "hydrate")]
pub type Chosen = web_sys::File;
#[cfg(not(feature = "hydrate"))]
pub type Chosen = ();

/// `POST` of the multipart `file`, waited for as long as an upload is.
pub async fn upload<T: DeserializeOwned>(path: &str, file: &Chosen) -> Result<T, Refused> {
    #[cfg(feature = "hydrate")]
    {
        let form = web_sys::FormData::new().map_err(|_| Refused::default())?;
        form.append_with_blob("file", file).map_err(|_| Refused::default())?;
        request("POST", path, Some(form.into()), false, 240_000).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (path, file);
        Err(Refused::default())
    }
}

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
/// The server's sentence for a refusal the browser makes itself (a file it will not send).
pub async fn local_refusal(code: &str, english: &'static str) -> String {
    let lang = Locale::current().code;
    if lang == "en" {
        return english.to_owned();
    }
    #[cfg(feature = "hydrate")]
    {
        let path = format!("{}?lang={lang}&code={code}&said=", site_ui::REFUSAL);
        if let Ok(words) = site_ui::browser::api::part(&path).await
            && !words.is_empty()
        {
            return words;
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = code;
    english.to_owned()
}
