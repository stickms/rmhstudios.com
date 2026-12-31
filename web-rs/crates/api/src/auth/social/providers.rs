//! Discord and GitHub as Better Auth asks them (`@better-auth/core`, `social-providers/` and `oauth2/`).

use std::time::Duration;

use bytes::{Bytes, BytesMut};
use http::{Method, Request};
use http_body_util::{BodyExt, Full};

use super::super::Config;
use super::state::challenge;
use crate::fail::Fail;
use crate::js::{At, Json};
use crate::outbound;

const PATIENCE: Duration = Duration::from_secs(10);
const MOST_ANSWER: usize = 1_000_000;

/// The address that is asked. A test names a server of its own here; no build that runs can.
pub fn at(url: &str) -> String {
    #[cfg(test)]
    if let Some(mock) = super::tests::mock() {
        return url.replacen("https://", &format!("{mock}/"), 1);
    }
    url.to_owned()
}

/// `betterFetch`: the status and what came, a redirect never followed.
pub async fn fetch(
    method: Method,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<String>,
) -> Result<(u16, Bytes), Fail> {
    let mut request = Request::builder().method(method).uri(at(url)).header("accept", "*/*");
    // What Node's `fetch` calls itself, unless the caller says. Both providers want a name.
    if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("user-agent")) {
        request = request.header("user-agent", "node");
    }
    let headers_of = request.headers_mut().ok_or_else(|| Fail::broke("no request"))?;
    for (name, value) in headers {
        let name = http::HeaderName::from_bytes(name.to_ascii_lowercase().as_bytes()).map_err(Fail::broke)?;
        headers_of.insert(name, http::HeaderValue::from_str(value).map_err(Fail::broke)?);
    }
    let request = request.body(Full::new(Bytes::from(body.unwrap_or_default()))).map_err(Fail::broke)?;
    let response = outbound::send(request, PATIENCE).await?;
    let status = response.status().as_u16();
    let mut body = response.into_body();
    let read = async {
        let mut whole = BytesMut::new();
        while let Some(frame) = body.frame().await {
            let Ok(data) = frame.map_err(Fail::broke)?.into_data() else { continue };
            if whole.len() + data.len() > MOST_ANSWER {
                return Err(Fail::broke("the answer is too long"));
            }
            whole.extend_from_slice(&data);
        }
        Ok(whole.freeze())
    };
    let body = tokio::time::timeout(PATIENCE, read).await.map_err(Fail::broke)??;
    Ok((status, body))
}

/// The JSON of an answer that went well.
async fn json(method: Method, url: &str, headers: &[(&str, &str)], body: Option<String>) -> Result<Option<Json>, Fail> {
    let (status, body) = fetch(method, url, headers, body).await?;
    Ok((200..300).contains(&status).then(|| Json::parse(&body)).flatten())
}

#[derive(Default, Debug)]
pub struct Tokens {
    pub access: Option<String>,
    pub refresh: Option<String>,
    pub access_until: Option<At>,
    pub refresh_until: Option<At>,
    pub scopes: Vec<String>,
    pub id_token: Option<String>,
}

/// `getOAuth2Tokens`.
fn tokens_of(data: &Json) -> Tokens {
    let text = |name: &str| data.get(name).and_then(Json::as_str).map(str::to_owned);
    let until = |name: &str| {
        let seconds = data.get(name).and_then(Json::as_f64).filter(|seconds| *seconds != 0.0)?;
        Some(At::now().plus((seconds * 1000.0) as i64))
    };
    let scopes = match data.get("scope") {
        Some(Json::Array(all)) => all.iter().filter_map(Json::as_str).map(|s| crate::js::trim(s).to_owned()).collect(),
        Some(Json::String(text)) => text.split(crate::js::is_space).map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    Tokens {
        access: text("access_token"),
        refresh: text("refresh_token"),
        access_until: until("expires_in"),
        refresh_until: until("refresh_token_expires_in"),
        scopes: scopes.into_iter().filter(|scope: &String| !scope.is_empty()).collect(),
        id_token: text("id_token"),
    }
}

/// Who the provider says this is (`getUserInfo`).
pub struct Info {
    /// `accountSubject`: the profile's `id`.
    pub id: Option<String>,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    /// None: the column is left as it is. `Some(None)`: the provider says there is none.
    pub image: Option<Option<String>>,
    /// `user` and `data` as `/account-info` gives them.
    pub user: Json,
    pub data: Json,
}

pub struct Authorize<'a> {
    pub state: &'a str,
    pub verifier: &'a str,
    pub redirect_uri: &'a str,
    pub scopes: &'a [String],
    pub login_hint: Option<&'a str>,
    pub params: &'a [(String, String)],
}

