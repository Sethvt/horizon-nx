//! Ely.by sign-in inside the game, for the Switch, which has no launcher to sign in for it.
//! "Always and Forever" (this fork) signs in with Ely.by only: Microsoft sign-in is removed.
//!
//! https://docs.ely.by/en/minecraft-auth.html: `POST /auth/authenticate` with the player's Ely.by
//! login (nickname or e-mail) and password, typed on the Switch's keyboard. An account with
//! two-factor authentication answers "Account protected with two factor auth."; the sign-in is
//! then sent again with `password:code`. `POST /auth/refresh` renews the access token with the
//! same client token, so the next launch signs in again without the password ([`resume`]). The
//! result goes to [`crate::auth::set_current`], so worlds and servers opened afterwards play as
//! the account, and joins go to Ely.by's session server (`horizon_core::ely`).
//!
//! The account is kept in `account.json` in the game folder: the profile, the Ely.by client
//! token and access token, never the password. On the Switch nothing safer exists: whoever has
//! the SD card can use the file until the player signs out ([`sign_out`] deletes it). Tokens and
//! passwords never reach logs, errors or the screen.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Ely.by's auth server (`HORIZON_ELY_ENDPOINT` names another, for tests).
fn auth_server() -> String {
    std::env::var("HORIZON_ELY_ENDPOINT")
        .ok()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| horizon_core::ely::AUTH_SERVER.to_owned())
}
/// The access token is renewed when it has less than this left.
const RENEW_BEFORE: u64 = 3600;
/// The file next to the game's saves.
pub const FILE_NAME: &str = "account.json";

/// Ely.by's answer when the password was right but the account wants its two-factor code.
pub const NEEDS_TOTP: &str =
    "This Ely.by account has two-factor authentication. Enter the code from your authenticator app.";
const BAD_CREDENTIALS: &str = "Wrong Ely.by login or password.";
const BAD_TOTP: &str = "That two-factor code is wrong or expired. Try again with the new one.";
const SIGN_IN_AGAIN: &str = "Your Ely.by sign-in expired. Sign in again.";
const NO_PROFILE: &str =
    "Ely.by could not find a profile for this account. Check it at ely.by, then sign in again.";
const CANCELLED: &str = "Sign-in cancelled.";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn request(method: &str, url: &str) -> ureq::Request {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent(&format!("Horizon/{}", horizon_core::release::VERSION))
        .build()
        .request(method, url)
}

/// One JSON POST: the status and the JSON body (null when there is none). Transport errors name
/// the service, never the URL or the request.
fn post(url: &str, body: Value) -> Result<(u16, Value), String> {
    let result = request("POST", url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_string(&body.to_string());
    let response = match result {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(_)) => {
            return Err("Could not reach Ely.by. Check the Switch's internet connection.".into());
        }
    };
    let status = response.status();
    let text = response.into_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// What the player typed on the keyboard. Never logged or shown (see `Debug`).
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The Ely.by nickname or e-mail.
    pub login: String,
    pub password: String,
    /// The two-factor code, when the account has two-factor authentication on.
    pub totp: Option<String>,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("login", &self.login)
            .finish_non_exhaustive()
    }
}

/// A random client token: Ely.by ties every access token to the client that asked for it.
/// std's `RandomState` keys come from the OS's random source.
fn new_client_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let half = |salt: u64| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(salt ^ now());
        h.write_u128(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.finish()
    };
    format!("{:016x}{:016x}", half(1), half(2))
}

/// When an access token runs out: Ely.by's tokens are JWTs, so their `exp` says. A token that
/// can't be read counts as good for a day, and is renewed (or refused by Ely.by) after that.
fn token_expiry(token: &str) -> u64 {
    use base64::Engine;
    token
        .split('.')
        .nth(1)
        .and_then(|p| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(p.trim_end_matches('='))
                .ok()
        })
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|claims| claims.get("exp").and_then(Value::as_u64))
        .unwrap_or_else(|| now() + 86_400)
}

