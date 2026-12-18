//! 認証テスト用のトークン生成
//!
//! `firebase_test_key.pem` はテスト専用の使い捨て鍵で、対応する公開鍵が
//! `firebase_test_jwks.json`。本番の鍵とは無関係。

#![allow(dead_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};

pub const PROJECT_ID: &str = "demo-bake-loose";

pub fn jwks() -> JwkSet {
    serde_json::from_str(include_str!("firebase_test_jwks.json")).unwrap()
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub fn claims(sub: &str, project_id: &str, exp: u64) -> Value {
    json!({
        "iss": format!("https://securetoken.google.com/{project_id}"),
        "aud": project_id,
        "sub": sub,
        "exp": exp,
    })
}

/// 有効な claims（1 時間後に期限切れ）
pub fn valid_claims(sub: &str) -> Value {
    claims(sub, PROJECT_ID, now() + 3600)
}

/// テスト用の鍵で RS256 署名したトークン
pub fn signed_token(claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("test-key".to_string());
    let key = EncodingKey::from_rsa_pem(include_bytes!("firebase_test_key.pem")).unwrap();
    encode(&header, claims, &key).unwrap()
}

/// エミュレーターが発行する署名なしのトークン（`alg: none`）
pub fn unsigned_token(claims: &Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    format!("{header}.{payload}.")
}
