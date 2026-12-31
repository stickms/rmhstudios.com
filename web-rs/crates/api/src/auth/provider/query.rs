//! The app's request as the provider passes it along: `URLSearchParams`, the signature over it (`signParams`,
//! `verifyOAuthQueryParams`) and the checks of what it holds (`authorizationQuerySchema`).

use super::{CODE_SECONDS, Carried, equal};
use crate::App;
use crate::js::{self, At, Json};

/// `URLSearchParams`: pairs in order.
#[derive(Clone, Debug, Default)]
pub struct Params(pub Vec<(String, String)>);

impl Params {
    pub fn read(text: &str) -> Params {
        Params(js::search_params(text.strip_prefix('?').unwrap_or(text)))
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    pub fn all(&self, name: &str) -> Vec<&str> {
        self.0.iter().filter(|(known, _)| known == name).map(|(_, value)| value.as_str()).collect()
    }

    /// The value where there is exactly one, as the query object has a text and not a list.
    pub fn single(&self, name: &str) -> Option<&str> {
        match self.all(name)[..] {
            [value] => Some(value),
            _ => None,
        }
    }

    pub fn append(&mut self, name: &str, value: impl Into<String>) {
        self.0.push((name.to_owned(), value.into()));
    }

    /// `set`: the first of the name takes the value, the rest go.
    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        let at = self.0.iter().position(|(known, _)| known == name);
        self.delete(name);
        let at = at.unwrap_or(self.0.len());
        self.0.insert(at, (name.to_owned(), value.into()));
    }

    pub fn delete(&mut self, name: &str) {
        self.0.retain(|(known, _)| known != name);
    }

    /// `removePromptFromQuery`.
    pub fn remove_prompt(&mut self, prompt: &str) {
        let Some(mut prompts) = self.get("prompt").map(|all| all.split(' ').map(str::to_owned).collect::<Vec<_>>())
        else {
            return;
        };
        let Some(at) = prompts.iter().position(|known| known == prompt) else { return };
        prompts.remove(at);
        if prompts.is_empty() {
            self.delete("prompt");
        } else {
            self.set("prompt", prompts.join(" "));
        }
    }

    pub fn write(&self) -> String {
        url::form_urlencoded::Serializer::new(String::new()).extend_pairs(&self.0).finish()
    }

    /// `searchParamsToQuery` and `serializeAuthorizationQuery`: one name's values come together, at its first place.
    pub fn grouped(&self) -> Params {
        let mut grouped = Vec::with_capacity(self.0.len());
        let mut seen: Vec<&str> = Vec::new();
        for (name, _) in &self.0 {
            if !seen.contains(&name.as_str()) {
                seen.push(name);
                grouped.extend(self.all(name).into_iter().map(|value| (name.clone(), value.to_owned())));
            }
        }
        Params(grouped)
    }
}

/// `String.prototype <`: by UTF-16 code units.
fn order(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `canonicalizeOAuthQueryParams`.
fn canonical(params: &Params) -> String {
    let mut sorted = params.clone();
    sorted.0.sort_by(|a, b| order(&a.0, &b.0).then_with(|| order(&a.1, &b.1)));
    sorted.write()
}

fn base64url(text: &str) -> String {
    text.trim_end_matches('=').replace('+', "-").replace('/', "_")
}

/// `signParams`: the request with its end, its time and the signature over all of it.
pub fn sign(app: &App, mut params: Params) -> String {
    let issued = At::now().0;
    params.set("exp", (issued / 1000 + CODE_SECONDS).to_string());
    params.set("ba_iat", issued.to_string());
    params.delete("sig");
    params.delete("ba_pl");
    params.delete("ba_param");
    let mut names: Vec<String> = params.0.iter().map(|(name, _)| name.clone()).collect();
    names.push("ba_param".to_owned());
    names.sort_by(|a, b| order(a, b));
    names.dedup();
    for name in names {
        params.append("ba_param", name);
    }
    let signature = app.keys.signature(&canonical(&params));
    params.set("sig", signature);
    params.write()
}

/// `verifyOAuthQueryParams`, and what the `before` hook keeps of a request that passes.
pub fn open(app: &App, signed: &str) -> Option<Carried> {
    let mut params = Params::read(signed);
    let signatures = params.all("sig");
    let signature = signatures.first().copied().filter(|sig| !sig.is_empty())?.to_owned();
    if signatures.len() != 1 {
        return None;
    }
    let until = js::number(params.get("exp").unwrap_or_default());
    params.delete("sig");
    let expected = app.keys.signature(&canonical(&params));
    // NaN, the `exp` of no number, is never in time.
    let in_time = until * 1000.0 >= At::now().0 as f64;
    if !equal(&base64url(&signature.replace(' ', "+")), &base64url(&expected)) || !in_time {
        return None;
    }
    let signed_at = params.get("ba_iat").map(js::number).filter(|ms| ms.is_finite() && *ms > 0.0);
    let cleared_for = params.get("ba_pl").map(str::to_owned);
    for name in ["exp", "ba_iat", "ba_pl"] {
        params.delete(name);
    }
    Some(Carried { query: params.write(), signed_at: signed_at.map(|ms| At(ms as i64)), cleared_for })
}

/* ── The checks of an authorization request ─────────────────────────────── */

/// Why a request was refused: the OAuth code and the sentence.
pub struct Wrong {
    pub error: &'static str,
    pub description: String,
}

fn wrong(error: &'static str, description: impl Into<String>) -> Wrong {
    Wrong { error, description: description.into() }
}

/// `z.url()` with `RedirectUriSyntaxSchema`'s checks. The text as it is used, or what is wrong with it.
pub fn redirect_uri(value: &str) -> Result<String, &'static str> {
    let value = js::trim(value);
    let Ok(url) = url::Url::parse(value) else { return Err("Invalid URL") };
    if matches!(url.scheme(), "javascript" | "data" | "vbscript") {
        return Err("URL cannot use javascript:, data:, or vbscript: scheme");
    }
    if value.contains('#') {
        return Err("Redirect URI must not contain a fragment component");
    }
    Ok(value.to_owned())
}

