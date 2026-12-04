//! Deezer account session and full-track streaming.
//!
//! The current Deezer web player uses the Pipe GraphQL API:
//!
//! 1. ARL cookie → `auth.deezer.com/login/arl` → short-lived JWT.
//! 2. GraphQL `track(trackId)` → media token payload.
//! 3. Legacy `deezer.getUserData` → license token (still works).
//! 4. `media.deezer.com/v1/get_url` → encrypted stream URLs.
//! 5. Blowfish-CBC decrypt every third 2048-byte chunk.
//!
//! The crypto is a port of the public reverse-engineered client behaviour:
//! key bytes = `md5(track_id)` hex XOR `g4el58wc0zvf9na1`, IV = 00..07,
//! cipher reset on every encrypted chunk.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use blowfish::Blowfish;
use cipher::generic_array::GenericArray;
use cipher::{BlockDecrypt, KeyInit};
use md5::{Digest, Md5};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{Error, Result};

const GATEWAY: &str = "https://www.deezer.com/ajax/gw-light.php";
const AUTH: &str = "https://auth.deezer.com/login/arl";
const PIPE: &str = "https://pipe.deezer.com/api";
const MEDIA: &str = "https://media.deezer.com/v1/get_url";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/144.0.0.0 Safari/537.36";
const BF_SECRET: &[u8; 16] = b"g4el58wc0zvf9na1";
const BF_IV: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const MAX_STREAM_BYTES: u64 = 256 * 1024 * 1024;

const TRACK_QUERY: &str = r#"
query GetTrack($trackId: String!) {
  track(trackId: $trackId) {
    id
    media {
      token { payload expiresAt }
    }
  }
}
"#;

/// Requested full-stream format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamFormat {
    Mp3_128,
    Mp3_320,
}

impl StreamFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            StreamFormat::Mp3_128 => "MP3_128",
            StreamFormat::Mp3_320 => "MP3_320",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StreamFormat::Mp3_128 => "MP3 128",
            StreamFormat::Mp3_320 => "MP3 320",
        }
    }
}

/// The signed-in Deezer account.
#[derive(Debug, Clone)]
pub struct UserProfile {
    pub id: u64,
    pub name: String,
    pub country: String,
    pub can_hq: bool,
    pub can_lossless: bool,
}

struct State {
    license_token: String,
    user: Option<UserProfile>,
    refreshed: Instant,
    jwt: String,
    jwt_expires: u64,
}

struct Inner {
    http: Client,
    arl: String,
    state: Mutex<State>,
}

/// A cloneable authenticated session. Clones share tokens and the HTTP client.
#[derive(Clone)]
pub struct DeezerSession {
    inner: Arc<Inner>,
}

impl DeezerSession {
    /// Validate an ARL, obtain the Pipe JWT and user profile.
    pub async fn login(arl: &str) -> Result<Self> {
        let arl = normalize_arl(arl)?;
        let http = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()?;
        let session = Self {
            inner: Arc::new(Inner {
                http,
                arl,
                state: Mutex::new(State {
                    license_token: String::new(),
                    user: None,
                    refreshed: Instant::now(),
                    jwt: String::new(),
                    jwt_expires: 0,
                }),
            }),
        };
        session.refresh().await?;
        Ok(session)
    }

