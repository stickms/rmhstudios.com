//! Whose account a provider's answer is (`oauth2/link-account.mjs`), with `account.accountLinking` of `lib/auth.ts`:
//! no provider is trusted by its name, an address joins an account by itself only when both sides have confirmed it,
//! and a member who is signed in may connect an account of another address.

use super::super::account::{send_verification_code, stripe};
use super::super::effects::{self, Change};
use super::super::passwords::{user_by_email, user_by_id};
use super::super::session::{self, Session, random_id};
use super::super::wire::{Cx, Stop};
use super::super::{hooks, secrets};
use super::providers::{Info, Tokens};
use super::state;
use crate::App;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::session::User;

/// The account at the provider.
pub struct Account {
    pub provider: &'static str,
    pub account_id: String,
    pub tokens: Tokens,
}

pub struct Done {
    pub session: Session,
    pub user: User,
    pub registered: bool,
}

/// `setTokenUtil`, with `encryptOAuthTokens`.
fn sealed(app: &App, token: Option<&str>) -> Result<Option<String>, Stop> {
    Ok(match token {
        Some(token) if !token.is_empty() => Some(secrets::encrypt(&app.auth.secret, token)?),
        other => other.map(str::to_owned),
    })
}

/// A row of `security_event` about one provider.
pub async fn record(app: &App, user_id: &str, kind: &'static str, provider: &str) {
    let detail = Json::Object(vec![("providerId".to_owned(), Json::String(provider.to_owned()))]);
    let detail = js::stringify(&detail).ok().and_then(|text| String::from_utf8(text).ok());
    let event = hooks::Event { user_id: user_id.to_owned(), kind, from: None, session_id: None, detail };
    hooks::record(app, event).await;
}

/// `databaseHooks.account.create.after`: a new way into an account that had one is told to it.
fn connected(cx: &Cx, user_id: &str, provider: &'static str) {
    let (app, user_id) = (cx.app.clone(), user_id.to_owned());
    hooks::beside(async move {
        let count = r#"select count(*) from account where "userId" = $1"#;
        let total = app.db.one("auth.account.count", count, &[&user_id]).await;
        let total: i64 = total.ok().flatten().and_then(|row| row.try_get(0).ok()).unwrap_or_default();
        if total <= 1 {
            return;
        }
        effects::sign_in_changed(&app, &user_id, Change::Connected(provider.to_owned())).await;
        record(&app, &user_id, "method_connected", provider).await;
    });
}

struct Row {
    id: String,
    user_id: String,
    scope: Option<String>,
}

/// `findAccountByKey`. More than one is an error, never a choice.
async fn by_key(app: &App, provider: &str, account_id: &str) -> Result<Option<Row>, Fail> {
    let sql = r#"select id, "userId", scope from account where "providerId" = $1 and "accountId" = $2 limit 2"#;
    let rows = app.db.all("auth.account.byKey", sql, &[&provider.to_owned(), &account_id.to_owned()]).await?;
    if rows.len() > 1 {
        return Err(Fail::broke(format_args!("two accounts of one identity at {provider}")));
    }
    let Some(row) = rows.first() else { return Ok(None) };
    Ok(Some(Row { id: row.try_get(0)?, user_id: row.try_get(1)?, scope: row.try_get(2)? }))
}

const INSERT: &str = r#"insert into account (id, "userId", "accountId", "providerId", "accessToken", "refreshToken",
    "idToken", "accessTokenExpiresAt", "refreshTokenExpiresAt", scope, "createdAt", "updatedAt")
    values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)"#;

struct Sealed {
    access: Option<String>,
    refresh: Option<String>,
}

fn seal(app: &App, account: &Account) -> Result<Sealed, Stop> {
    Ok(Sealed {
        access: sealed(app, account.tokens.access.as_deref())?,
        refresh: sealed(app, account.tokens.refresh.as_deref())?,
    })
}

/// `createAccount`. Steam has no tokens and no scope.
async fn create(cx: &Cx, user_id: &str, account: &Account, scope: Option<String>) -> Result<(), Stop> {
    let held = seal(cx, account)?;
    let values: crate::db::Args = &[
        &random_id(32),
        &user_id.to_owned(),
        &account.account_id,
        &account.provider.to_owned(),
        &held.access,
        &held.refresh,
        &account.tokens.id_token,
        &account.tokens.access_until,
        &account.tokens.refresh_until,
        &scope,
        &At::now(),
    ];
    cx.db.all("auth.account.create", INSERT, values).await?;
    connected(cx, user_id, account.provider);
    Ok(())
}