/// Ely.by's error text (`errorMessage`), turned into what the player should do.
fn ely_error(status: u16, v: &Value, totp_sent: bool) -> String {
    let message = str_field(v, "errorMessage").unwrap_or_default();
    let lower = message.to_lowercase();
    match status {
        401 | 403 if lower.contains("two factor") => NEEDS_TOTP.into(),
        401 | 403 if lower.contains("invalid credentials") && totp_sent => BAD_TOTP.into(),
        401 | 403 if lower.contains("invalid credentials") => BAD_CREDENTIALS.into(),
        401 | 403 if lower.contains("expired") || lower.contains("invalid token") => {
            SIGN_IN_AGAIN.into()
        }
        429 => "Too many sign-ins in a short time. Wait a minute and try again.".into(),
        500..=599 => "Ely.by is not answering. Try again later.".into(),
        _ if !message.is_empty() => format!("Ely.by refused the sign-in: {message}"),
        _ => "Ely.by refused the sign-in.".into(),
    }
}

/// The profile Ely.by signed in (`selectedProfile`): name and UUID without dashes.
fn selected_profile(v: &Value) -> Option<(String, String)> {
    let p = v.get("selectedProfile")?;
    Some((
        str_field(p, "name")?,
        str_field(p, "id")?.replace('-', "").to_lowercase(),
    ))
}

// ----- The saved account -------------------------------------------------------------------------

/// What `account.json` keeps. A file from the Microsoft build (no client token) is not read.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Saved {
    name: String,
    /// The profile UUID without dashes.
    uuid: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    client_token: String,
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    expires_at: u64,
}

impl Saved {
    fn usable(&self) -> bool {
        self.provider == "ely" && !self.client_token.is_empty() && !self.access_token.is_empty()
    }
}

fn save(path: &Path, saved: &Saved) -> Result<(), String> {
    let text = serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?;
    // Written whole beside it, then renamed: a crash never leaves half a file.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| format!("Could not save the sign-in: {e}"))
}

fn session_of(saved: &Saved) -> Result<crate::auth::AuthSession, String> {
    let uuid = crate::auth::parse_uuid(&saved.uuid).ok_or("The saved account is damaged.")?;
    Ok(crate::auth::AuthSession::signed_in(
        saved.name.clone(),
        uuid,
        None,
        saved.access_token.clone(),
    ))
}

/// `POST /auth/authenticate`: the password (with `:code` when there is a two-factor code) for an
/// access token bound to a new client token; saved and returned.
fn authenticate(path: &Path, creds: &Credentials) -> Result<Saved, String> {
    let client_token = new_client_token();
    let password = match creds.totp.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(code) => format!("{}:{code}", creds.password),
        None => creds.password.clone(),
    };
    let (status, v) = post(
        &format!("{}/auth/authenticate", auth_server()),
        json!({
            "username": creds.login.trim(),
            "password": password,
            "clientToken": client_token,
            "requestUser": true,
        }),
    )?;
    if status != 200 {
        return Err(ely_error(status, &v, creds.totp.is_some()));
    }
    let token = str_field(&v, "accessToken").ok_or("Ely.by sent no access token.")?;
    let (name, uuid) = selected_profile(&v).ok_or(NO_PROFILE)?;
    let saved = Saved {
        name,
        uuid,
        provider: "ely".into(),
        // Ely.by echoes the client token; keep ours when it doesn't.
        client_token: str_field(&v, "clientToken").unwrap_or(client_token),
        expires_at: token_expiry(&token),
        access_token: token,
    };
    save(path, &saved)?;
    Ok(saved)
}

/// `POST /auth/refresh`: a new access token for the old one and the same client token.
fn refresh(path: &Path, saved: &Saved) -> Result<Saved, String> {
    let (status, v) = post(
        &format!("{}/auth/refresh", auth_server()),
        json!({
            "accessToken": saved.access_token,
            "clientToken": saved.client_token,
            "requestUser": true,
        }),
    )?;
    match status {
        200 => {}
        // Any refusal means the password is needed again (Ely.by's docs say so).
        400..=499 if status != 429 => return Err(SIGN_IN_AGAIN.into()),
        _ => return Err(ely_error(status, &v, false)),
    }
    let token = str_field(&v, "accessToken").ok_or("Ely.by sent no access token.")?;
    let (name, uuid) = selected_profile(&v).unwrap_or((saved.name.clone(), saved.uuid.clone()));
    let renewed = Saved {
        name,
        uuid,
        provider: "ely".into(),
        client_token: saved.client_token.clone(),
        expires_at: token_expiry(&token),
        access_token: token,
    };
    save(path, &renewed)?;
    Ok(renewed)
}

