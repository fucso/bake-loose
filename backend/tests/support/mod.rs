//! `firebase_test_key.pem` と `firebase_test_jwks.json` はテスト専用の使い捨ての鍵で、本番の鍵とは無関係。

#![allow(dead_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use bake_loose::constant::env::load_object_storage;
use bake_loose::infrastructure::object_storage::S3ObjectStorage;
use bake_loose::repository::S3ImageStorage;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};

pub const PROJECT_ID: &str = "demo-bake-loose";

/// テストは backend と同じ場所からストレージを読むので、期限付き URL も backend 用の接続先で署名する
pub fn storage() -> S3ImageStorage {
    let mut config = load_object_storage().expect("S3_* の環境変数を設定してください");
    config.public_endpoint = config.endpoint.clone();
    S3ImageStorage::new(
        S3ObjectStorage::connect(&config).expect("Failed to build the storage client"),
    )
}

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

pub fn valid_claims(sub: &str) -> Value {
    claims(sub, PROJECT_ID, now() + 3600)
}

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
