//! Firebase ID トークンの検証
//!
//! `iss`・`aud`・`exp`・署名を確かめ、`sub`（Firebase のユーザー ID）を返す。
//!
//! - 本番のトークンは RS256 で署名されている。Google が公開する JWKS で署名を検証する。
//! - エミュレーターのトークンには署名がない（`alg: none`）。`FIREBASE_AUTH_EMULATOR_HOST` が
//!   設定されていて、かつ project ID が `demo-` で始まるときにだけ受け入れる。

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

/// Google が公開する Firebase ID トークンの署名鍵
pub const GOOGLE_JWKS_URL: &str =
    "https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com";

/// エミュレーター専用の project ID の接頭辞
const DEMO_PROJECT_PREFIX: &str = "demo-";

/// 取得済みの鍵をこの時間が過ぎたら取り直す
const KEYS_TTL: Duration = Duration::from_secs(60 * 60);

/// 鍵の取得を試みる最短の間隔（未知の `kid` を連続して送られても取得を連打しない）
const KEYS_REFETCH_COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// トークンの形式が不正
    Malformed,
    /// 署名のないトークンを受け入れない設定
    UnsignedNotAllowed,
    /// 署名が不正、または署名アルゴリズム・鍵が想定外
    InvalidSignature,
    /// 期限切れ
    Expired,
    /// `iss`・`aud`・`sub` が想定と違う
    InvalidClaims,
    /// 署名鍵を取得できない
    KeysUnavailable,
}

#[derive(Debug, Deserialize)]
struct Claims {
    sub: String,
}

#[derive(Debug, Deserialize)]
struct UnsignedClaims {
    iss: Option<String>,
    aud: Option<String>,
    sub: Option<String>,
    exp: Option<u64>,
}

#[derive(Default)]
struct KeyCache {
    keys: HashMap<String, DecodingKey>,
    fetched_at: Option<Instant>,
}

pub struct TokenVerifier {
    project_id: String,
    accepts_unsigned: bool,
    /// `None` の場合は鍵を取得しない（`with_static_keys` で渡した鍵だけを使う）
    jwks_url: Option<String>,
    http: reqwest::Client,
    cache: RwLock<KeyCache>,
}

impl TokenVerifier {
    /// 本番向け。署名なしトークンの受け入れは、`emulator` が真で project ID が `demo-` で始まるときだけ有効になる。
    pub fn new(project_id: String, emulator: bool) -> Self {
        Self::build(project_id, emulator, Some(GOOGLE_JWKS_URL.to_string()))
    }

    /// 鍵を外部から取得せず、渡した JWKS だけで検証する（テスト用）
    pub fn with_static_keys(project_id: String, emulator: bool, jwks: JwkSet) -> Self {
        let verifier = Self::build(project_id, emulator, None);
        let keys = decoding_keys(&jwks);
        let mut cache = verifier.cache.try_write().expect("fresh lock");
        cache.keys = keys;
        cache.fetched_at = Some(Instant::now());
        drop(cache);
        verifier
    }

    fn build(project_id: String, emulator: bool, jwks_url: Option<String>) -> Self {
        let accepts_unsigned = emulator && project_id.starts_with(DEMO_PROJECT_PREFIX);
        Self {
            project_id,
            accepts_unsigned,
            jwks_url,
            http: reqwest::Client::new(),
            cache: RwLock::new(KeyCache::default()),
        }
    }

    /// トークンを検証し、Firebase のユーザー ID（`sub`）を返す
    pub async fn verify(&self, token: &str) -> Result<String, VerifyError> {
        let header = decode_header_lenient(token)?;
        if header.alg_is_none {
            return self.verify_unsigned(token);
        }
        self.verify_signed(token).await
    }

    fn issuer(&self) -> String {
        format!("https://securetoken.google.com/{}", self.project_id)
    }

    fn verify_unsigned(&self, token: &str) -> Result<String, VerifyError> {
        if !self.accepts_unsigned {
            return Err(VerifyError::UnsignedNotAllowed);
        }
        let payload = token.split('.').nth(1).ok_or(VerifyError::Malformed)?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| VerifyError::Malformed)?;
        let claims: UnsignedClaims =
            serde_json::from_slice(&bytes).map_err(|_| VerifyError::Malformed)?;