/// `updateAccount` with what the provider sent; what it did not send stays.
async fn refresh(cx: &Cx, row: &str, account: &Account, scope: Option<String>) -> Result<(), Stop> {
    let held = seal(cx, account)?;
    let sql = r#"update account set "accessToken" = coalesce($2, "accessToken"),
        "refreshToken" = coalesce($3, "refreshToken"), "idToken" = coalesce($4, "idToken"),
        "accessTokenExpiresAt" = coalesce($5, "accessTokenExpiresAt"),
        "refreshTokenExpiresAt" = coalesce($6, "refreshTokenExpiresAt"), scope = coalesce($7, scope), "updatedAt" = $8
        where id = $1"#;
    let values: crate::db::Args = &[
        &row.to_owned(),
        &held.access,
        &held.refresh,
        &account.tokens.id_token,
        &account.tokens.access_until,
        &account.tokens.refresh_until,
        &scope,
        &At::now(),
    ];
    cx.db.all("auth.account.signIn", sql, values).await?;
    Ok(())
}

/// The scopes as the column keeps them. Steam gives none, OAuth at least an empty text.
fn scope_of(account: &Account) -> Option<String> {
    (account.provider != "steam").then(|| account.tokens.scopes.join(","))
}

/// `linkOAuthAccount`: the connection a signed-in member asked for. The error is the code the error page is given.
pub async fn connect(
    cx: &Cx,
    link: &state::Link,
    info: &Info,
    account: &Account,
) -> Result<Result<(), &'static str>, Stop> {
    // `isLinkSessionLive`.
    if let Some(held) = &link.session_token {
        let Some(token) = state::link_session(&cx.app.auth.secret, held) else {
            return Ok(Err("unable_to_link_account"));
        };
        let live = session::find(cx, &token)
            .await?
            .is_some_and(|(session, _)| session.user_id == link.user_id && session.expires_at > At::now());
        if !live {
            return Ok(Err("unable_to_link_account"));
        }
    }
    if !info.email_verified {
        return Ok(Err("unable_to_link_account"));
    }
    match by_key(cx, account.provider, &account.account_id).await? {
        Some(row) if row.user_id != link.user_id => return Ok(Err("account_already_linked_to_different_user")),
        Some(row) => {
            // `mergeScopes`.
            let mut scopes: Vec<&str> = Vec::new();
            let old = row.scope.as_deref().unwrap_or_default().split(',');
            for scope in old.chain(account.tokens.scopes.iter().map(String::as_str)).map(js::trim) {
                if !scope.is_empty() && !scopes.contains(&scope) {
                    scopes.push(scope);
                }
            }
            let merged = Some(scopes.join(",")).filter(|merged| !merged.is_empty());
            refresh(cx, &row.id, account, merged).await?;
        }
        None => create(cx, &link.user_id, account, scope_of(account)).await?,
    }
    Ok(Ok(()))
}

/// Steam's connection from Settings: the ID goes to the member who asked, unless it is somebody else's.
pub async fn attach(cx: &Cx, user_id: &str, account: &Account) -> Result<Result<(), &'static str>, Stop> {
    match by_key(cx, account.provider, &account.account_id).await? {
        Some(row) if row.user_id != user_id => return Ok(Err("account_already_linked_to_different_user")),
        Some(_) => {}
        None => create(cx, user_id, account, None).await?,
    }
    Ok(Ok(()))
}