pub struct Provider {
    pub id: &'static str,
    client: String,
    secret: String,
}

fn set(object: &mut Vec<(String, Json)>, name: &str, value: Json) {
    match object.iter_mut().find(|(known, _)| known == name) {
        Some(field) => field.1 = value,
        None => object.push((name.to_owned(), value)),
    }
}

/// What JavaScript takes for true.
fn truthy(value: Option<&Json>) -> Option<&Json> {
    value.filter(|value| {
        !value.is_null() && value.as_bool() != Some(false) && value.as_str() != Some("") && value.as_f64() != Some(0.0)
    })
}

/// `String(profile.id)`, where it names somebody.
fn subject(id: Option<&Json>) -> Option<String> {
    let text = match id? {
        Json::String(text) => text.clone(),
        Json::Number(number) if number.is_finite() => ryu_js::Buffer::new().format_finite(*number).to_owned(),
        Json::Bool(value) => value.to_string(),
        _ => return None,
    };
    (!crate::js::trim(&text).is_empty() && text != "undefined" && text != "null").then_some(text)
}

impl Provider {
    pub fn of(config: &Config, id: &str) -> Option<Provider> {
        let (id, pair) = match id {
            "discord" => ("discord", &config.discord),
            "github" => ("github", &config.github),
            _ => return None,
        };
        let (client, secret) = pair.clone()?;
        Some(Provider { id, client, secret })
    }

    fn github(&self) -> bool {
        self.id == "github"
    }

    pub fn redirect_uri(&self, config: &Config) -> String {
        format!("{}/callback/{}", config.base(), self.id)
    }