        let exp = claims.exp.ok_or(VerifyError::InvalidClaims)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| VerifyError::InvalidClaims)?
            .as_secs();
        if exp <= now {
            return Err(VerifyError::Expired);
        }
        if claims.iss.as_deref() != Some(self.issuer().as_str())
            || claims.aud.as_deref() != Some(self.project_id.as_str())
        {
            return Err(VerifyError::InvalidClaims);
        }
        non_empty(claims.sub)
    }

    async fn verify_signed(&self, token: &str) -> Result<String, VerifyError> {
        let header = decode_header(token).map_err(|_| VerifyError::Malformed)?;
        if header.alg != Algorithm::RS256 {
            return Err(VerifyError::InvalidSignature);
        }
        let kid = header.kid.ok_or(VerifyError::InvalidSignature)?;
        let key = self.key_for(&kid).await?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[self.issuer()]);
        validation.set_audience(&[self.project_id.as_str()]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        validation.leeway = 0;

        let data = decode::<Claims>(token, &key, &validation).map_err(|e| {
            use jsonwebtoken::errors::ErrorKind::*;
            match e.kind() {
                ExpiredSignature => VerifyError::Expired,
                InvalidIssuer | InvalidAudience | MissingRequiredClaim(_) => {
                    VerifyError::InvalidClaims
                }
                InvalidToken | Base64(_) | Json(_) | Utf8(_) => VerifyError::Malformed,
                _ => VerifyError::InvalidSignature,
            }
        })?;
        non_empty(Some(data.claims.sub))
    }

    async fn key_for(&self, kid: &str) -> Result<DecodingKey, VerifyError> {
        {
            let cache = self.cache.read().await;
            if let Some(key) = fresh_key(&cache, kid) {
                return Ok(key);
            }
        }

        let Some(url) = &self.jwks_url else {
            return Err(VerifyError::InvalidSignature);
        };

        let mut cache = self.cache.write().await;
        // 待っている間に他のリクエストが取得済みかもしれない
        if let Some(key) = fresh_key(&cache, kid) {
            return Ok(key);
        }
        let may_fetch = cache
            .fetched_at
            .is_none_or(|at| at.elapsed() >= KEYS_REFETCH_COOLDOWN);
        if may_fetch {
            match self.fetch_keys(url).await {
                Ok(keys) => {
                    cache.keys = keys;
                    cache.fetched_at = Some(Instant::now());
                }
                Err(_) if cache.keys.is_empty() => return Err(VerifyError::KeysUnavailable),
                Err(_) => {}
            }
        }
        cache
            .keys
            .get(kid)
            .cloned()
            .ok_or(VerifyError::InvalidSignature)
    }

    async fn fetch_keys(&self, url: &str) -> Result<HashMap<String, DecodingKey>, reqwest::Error> {
        let jwks: JwkSet = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(decoding_keys(&jwks))
    }
}

fn fresh_key(cache: &KeyCache, kid: &str) -> Option<DecodingKey> {
    let at = cache.fetched_at?;
    if at.elapsed() >= KEYS_TTL {
        return None;
    }
    cache.keys.get(kid).cloned()
}

fn decoding_keys(jwks: &JwkSet) -> HashMap<String, DecodingKey> {
    jwks.keys
        .iter()
        .filter_map(|jwk| {
            let kid = jwk.common.key_id.clone()?;
            let key = DecodingKey::from_jwk(jwk).ok()?;
            Some((kid, key))
        })
        .collect()
}

fn non_empty(sub: Option<String>) -> Result<String, VerifyError> {
    sub.filter(|s| !s.is_empty())
        .ok_or(VerifyError::InvalidClaims)
}

struct LenientHeader {
    alg_is_none: bool,
}

/// `jsonwebtoken::decode_header` は `alg: none` を拒否するため、ヘッダーだけ自前で読む
fn decode_header_lenient(token: &str) -> Result<LenientHeader, VerifyError> {
    #[derive(Deserialize)]
    struct Header {
        alg: String,
    }

    let mut parts = token.split('.');
    let header = parts.next().ok_or(VerifyError::Malformed)?;
    if parts.count() != 2 {
        return Err(VerifyError::Malformed);
    }
    let bytes = URL_SAFE_NO_PAD
        .decode(header)
        .map_err(|_| VerifyError::Malformed)?;
    let header: Header = serde_json::from_slice(&bytes).map_err(|_| VerifyError::Malformed)?;
    Ok(LenientHeader {
        alg_is_none: header.alg.eq_ignore_ascii_case("none"),
    })
}
