//! Microsoft desktop OAuth using the loopback redirect + PKCE flow.
//! Access and refresh tokens remain inside the Rust core and OS credential vault.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use url::Url;

const AUTH_ENDPOINT: &str = "https://accounts.microsoft.com/o/oauth2/v2/auth";
const TOKEN_ENDPOINT: &str = "https://oauth2.microsoftapis.com/token";
const USERINFO_ENDPOINT: &str = "https://openidconnect.microsoftapis.com/v1/userinfo";
const CALENDAR_READONLY_SCOPE: &str = "https://www.microsoftapis.com/auth/calendar.readonly";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrosoftTokenSet {
    pub(crate) access_token: String,
    pub(crate) refresh_token: String,
    pub(crate) token_type: String,
    pub(crate) scope: String,
    pub(crate) expires_at_epoch: i64,
}

#[derive(Debug, Clone)]
pub struct MicrosoftIdentity {
    pub subject: String,
    pub email: String,
    pub display_name: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    token_type: String,
    expires_in: i64,
    scope: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct UserInfo {
    id: String,
    #[serde(rename = "userPrincipalName")]
    user_principal_name: Option<String>,
    mail: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

fn random_url_safe(byte_count: usize) -> String {
    let mut bytes = vec![0_u8; byte_count];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn callback_url(listener: &TcpListener) -> Result<String, String> {
    let address = listener.local_addr().map_err(|_| "Could not reserve a local OAuth callback port")?;
    Ok(format!("http://127.0.0.1:{}/oauth2callback", address.port()))
}

fn callback_response(stream: &mut TcpStream, status: &str, message: &str) {
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Chronos</title></head><body style=\"font:16px system-ui;padding:3rem;color:#172033\"><h2>{message}</h2><p>You can close this tab and return to Chronos.</p></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn start_callback_listener(
    listener: TcpListener,
    expected_state: String,
) -> mpsc::Receiver<Result<String, String>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        let deadline = Instant::now() + Duration::from_secs(180);
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut buffer = [0_u8; 8192];
                    let count = match stream.read(&mut buffer) {
                        Ok(count) if count > 0 => count,
                        _ => {
                            callback_response(&mut stream, "400 Bad Request", "Could not read the Microsoft sign-in response");
                            let _ = sender.send(Err("Could not read the Microsoft sign-in response".into()));
                            return;
                        }
                    };
                    let request = String::from_utf8_lossy(&buffer[..count]);
                    let request_target = request.lines().next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let parsed = Url::parse(&format!("http://127.0.0.1{request_target}"));
                    let parsed = match parsed {
                        Ok(url) if url.path() == "/oauth2callback" => url,
                        _ => {
                            callback_response(&mut stream, "404 Not Found", "Unexpected OAuth callback");
                            continue;
                        }
                    };
                    let mut code = None;
                    let mut state = None;
                    let mut oauth_error = None;
                    for (key, value) in parsed.query_pairs() {
                        match key.as_ref() {
                            "code" => code = Some(value.into_owned()),
                            "state" => state = Some(value.into_owned()),
                            "error" => oauth_error = Some(value.into_owned()),
                            _ => {}
                        }
                    }
                    if let Some(error) = oauth_error {
                        callback_response(&mut stream, "400 Bad Request", "Microsoft authorization was not completed");
                        let _ = sender.send(Err(format!("Microsoft authorization failed: {error}")));
                        return;
                    }
                    if state.as_deref() != Some(expected_state.as_str()) {
                        callback_response(&mut stream, "400 Bad Request", "Sign-in state did not match");
                        let _ = sender.send(Err("Microsoft sign-in state validation failed".into()));
                        return;
                    }
                    match code.filter(|value| !value.is_empty()) {
                        Some(code) => {
                            callback_response(&mut stream, "200 OK", "Microsoft account connected to Chronos");
                            let _ = sender.send(Ok(code));
                        }
                        None => {
                            callback_response(&mut stream, "400 Bad Request", "Microsoft did not return an authorization code");
                            let _ = sender.send(Err("Microsoft did not return an authorization code".into()));
                        }
                    }
                    return;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(_) => {
                    let _ = sender.send(Err("Local OAuth callback listener failed".into()));
                    return;
                }
            }
        }
        let _ = sender.send(Err("Microsoft sign-in timed out. Please try again.".into()));
    });
    receiver
}

fn exchange_code(
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<MicrosoftTokenSet, String> {
    let response = reqwest::blocking::Client::new()
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("code", code),
            ("client_id", client_id),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier),
        ])
        .send()
        .map_err(|_| "Could not reach Microsoft's token service".to_string())?
        .error_for_status()
        .map_err(|_| "Microsoft rejected the authorization code".to_string())?
        .json::<TokenResponse>()
        .map_err(|_| "Microsoft returned an invalid token response".to_string())?;

    let refresh_token = response.refresh_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Microsoft did not issue a refresh token. Revoke Chronos access in your Microsoft Account and try again.".to_string())?;

    Ok(MicrosoftTokenSet {
        access_token: response.access_token,
        refresh_token,
        token_type: response.token_type,
        scope: response.scope.unwrap_or_default(),
        expires_at_epoch: chrono::Utc::now().timestamp() + response.expires_in,
    })
}