    fn token_url(&self) -> &'static str {
        if self.github() {
            "https://github.com/login/oauth/access_token"
        } else {
            "https://discord.com/api/oauth2/token"
        }
    }

    /// `createAuthorizationURL`.
    pub fn authorize(&self, ask: &Authorize<'_>) -> String {
        let (endpoint, defaults) = if self.github() {
            ("https://github.com/login/oauth/authorize", ["read:user", "user:email"])
        } else {
            ("https://discord.com/api/oauth2/authorize", ["identify", "email"])
        };
        let mut scopes: Vec<&str> = defaults.to_vec();
        scopes.extend(ask.scopes.iter().map(String::as_str));
        let mut params: Vec<(String, String)> = Vec::new();
        let mut put = |name: &str, value: &str| match params.iter_mut().position(|(known, _)| known == name) {
            Some(at) => params[at].1 = value.to_owned(),
            None => params.push((name.to_owned(), value.to_owned())),
        };
        put("response_type", "code");
        put("client_id", &self.client);
        put("state", ask.state);
        put("scope", &scopes.join(" "));
        put("redirect_uri", ask.redirect_uri);
        if self.github() {
            if let Some(hint) = ask.login_hint.filter(|hint| !hint.is_empty()) {
                put("login_hint", hint);
            }
            put("code_challenge_method", "S256");
            put("code_challenge", &challenge(ask.verifier));
        } else {
            put("prompt", "none");
        }
        for (name, value) in ask.params {
            put(name, value);
        }
        let query = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(params).finish();
        format!("{endpoint}?{query}")
    }

    async fn ask_for_tokens(&self, form: &[(&str, &str)]) -> Result<Json, Fail> {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .append_pair("client_id", &self.client)
            .append_pair("client_secret", &self.secret)
            .finish();
        let headers = [("content-type", "application/x-www-form-urlencoded"), ("accept", "application/json")];
        let data = json(Method::POST, self.token_url(), &headers, Some(body)).await?;
        data.ok_or_else(|| Fail::broke("the provider refused the request for tokens"))
    }

    /// `validateAuthorizationCode`.
    pub async fn exchange(&self, code: &str, verifier: &str, redirect_uri: &str) -> Result<Tokens, Fail> {
        let mut form = vec![("grant_type", "authorization_code"), ("code", code)];
        if self.github() {
            form.push(("code_verifier", verifier));
        }
        form.push(("redirect_uri", redirect_uri));
        let data = self.ask_for_tokens(&form).await?;
        // GitHub says no with a 200.
        if self.github() && data.get("error").is_some() {
            return Err(Fail::broke("the provider refused the code"));
        }
        Ok(tokens_of(&data))
    }

    /// `refreshAccessToken`.
    pub async fn refresh(&self, token: &str) -> Result<Tokens, Fail> {
        let data = self.ask_for_tokens(&[("grant_type", "refresh_token"), ("refresh_token", token)]).await?;
        let tokens = tokens_of(&data);
        if tokens.access.as_deref().is_none_or(str::is_empty) {
            return Err(Fail::broke("no access token came back"));
        }
        Ok(tokens)
    }

    /// `getUserInfo`. None: the provider would not say.
    pub async fn user_info(&self, access: Option<&str>) -> Result<Option<Info>, Fail> {
        let bearer = format!("Bearer {}", access.unwrap_or("undefined"));
        let text = |value: Option<&Json>| value.and_then(Json::as_str).map(str::to_owned);
        if !self.github() {
            let headers = [("authorization", bearer.as_str())];
            let got = json(Method::GET, "https://discord.com/api/users/%40me", &headers, None).await?;
            let Some(Json::Object(mut profile)) = got else { return Ok(None) };
            let data = Json::Object(profile.clone());
            let id = subject(data.get("id"));
            let image = match data.get("avatar") {
                Some(Json::Null) => {
                    let number = if data.get("discriminator").and_then(Json::as_str) == Some("0") {
                        id.as_deref().and_then(|id| id.parse::<u64>().ok()).map(|id| (id >> 22) % 6)
                    } else {
                        let discriminator = data.get("discriminator").and_then(Json::as_str);
                        discriminator.and_then(crate::js::parse_int).map(|number| number as u64 % 5)
                    };
                    // `BigInt(…)` of what is no number throws.
                    let Some(number) = number else { return Err(Fail::broke("a profile without a number")) };
                    format!("https://cdn.discordapp.com/embed/avatars/{number}.png")
                }
                Some(Json::String(avatar)) => {
                    let format = if avatar.starts_with("a_") { "gif" } else { "png" };
                    let id = id.as_deref().unwrap_or("undefined");
                    format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.{format}")
                }
                _ => return Err(Fail::broke("a profile without an avatar field")),
            };
            set(&mut profile, "image_url", Json::String(image.clone()));
            let data = Json::Object(profile);
            let name = text(truthy(data.get("global_name")).or_else(|| truthy(data.get("username"))));
            let name = name.unwrap_or_default();
            let mut user = vec![("name".to_owned(), Json::String(name.clone()))];
            if let Some(email) = data.get("email") {
                user.push(("email".to_owned(), email.clone()));
            }
            if let Some(verified) = data.get("verified") {
                user.push(("emailVerified".to_owned(), verified.clone()));
            }
            user.push(("image".to_owned(), Json::String(image.clone())));
            return Ok(Some(Info {
                id,
                name,
                email: text(data.get("email")),
                // `parseStringBoolean`.
                email_verified: matches!(data.get("verified"), Some(Json::Bool(true)))
                    || data.get("verified").and_then(Json::as_str) == Some("true"),
                image: Some(Some(image)),
                user: Json::Object(user),
                data,
            }));
        }
        let headers = [("user-agent", "better-auth"), ("authorization", bearer.as_str())];
        let got = json(Method::GET, "https://api.github.com/user", &headers, None).await?;
        let Some(Json::Object(mut profile)) = got else { return Ok(None) };
        let emails = json(Method::GET, "https://api.github.com/user/emails", &headers, None).await?;
        let emails = emails.as_ref().and_then(Json::as_array);
        let field = |profile: &[(String, Json)], name: &str| {
            profile.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone())
        };
        if truthy(field(&profile, "email").as_ref()).is_none()
            && let Some(emails) = emails
        {
            let primary = emails.iter().find(|email| truthy(email.get("primary")).is_some()).or(emails.first());
            match primary.and_then(|email| email.get("email")) {
                Some(email) => set(&mut profile, "email", email.clone()),
                None => profile.retain(|(name, _)| name != "email"),
            }
        }
        let email = field(&profile, "email");
        let verified = emails
            .and_then(|emails| emails.iter().find(|known| known.get("email") == email.as_ref()))
            .and_then(|known| known.get("verified"))
            .cloned()
            .unwrap_or(Json::Bool(false));
        let data = Json::Object(profile);
        let name = text(truthy(data.get("name")).or_else(|| truthy(data.get("login")))).unwrap_or_default();
        let image = data.get("avatar_url").cloned();
        let mut user = vec![("name".to_owned(), Json::String(name.clone()))];
        if let Some(email) = &email {
            user.push(("email".to_owned(), email.clone()));
        }
        if let Some(image) = &image {
            user.push(("image".to_owned(), image.clone()));
        }
        user.push(("emailVerified".to_owned(), verified.clone()));
        Ok(Some(Info {
            id: subject(data.get("id")),
            name,
            email: text(email.as_ref()),
            email_verified: verified.as_bool() == Some(true) || verified.as_str() == Some("true"),
            image: image.map(|image| image.as_str().map(str::to_owned)),
            user: Json::Object(user),
            data,
        }))
    }
}