    pub fn user(&self) -> Option<UserProfile> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|state| state.user.clone())
    }

    /// Best format the account can stream.
    pub fn best_format(&self) -> StreamFormat {
        match self.user() {
            Some(user) if user.can_hq => StreamFormat::Mp3_320,
            _ => StreamFormat::Mp3_128,
        }
    }

    /// Re-read the account profile/license and refresh the Pipe JWT.
    pub async fn refresh(&self) -> Result<()> {
        let (profile, license_token) = self.fetch_user_data().await?;
        let (jwt, jwt_expires) = self.fetch_jwt().await?;
        let mut state = self
            .inner
            .state
            .lock()
            .map_err(|_| Error::Private("session state poisoned".into()))?;
        state.license_token = license_token;
        state.user = Some(profile);
        state.refreshed = Instant::now();
        state.jwt = jwt;
        state.jwt_expires = jwt_expires;
        Ok(())
    }

    /// Fetch the encrypted stream URL for a track.
    pub async fn stream_url(&self, track_id: u64, format: StreamFormat) -> Result<String> {
        let stale = self
            .inner
            .state
            .lock()
            .map_err(|_| Error::Private("session state poisoned".into()))?
            .refreshed
            .elapsed()
            > Duration::from_secs(3000);
        if stale {
            self.refresh().await?;
        }

        let format = self.allowed_format(format);
        let track_token = self.fetch_track_media(track_id).await?;
        let license_token = {
            let state = self
                .inner
                .state
                .lock()
                .map_err(|_| Error::Private("session state poisoned".into()))?;
            state.license_token.clone()
        };

        let payload = json!({
            "license_token": license_token,
            "media": [{
                "type": "FULL",
                "formats": [{ "cipher": "BF_CBC_STRIPE", "format": format.as_str() }]
            }],
            "track_tokens": [track_token]
        });

        let response = self
            .inner
            .http
            .post(MEDIA)
            .header("Origin", "https://www.deezer.com")
            .header("Referer", "https://www.deezer.com/")
            .json(&payload)
            .send()
            .await?;
        let status = response.status();
        let value: Value = response.json().await?;

        if let Some(errors) = value.pointer("/data/0/errors") {
            if errors.as_array().map_or(false, |list| !list.is_empty()) {
                return Err(Error::Private(format!("media get_url refusé: {errors}")));
            }
        }
        if !status.is_success() {
            return Err(Error::Private(format!(
                "media get_url HTTP {status}: {value}"
            )));
        }
        value
            .pointer("/data/0/media/0/sources/0/url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| Error::Private(format!("aucune source pour le format {format:?}")))
    }

    /// Download, decrypt and return a complete track as MP3 bytes.
    pub async fn fetch_full_track(
        &self,
        track_id: u64,
        format: StreamFormat,
    ) -> Result<Vec<u8>> {
        let url = self.stream_url(track_id, format).await?;
        let response = self.inner.http.get(&url).send().await?;
        if !response.status().is_success() {
            return Err(Error::Private(format!(
                "téléchargement du flux HTTP {}",
                response.status()
            )));
        }
        if let Some(length) = response.content_length() {
            if length > MAX_STREAM_BYTES {
                return Err(Error::Private(format!(
                    "flux trop volumineux: {length} octets"
                )));
            }
        }
        let bytes = response.bytes().await?;
        if bytes.is_empty() {
            return Err(Error::Private("flux vide".into()));
        }
        let mut data = bytes.to_vec();
        decrypt_stream(&mut data, track_id);
        Ok(data)
    }

    async fn fetch_track_media(&self, track_id: u64) -> Result<String> {
        let jwt = self.ensure_jwt().await?;
        let payload = json!({
            "query": TRACK_QUERY,
            "variables": { "trackId": track_id.to_string() }
        });
        let response = self
            .inner
            .http
            .post(PIPE)
            .header("Authorization", format!("Bearer {jwt}"))
            .header("Content-Type", "application/json")
            .json(&payload)
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| Error::Private(format!("réponse Pipe illisible: {error}")))?;

        if !status.is_success() {
            return Err(Error::Private(format!(
                "Pipe GraphQL HTTP {status}: {}",
                truncate(&text, 300)
            )));
        }
        if let Some(errors) = value.get("errors") {
            if errors.as_array().map_or(false, |list| !list.is_empty()) {
                return Err(Error::Private(format!("Pipe GraphQL: {errors}")));
            }
        }
        value
            .pointer("/data/track/media/token/payload")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .ok_or_else(|| {
                Error::Private(format!(
                    "aucun media token pour la piste {track_id} (zone/abonnement ?)"
                ))
            })
    }

    async fn fetch_user_data(&self) -> Result<(UserProfile, String)> {
        let cid = rand::random::<u32>().to_string();
        let params = [
            ("method", "deezer.getUserData".to_string()),
            ("input", "3".to_string()),
            ("api_version", "1.0".to_string()),
            ("api_token", "null".to_string()),
            ("cid", cid),
        ];
        let response = self
            .inner
            .http
            .post(GATEWAY)
            .query(&params)
            .header("Cookie", format!("arl={}", self.inner.arl))
            .header("Origin", "https://www.deezer.com")
            .header("Referer", "https://www.deezer.com/")
            .header("Accept-Language", "en-US,en;q=0.9")
            .json(&json!({}))
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| Error::Private(format!("réponse gateway illisible: {error}")))?;
        if let Some(error) = value.get("error") {
            if error.as_object().map_or(false, |map| !map.is_empty()) {
                return Err(Error::Private(format!("gateway getUserData: {error}")));
            }
        }
        if !status.is_success() {
            return Err(Error::Private(format!(
                "gateway getUserData HTTP {status}"
            )));
        }
        let results = value.get("results").cloned().unwrap_or(Value::Null);
        let user = results
            .get("USER")
            .ok_or_else(|| Error::Private("missing USER in login response".into()))?;
        let id = user.get("USER_ID").and_then(Value::as_u64).unwrap_or(0);
        if id == 0 {
            return Err(Error::Private(
                "ARL invalide ou expiré (USER_ID = 0)".into(),
            ));
        }
        let options = user.get("OPTIONS").cloned().unwrap_or(Value::Null);
        let license_token = options
            .get("license_token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if license_token.is_empty() {
            return Err(Error::Private(
                "compte sans license_token (abonnement/zone ?)".into(),
            ));
        }
        let profile = UserProfile {
            id,
            name: user
                .get("BLOG_NAME")
                .and_then(Value::as_str)
                .unwrap_or("Deezer user")
                .to_string(),
            country: options
                .get("license_country")
                .and_then(Value::as_str)
                .or_else(|| results.get("COUNTRY").and_then(Value::as_str))
                .unwrap_or("")
                .to_string(),
            can_hq: options.get("web_hq").and_then(Value::as_bool).unwrap_or(false)
                || options
                    .get("mobile_hq")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            can_lossless: options
                .get("web_lossless")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || options
                    .get("mobile_lossless")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
        };
        Ok((profile, license_token))
    }

    async fn fetch_jwt(&self) -> Result<(String, u64)> {
        let response = self
            .inner
            .http
            .post(AUTH)
            .query(&[("jo", "p"), ("rto", "c"), ("i", "c")])
            .header("Cookie", format!("arl={}", self.inner.arl))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .header("Content-Length", "0")
            .body("")
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            return Err(Error::Private(format!(
                "auth.deezer.com HTTP {status}: {}",
                truncate(&text, 200)
            )));
        }
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| Error::Private(format!("réponse auth illisible: {error}")))?;
        let jwt = value
            .get("jwt")
            .and_then(Value::as_str)
            .filter(|jwt| !jwt.is_empty())
            .ok_or_else(|| Error::Private("auth.deezer.com n'a pas renvoyé de JWT".into()))?
            .to_string();
        let expires = jwt_expiry(&jwt)?;
        Ok((jwt, expires))
    }

    async fn ensure_jwt(&self) -> Result<String> {
        let (jwt, expires) = {
            let state = self
                .inner
                .state
                .lock()
                .map_err(|_| Error::Private("session state poisoned".into()))?;
            (state.jwt.clone(), state.jwt_expires)
        };
        if !jwt.is_empty() && expires > unix_now() + 30 {
            return Ok(jwt);
        }
        let (jwt, expires) = self.fetch_jwt().await?;
        let mut state = self
            .inner
            .state
            .lock()
            .map_err(|_| Error::Private("session state poisoned".into()))?;
        state.jwt = jwt.clone();
        state.jwt_expires = expires;
        Ok(jwt)
    }

    fn allowed_format(&self, requested: StreamFormat) -> StreamFormat {
        let user = self.user();
        match (requested, user) {
            (StreamFormat::Mp3_320, Some(user)) if user.can_hq => StreamFormat::Mp3_320,
            _ => StreamFormat::Mp3_128,
        }
    }
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.to_string()
    } else {
        let mut clipped: String = value.chars().take(limit).collect();
        clipped.push('…');
        clipped
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn jwt_expiry(jwt: &str) -> Result<u64> {
    let segment = jwt
        .split('.')
        .nth(1)
        .ok_or_else(|| Error::Private("JWT sans payload".into()))?;
    let bytes = URL_SAFE_NO_PAD
        .decode(segment.trim_end_matches('='))
        .map_err(|error| Error::Private(format!("JWT payload invalide: {error}")))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| Error::Private(format!("JWT payload JSON invalide: {error}")))?;
    value
        .get("exp")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::Private("JWT sans exp".into()))
}