fn read_saved(path: &Path) -> Option<Result<Saved, String>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(serde_json::from_str::<Saved>(&text).map_err(|_| "The saved account is damaged.".into()))
}

/// The saved account's name, without signing in (for the title screen before [`resume`] ends).
pub fn saved_name(dir: &Path) -> Option<String> {
    match read_saved(&dir.join(FILE_NAME))? {
        Ok(s) if s.usable() => Some(s.name),
        _ => None,
    }
}

/// Sign the saved account in again: its access token while it has an hour left, else a new one
/// from `/auth/refresh`. Blocking (network): run it off the main thread. A Microsoft account
/// file from the original build is forgotten: this build signs in with Ely.by only.
pub fn resume(dir: &Path) -> Result<Option<String>, String> {
    let path = dir.join(FILE_NAME);
    let Some(saved) = read_saved(&path) else {
        return Ok(None);
    };
    let saved = saved?;
    if !saved.usable() {
        let _ = std::fs::remove_file(&path);
        return Ok(None);
    }
    let saved = if saved.expires_at > now() + RENEW_BEFORE {
        saved
    } else {
        refresh(&path, &saved)?
    };
    crate::auth::set_current(session_of(&saved)?);
    Ok(Some(saved.name))
}

/// Forget the account: the file goes, and the game plays under the offline name again. Ely.by is
/// told to drop the token too (best effort, on a thread of its own).
pub fn sign_out(dir: &Path) {
    let path = dir.join(FILE_NAME);
    if let Some(Ok(saved)) = read_saved(&path)
        && saved.usable()
    {
        let _ = std::thread::Builder::new()
            .name("Ely.by sign-out".into())
            .spawn(move || {
                let _ = post(
                    &format!("{}/auth/invalidate", auth_server()),
                    json!({
                        "accessToken": saved.access_token,
                        "clientToken": saved.client_token,
                    }),
                );
            });
    }
    let _ = std::fs::remove_file(path);
    crate::auth::clear_current();
}

// ----- A sign-in running in the background, for the title screen ---------------------------------

/// Where a [`SignIn`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Asking Ely.by.
    Contacting,
    /// The password was right; the account wants its two-factor code.
    NeedsCode,
    SignedIn {
        name: String,
    },
    Failed(String),
}

/// A sign-in on its own thread; the title screen reads [`SignIn::state`] each frame.
pub struct SignIn {
    state: Arc<Mutex<State>>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    /// Kept only while this sign-in lives, for [`SignIn::with_code`]; never saved or shown.
    credentials: Credentials,
}