/// A new member and their account, in one transaction.
async fn register(cx: &Cx, info: &Info, email: &str, account: &Account) -> Result<User, Stop> {
    let now = At::now();
    let user = User {
        id: random_id(32),
        name: Some(info.name.clone()),
        email: Some(email.to_owned()),
        email_verified: Some(info.email_verified),
        image: info.image.clone().flatten(),
        created_at: now,
        updated_at: now,
        two_factor_enabled: Some(false),
        stripe_customer_id: None,
        username: None,
        handle: None,
        is_admin: false,
        is_verified: false,
        banned_until: None,
    };
    let held = seal(cx, account)?;
    let tx = cx.db.begin().await?;
    let sql = r#"insert into "user" (id, name, email, "emailVerified", image, "createdAt", "updatedAt",
        "twoFactorEnabled", "isAdmin", "isVerified") values ($1, $2, $3, $4, $5, $6, $6, false, false, false)"#;
    tx.all("auth.user.create", sql, &[&user.id, &user.name, &user.email, &user.email_verified, &user.image, &now])
        .await?;
    let values: crate::db::Args = &[
        &random_id(32),
        &user.id,
        &account.account_id,
        &account.provider.to_owned(),
        &held.access,
        &held.refresh,
        &account.tokens.id_token,
        &account.tokens.access_until,
        &account.tokens.refresh_until,
        &scope_of(account),
        &At::now(),
    ];
    tx.all("auth.account.create", INSERT, values).await?;
    tx.commit().await?;
    // `databaseHooks.user.create.after`: ours, then the Stripe plugin's.
    hooks::give_handle(&cx.app, &user.id, &info.name).await;
    let (app, id, address, name) = (cx.app.clone(), user.id.clone(), email.to_owned(), info.name.clone());
    hooks::beside(async move { stripe::create_customer(&app, &id, &address, &name).await });
    // `sendOnSignUp`: where mail goes out, an address the provider has not confirmed is sent a code.
    if cx.app.auth.email && !info.email_verified {
        hooks::beside(send_verification_code(cx.app.clone(), email.to_owned()));
    }
    Ok(user)
}

async fn confirm_address(cx: &Cx, user: &User, info: &Info, email: &str) -> Result<(), Stop> {
    if info.email_verified && user.email_verified != Some(true) && user.email.as_deref() == Some(email) {
        let sql = r#"update "user" set "emailVerified" = true, "updatedAt" = $2 where id = $1"#;
        cx.db.all("auth.user.confirmed", sql, &[&user.id, &At::now()]).await?;
    }
    Ok(())
}

/// `handleOAuthUserInfo`: the member of this account, or of its address, or a new one, and a session for them.
/// `refresh_profile`: `overrideUserInfoOnSignIn`. The address is never written over (`keepEmailOnSignIn`).
pub async fn sign_in(
    cx: &mut Cx,
    info: &Info,
    account: &Account,
    refresh_profile: bool,
) -> Result<Result<Done, &'static str>, Stop> {
    let email = info.email.as_deref().unwrap_or_default().to_lowercase();
    let owner = match by_key(cx, account.provider, &account.account_id).await {
        Ok(owner) => owner,
        Err(why) => {
            eprintln!("[auth] could not find the account: {why:?}");
            return Ok(Err("internal_server_error"));
        }
    };
    let found = match &owner {
        Some(row) => user_by_id(cx, &row.user_id).await?,
        None => user_by_email(cx, &email).await?,
    };
    let registered = found.is_none();
    let user = match found {
        Some(user) => {
            match &owner {
                None => {
                    // Both sides must have proved the address.
                    if !info.email_verified || user.email_verified != Some(true) {
                        return Ok(Err("account_not_linked"));
                    }
                    if let Err(why) = create(cx, &user.id, account, scope_of(account)).await {
                        eprintln!("[auth] unable to link account: {why:?}");
                        return Ok(Err("unable_to_link_account"));
                    }
                }
                Some(row) => {
                    // The scope is written only by connecting.
                    refresh(cx, &row.id, account, None).await?;
                    confirm_address(cx, &user, info, &email).await?;
                }
            }
            if refresh_profile {
                let (keeps, image) = match &info.image {
                    Some(image) => (false, image.clone()),
                    None => (true, None),
                };
                let sql = r#"update "user" set name = $2, image = case when $3 then image else $4 end, "updatedAt" = $5
                    where id = $1"#;
                cx.db.all("auth.user.profile", sql, &[&user.id, &info.name, &keeps, &image, &At::now()]).await?;
            }
            user_by_id(cx, &user.id).await?.unwrap_or(user)
        }
        None => match register(cx, info, &email, account).await {
            Ok(user) => user,
            Err(why) => {
                eprintln!("[auth] unable to create a user: {why:?}");
                return Ok(Err("unable_to_create_user"));
            }
        },
    };
    let session = session::create(cx, &user.id, false).await?;
    Ok(Ok(Done { session, user, registered }))
}