/// Normalize a pasted ARL or `arl=...;` cookie fragment.
pub fn normalize_arl(input: &str) -> Result<String> {
    let trimmed = input.trim().trim_matches('"').trim_matches('\'');
    if trimmed.is_empty() {
        return Err(Error::Private("ARL vide".into()));
    }
    let value = if let Some(index) = trimmed.find("arl=") {
        &trimmed[index + 4..]
    } else {
        trimmed
    };
    let value = value.split(';').next().unwrap_or(value).trim();
    if value.len() < 20 {
        return Err(Error::Private("ARL trop court".into()));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return Err(Error::Private("ARL contient des caractères invalides".into()));
    }
    Ok(value.to_string())
}

/// Blowfish key derived from the track id and Deezer's fixed XOR secret.
pub fn blowfish_key(track_id: u64) -> [u8; 16] {
    let digest = Md5::digest(track_id.to_string().as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut key = [0u8; 16];
    for index in 0..16 {
        key[index] = hex.as_bytes()[index] ^ hex.as_bytes()[index + 16] ^ BF_SECRET[index];
    }
    key
}

/// Decrypt every third full 2048-byte chunk in place. The cipher is reset for
/// each chunk; partial trailing chunks stay untouched.
pub fn decrypt_stream(data: &mut [u8], track_id: u64) {
    let key = blowfish_key(track_id);
    let cipher = Blowfish::new_from_slice(&key).expect("16-byte Blowfish key");
    for (index, chunk) in data.chunks_mut(2048).enumerate() {
        if index % 3 == 0 && chunk.len() == 2048 {
            decrypt_chunk(&cipher, chunk);
        }
    }
}

fn decrypt_chunk(cipher: &Blowfish, chunk: &mut [u8]) {
    let mut previous = BF_IV;
    for block in chunk.chunks_exact_mut(8) {
        let mut cipher_block = [0u8; 8];
        cipher_block.copy_from_slice(block);
        let mut value = GenericArray::clone_from_slice(block);
        cipher.decrypt_block(&mut value);
        for index in 0..8 {
            block[index] = value[index] ^ previous[index];
        }
        previous = cipher_block;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cipher::BlockEncrypt;

    fn encrypt_chunk(cipher: &Blowfish, chunk: &mut [u8]) {
        let mut previous = BF_IV;
        for block in chunk.chunks_exact_mut(8) {
            for index in 0..8 {
                block[index] ^= previous[index];
            }
            let mut value = GenericArray::clone_from_slice(block);
            cipher.encrypt_block(&mut value);
            block.copy_from_slice(&value);
            previous.copy_from_slice(block);
        }
    }

    #[test]
    fn key_matches_reference() {
        let key = blowfish_key(3_135_556);
        assert_eq!(
            key,
            [108, 108, 102, 107, 57, 102, 44, 55, 101, 37, 117, 96, 60, 100, 52, 57]
        );
    }

    #[test]
    fn decrypts_only_every_third_chunk() {
        let track_id = 3_135_556;
        let key = blowfish_key(track_id);
        let cipher = Blowfish::new_from_slice(&key).unwrap();

        let mut plain = vec![0u8; 2048 * 4];
        for (index, byte) in plain.iter_mut().enumerate() {
            *byte = (index % 251) as u8;
        }
        let mut encrypted = plain.clone();
        encrypt_chunk(&cipher, &mut encrypted[0..2048]);
        encrypt_chunk(&cipher, &mut encrypted[2048 * 3..2048 * 4]);

        decrypt_stream(&mut encrypted, track_id);
        assert_eq!(encrypted, plain);
    }

    #[test]
    fn leaves_partial_chunks_alone() {
        let track_id = 42;
        let key = blowfish_key(track_id);
        let cipher = Blowfish::new_from_slice(&key).unwrap();
        let mut data = vec![7u8; 2048 + 100];
        encrypt_chunk(&cipher, &mut data[0..2048]);
        decrypt_stream(&mut data, track_id);
        assert_eq!(&data[0..2048], &[7u8; 2048]);
        assert_eq!(&data[2048..], &[7u8; 100]);
    }

    #[test]
    fn reads_jwt_expiry() {
        let payload = URL_SAFE_NO_PAD.encode(br#"{"exp":1234567890}"#);
        let jwt = format!("e30.{payload}.sig");
        assert_eq!(jwt_expiry(&jwt).unwrap(), 1_234_567_890);
    }

    #[test]
    fn normalizes_arl() {
        assert_eq!(
            normalize_arl("  abcdefabcdefabcdefabcdef  ").unwrap(),
            "abcdefabcdefabcdefabcdef"
        );
        assert_eq!(
            normalize_arl("arl=abcdefabcdefabcdefabcdef; other=1").unwrap(),
            "abcdefabcdefabcdefabcdef"
        );
        assert!(normalize_arl("").is_err());
        assert!(normalize_arl("short").is_err());
    }
}