/// `ResourceUriSchema`.
pub fn resource_uri(value: &str) -> Result<(), &'static str> {
    let Ok(url) = url::Url::parse(value) else { return Err("Invalid input") };
    if value.contains('#') {
        return Err("resource must not contain a fragment");
    }
    if matches!(url.scheme(), "javascript" | "data" | "vbscript") {
        return Err("resource cannot use javascript:, data:, or vbscript: scheme");
    }
    Ok(())
}

fn claim_member(value: &Json) -> bool {
    value.is_null() || value.as_object().is_some()
}

/// `parseOidcClaimsRequestObject`: the object, if the text is a Claims request.
pub fn claims_request(value: &str) -> Option<Json> {
    let parsed = Json::parse(value.as_bytes())?;
    parsed.as_object()?;
    if let Some(userinfo) = parsed.get("userinfo")
        && !userinfo.as_object().is_some_and(|fields| fields.iter().all(|(_, value)| claim_member(value)))
    {
        return None;
    }
    if let Some(id_token) = parsed.get("id_token") {
        let fields = id_token.as_object()?;
        for (name, value) in fields {
            if !claim_member(value) {
                return None;
            }
            if name == "acr" && !value.is_null() {
                let essential = value.get("essential").is_none_or(|v| v.as_bool().is_some());
                let single = value.get("value").is_none_or(|v| v.as_str().is_some());
                let many = value
                    .get("values")
                    .is_none_or(|v| v.as_array().is_some_and(|all| all.iter().all(|v| v.as_str().is_some())));
                if !(essential && single && many) {
                    return None;
                }
            }
        }
    }
    Some(parsed)
}

/// `authorizationQuerySchema`: the fields it names first, in its order, then the others as they came.
pub fn checked(given: &Params) -> Result<Params, Wrong> {
    const KNOWN: [&str; 20] = [
        "response_type",
        "request",
        "request_uri",
        "redirect_uri",
        "scope",
        "state",
        "client_id",
        "prompt",
        "display",
        "ui_locales",
        "max_age",
        "acr_values",
        "login_hint",
        "id_token_hint",
        "code_challenge",
        "code_challenge_method",
        "nonce",
        "claims",
        "dpop_jkt",
        "resource",
    ];
    let mut out = Params::default();
    for name in KNOWN {
        let values = given.all(name);
        if values.is_empty() {
            if name == "client_id" {
                return Err(wrong("invalid_request", "client_id is required"));
            }
            continue;
        }
        if name == "resource" {
            for value in &values {
                if let Err(why) = resource_uri(value) {
                    // Of a list, the union says only that nothing fit.
                    let why = if values.len() == 1 { why } else { "Invalid input" };
                    return Err(wrong("invalid_target", format!("resource: {why}")));
                }
                out.append(name, *value);
            }
            continue;
        }
        let [value] = values[..] else {
            return Err(match name {
                "max_age" | "claims" => wrong("invalid_request", format!("{name}: Invalid input")),
                "resource" => wrong("invalid_target", format!("{name}: Invalid input")),
                _ => {
                    let error = if name == "response_type" { "unsupported_response_type" } else { "invalid_request" };
                    wrong(error, format!("{name} must not appear more than once"))
                }
            });
        };
        let invalid = |why: &str| wrong("invalid_request", format!("{name}: {why}"));
        let value = match name {
            "response_type" if value != "code" => {
                return Err(wrong("unsupported_response_type", "response_type must be one of: code"));
            }
            "code_challenge_method" if value != "S256" => {
                return Err(wrong("invalid_request", "code_challenge_method must be one of: S256"));
            }
            "redirect_uri" => redirect_uri(value).map_err(invalid)?,
            "client_id" if value.is_empty() => return Err(invalid("client_id is required")),
            "prompt" => {
                let tokens: Vec<&str> = value.split(' ').map(js::trim).filter(|token| !token.is_empty()).collect();
                if tokens.is_empty() {
                    return Err(invalid("prompt must include at least one value"));
                }
                const PROMPTS: [&str; 5] = ["none", "consent", "login", "create", "select_account"];
                if let Some(unknown) = tokens.iter().find(|token| !PROMPTS.contains(token)) {
                    return Err(invalid(&format!("unsupported prompt value: {unknown}")));
                }
                if tokens.contains(&"none") && tokens.iter().any(|token| *token != "none") {
                    return Err(invalid("prompt=none cannot be combined with other prompt values"));
                }
                value.to_owned()
            }
            "max_age" => {
                let trimmed = js::trim(value);
                if trimmed.is_empty() {
                    return Err(invalid("Too small: expected string to have >=1 characters"));
                }
                let age = js::number(trimmed);
                if !(age.is_finite() && age.fract() == 0.0 && age >= 0.0) {
                    return Err(invalid("max_age must be a non-negative integer"));
                }
                // `String(maxAge)`.
                String::from_utf8(js::stringify(&Json::Number(age)).unwrap_or_default()).unwrap_or_default()
            }
            "dpop_jkt" => {
                if !(value.len() == 43 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))) {
                    return Err(invalid("dpop_jkt must be a base64url-encoded SHA-256 JWK thumbprint"));
                }
                value.to_owned()
            }
            _ => value.to_owned(),
        };
        out.append(name, value);
    }
    out.0.extend(given.grouped().0.into_iter().filter(|(name, _)| !KNOWN.contains(&name.as_str())));
    Ok(out)
}