impl SignIn {
    /// A new sign-in with `credentials`, saving the account in `dir`.
    pub fn start(dir: PathBuf, credentials: Credentials) -> Self {
        let state = Arc::new(Mutex::new(State::Contacting));
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (shared, stop) = (state.clone(), cancel.clone());
        let creds = credentials.clone();
        let set = move |s: State| *shared.lock().unwrap_or_else(|e| e.into_inner()) = s;
        let spawned = std::thread::Builder::new()
            .name("Ely.by sign-in".into())
            .spawn(move || {
                let result = authenticate(&dir.join(FILE_NAME), &creds).and_then(|saved| {
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        let _ = std::fs::remove_file(dir.join(FILE_NAME));
                        return Err(CANCELLED.to_owned());
                    }
                    crate::auth::set_current(session_of(&saved)?);
                    Ok(saved.name)
                });
                match result {
                    Ok(name) => {
                        log::info!("Horizon: signed in to Ely.by as {name}");
                        set(State::SignedIn { name });
                    }
                    Err(e) if e == NEEDS_TOTP => set(State::NeedsCode),
                    Err(e) => {
                        log::warn!("Horizon: Ely.by sign-in: {e}");
                        set(State::Failed(e));
                    }
                }
            });
        if spawned.is_err() {
            *state.lock().unwrap_or_else(|e| e.into_inner()) =
                State::Failed("Could not start the sign-in.".into());
        }
        Self {
            state,
            cancel,
            credentials,
        }
    }

    /// The same login and password again, with the two-factor `code`.
    pub fn with_code(&self, dir: PathBuf, code: String) -> Self {
        let mut credentials = self.credentials.clone();
        credentials.totp = Some(code);
        Self::start(dir, credentials)
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Stop: a sign-in that finishes afterwards is not kept.
    pub fn cancel(&self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Drop for SignIn {
    fn drop(&mut self) {
        // Only an unfinished sign-in is cancelled; a finished one stays signed in.
        if matches!(self.state(), State::Contacting) {
            self.cancel();
        }
    }
}

/// Renew the saved account in `dir` on a thread of its own at startup, so the title screen
/// isn't held up by the network. Its outcome is logged; the title screen shows the account
/// once [`crate::auth::current`] has it.
pub fn resume_in_background(dir: PathBuf) {
    if !dir.join(FILE_NAME).is_file() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("Ely.by sign-in".into())
        .spawn(move || match resume(&dir) {
            Ok(Some(name)) => {
                log::info!("Horizon: signed in to Ely.by as {name} (saved account)")
            }
            Ok(None) => {}
            Err(e) => log::warn!("Horizon: the saved Ely.by account could not sign in: {e}"),
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hz-ely-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn saved(expires_at: u64) -> Saved {
        Saved {
            name: "Steve".into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            provider: "ely".into(),
            client_token: "client".into(),
            access_token: "ely-token".into(),
            expires_at,
        }
    }

    /// A saved token with more than an hour left signs in without the network, and the session
    /// carries the profile; signing out forgets both.
    #[test]
    fn a_fresh_saved_account_resumes_offline_and_signs_out() {
        let d = dir("fresh");
        save(&d.join(FILE_NAME), &saved(now() + 2 * RENEW_BEFORE)).unwrap();
        assert_eq!(saved_name(&d).as_deref(), Some("Steve"));
        assert_eq!(resume(&d).unwrap().as_deref(), Some("Steve"));
        let session = crate::auth::current().unwrap();
        assert_eq!(session.name, "Steve");
        assert_eq!(session.uuid, 0x069a79f444e94726a5befca90e38aaf5);
        // Keep the invalidate request off the network in the test.
        let _ = std::fs::remove_file(d.join(FILE_NAME));
        sign_out(&d);
        assert!(crate::auth::current().is_none());
        assert!(!d.join(FILE_NAME).exists());
        assert_eq!(resume(&d).unwrap(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_microsoft_account_file_is_forgotten() {
        let d = dir("msa");
        std::fs::write(
            d.join(FILE_NAME),
            r#"{"name":"Steve","uuid":"069a79f444e94726a5befca90e38aaf5","refresh_token":"r","minecraft_token":"m","expires_at":1}"#,
        )
        .unwrap();
        assert_eq!(saved_name(&d), None);
        assert_eq!(resume(&d).unwrap(), None);
        assert!(!d.join(FILE_NAME).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_file_is_an_error_not_a_session() {
        let d = dir("damaged");
        std::fs::write(d.join(FILE_NAME), "{not json").unwrap();
        assert!(resume(&d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ely_errors_read_as_what_to_do() {
        let two_factor = json!({"errorMessage": "Account protected with two factor auth."});
        assert_eq!(ely_error(401, &two_factor, false), NEEDS_TOTP);
        let bad = json!({"errorMessage": "Invalid credentials. Invalid nickname or password."});
        assert_eq!(ely_error(401, &bad, false), BAD_CREDENTIALS);
        assert_eq!(ely_error(401, &bad, true), BAD_TOTP);
    }

    #[test]
    fn the_token_expiry_is_the_jwts_exp() {
        // {"exp":2000000000}
        let token = "e30.eyJleHAiOjIwMDAwMDAwMDB9.sig";
        assert_eq!(token_expiry(token), 2_000_000_000);
        assert!(token_expiry("not-a-jwt") > now());
    }

    #[test]
    fn credentials_never_print_the_password() {
        let c = Credentials {
            login: "seth".into(),
            password: "hunter2".into(),
            totp: Some("123456".into()),
        };
        let shown = format!("{c:?}");
        assert!(!shown.contains("hunter2") && !shown.contains("123456"));
    }
}