fn fetch_identity(access_token: &str) -> Result<MicrosoftIdentity, String> {
    let profile = reqwest::blocking::Client::new()
        .get(USERINFO_ENDPOINT)
        .bearer_auth(access_token)
        .send()
        .map_err(|_| "Could not retrieve Microsoft account details".to_string())?
        .error_for_status()
        .map_err(|_| "Microsoft account details could not be verified".to_string())?
        .json::<UserInfo>()
        .map_err(|_| "Microsoft returned invalid account details".to_string())?;
    let email = profile.mail.or(profile.user_principal_name)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| profile.id.clone());
    Ok(MicrosoftIdentity {
        subject: profile.id,
        email: email.clone(),
        display_name: profile.display_name.filter(|name| !name.trim().is_empty()).unwrap_or(email),
    })
}

pub fn authorize(app: &AppHandle, client_id: &str) -> Result<(MicrosoftIdentity, String), String> {
    let client_id = client_id.trim();
    if client_id.is_empty() || !client_id.ends_with(".apps.microsoftusercontent.com") {
        return Err("Enter a valid Microsoft OAuth desktop client ID".into());
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "Could not start the local Microsoft sign-in callback".to_string())?;
    let redirect_uri = callback_url(&listener)?;
    let state = random_url_safe(32);
    let verifier = random_url_safe(64);
    let challenge = pkce_challenge(&verifier);
    let receiver = start_callback_listener(listener, state.clone());

    let mut authorization = Url::parse(AUTH_ENDPOINT).map_err(|_| "Microsoft authorization URL is invalid")?;
    authorization.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", &format!("openid email profile {CALENDAR_READONLY_SCOPE}"))
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("access_type", "offline")
        .append_pair("prompt", "select_account");

    app.opener().open_url(authorization.as_str(), None::<&str>)
        .map_err(|_| "Could not open your default browser for Microsoft sign-in".to_string())?;

    let code = receiver.recv_timeout(Duration::from_secs(185))
        .map_err(|_| "Microsoft sign-in timed out. Please try again.".to_string())??;
    let tokens = exchange_code(client_id, &code, &redirect_uri, &verifier)?;
    let identity = fetch_identity(&tokens.access_token)?;
    let serialized = serde_json::to_string(&tokens)
        .map_err(|_| "Could not prepare secure Microsoft credentials".to_string())?;
    Ok((identity, serialized))
}


/// Refresh an access token before expiry. Returns the updated token set and
/// whether it changed so callers can persist rotated credentials in the OS vault.
pub(crate) async fn refresh_if_needed(
    client_id: &str,
    serialized: &str,
) -> Result<(MicrosoftTokenSet, bool), String> {
    let current: MicrosoftTokenSet = serde_json::from_str(serialized)
        .map_err(|_| "Stored Microsoft credentials are invalid. Reconnect this account.".to_string())?;
    if current.expires_at_epoch > chrono::Utc::now().timestamp() + 300 {
        return Ok((current, false));
    }
    let response = reqwest::Client::new()
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("client_id", client_id),
            ("refresh_token", current.refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send().await
        .map_err(|_| "Could not reach Microsoft's token service. Check your connection.".to_string())?;
    if response.status() == reqwest::StatusCode::BAD_REQUEST || response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Microsoft authorization has expired or was revoked. Reconnect this account.".into());
    }
    let response = response.error_for_status()
        .map_err(|_| "Microsoft could not refresh the access token. Try again later.".to_string())?;
    let refreshed = response.json::<TokenResponse>().await
        .map_err(|_| "Microsoft returned an invalid token refresh response".to_string())?;
    let updated = MicrosoftTokenSet {
        access_token: refreshed.access_token,
        refresh_token: refreshed.refresh_token.filter(|value| !value.is_empty()).unwrap_or(current.refresh_token),
        token_type: refreshed.token_type,
        scope: refreshed.scope.unwrap_or(current.scope),
        expires_at_epoch: chrono::Utc::now().timestamp() + refreshed.expires_in,
    };
    Ok((updated, true))
}


pub(crate) async fn revoke_tokens(serialized: &str) -> Result<(), String> {
    let current: MicrosoftTokenSet = serde_json::from_str(serialized)
        .map_err(|_| "Stored Microsoft credentials are invalid".to_string())?;
    let response = reqwest::Client::new()
        .post("https://oauth2.microsoftapis.com/revoke")
        .form(&[("token", current.refresh_token.as_str())])
        .send().await
        .map_err(|_| "Could not reach Microsoft to revoke access. The account remains connected.".to_string())?;
    if response.status().is_success() || response.status() == reqwest::StatusCode::BAD_REQUEST {
        return Ok(());
    }
    Err("Microsoft could not revoke access. The account remains connected.".into())
}

#[cfg(test)]
mod tests {
    use super::{pkce_challenge, random_url_safe};

    #[test]
    fn pkce_challenge_is_url_safe_and_sha256_sized() {
        let verifier = random_url_safe(64);
        let challenge = pkce_challenge(&verifier);
        assert_eq!(challenge.len(), 43);
        assert!(challenge.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'));
    }

    #[test]
    fn state_and_verifier_are_fresh_url_safe_values() {
        let first = random_url_safe(32);
        let second = random_url_safe(32);
        assert_eq!(first.len(), 43);
        assert_ne!(first, second);
    }
}
