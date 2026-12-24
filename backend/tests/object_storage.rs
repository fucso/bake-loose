//! 実際の S3 互換ストレージに対するテスト
//!
//! 期限付き URL はブラウザ用の接続先（`S3_PUBLIC_ENDPOINT`）を指すが、テストは backend と同じ場所から読むため、
//! ここでは backend 用の接続先で署名する。

use std::time::Duration;

use bake_loose::constant::env::load_object_storage;
use bake_loose::infrastructure::object_storage::connect;
use bake_loose::ports::{ObjectKey, ObjectStorage};
use bake_loose::repository::S3ObjectStorage;
use reqwest::StatusCode;
use uuid::Uuid;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot-really-a-png";

fn storage() -> S3ObjectStorage {
    let mut config = load_object_storage().expect("S3_* の環境変数を設定してください");
    config.public_endpoint = config.endpoint.clone();
    S3ObjectStorage::new(connect(&config).expect("Failed to build the storage client"))
}

fn unique_key() -> ObjectKey {
    ObjectKey::new(format!("test/{}.png", Uuid::new_v4()))
}

async fn get(url: &str) -> reqwest::Response {
    reqwest::get(url)
        .await
        .expect("Failed to reach the storage")
}

#[tokio::test]
async fn saved_object_can_be_read_through_presigned_url() {
    let storage = storage();
    let key = unique_key();
    storage.put(&key, PNG.to_vec(), "image/png").await.unwrap();

    let url = storage
        .presigned_get_url(&key, Duration::from_secs(60))
        .await
        .unwrap();
    let res = get(&url).await;

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(res.bytes().await.unwrap().as_ref(), PNG);

    storage.delete(&key).await.unwrap();
}

#[tokio::test]
async fn url_without_signature_is_rejected() {
    let storage = storage();
    let key = unique_key();
    storage.put(&key, PNG.to_vec(), "image/png").await.unwrap();

    let url = storage
        .presigned_get_url(&key, Duration::from_secs(60))
        .await
        .unwrap();
    let (unsigned, _) = url.split_once('?').expect("presigned URL has a query");
    let res = get(unsigned).await;

    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    storage.delete(&key).await.unwrap();
}

#[tokio::test]
async fn deleted_object_cannot_be_read() {
    let storage = storage();
    let key = unique_key();
    storage.put(&key, PNG.to_vec(), "image/png").await.unwrap();
    let url = storage
        .presigned_get_url(&key, Duration::from_secs(60))
        .await
        .unwrap();

    storage.delete(&key).await.unwrap();
    let res = get(&url).await;

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deleting_missing_object_succeeds() {
    let storage = storage();
    let key = unique_key();

    storage.delete(&key).await.unwrap();
    storage.delete(&key).await.unwrap();
}

#[tokio::test]
async fn deleting_in_missing_bucket_fails() {
    let mut config = load_object_storage().expect("S3_* の環境変数を設定してください");
    config.bucket = format!("missing-{}", Uuid::new_v4());
    let storage = S3ObjectStorage::new(connect(&config).unwrap());

    assert!(storage.delete(&unique_key()).await.is_err());
}

/// 結合テストの環境で、固定時刻（libfaketime）の backend とストレージが同じ時計に従うことを確かめる。
/// `integration/scripts/storage-test.sh` が、時刻ファイル（`FAKETIME_TIMESTAMP_FILE`）を共有した環境で実行する
#[tokio::test]
#[ignore = "固定時刻の結合テストの環境で実行する"]
async fn presigned_url_expires_on_the_fixed_clock() {
    let clock = std::env::var("FAKETIME_TIMESTAMP_FILE").expect("FAKETIME_TIMESTAMP_FILE");
    // libfaketime は空のファイルを読むとプロセスを終了させるため、書きかけを読ませないよう置き換えで書く
    let set_clock = |at: &str| {
        let tmp = format!("{clock}.tmp");
        std::fs::write(&tmp, format!("{at}\n")).unwrap();
        std::fs::rename(&tmp, &clock).unwrap();
    };
    set_clock("2026-01-01 09:00:00");

    let storage = storage();
    let key = unique_key();
    storage.put(&key, PNG.to_vec(), "image/png").await.unwrap();
    let url = storage
        .presigned_get_url(&key, Duration::from_secs(60))
        .await
        .unwrap();

    assert_eq!(get(&url).await.status(), StatusCode::OK);

    set_clock("2026-01-01 09:02:00");
    assert_eq!(get(&url).await.status(), StatusCode::FORBIDDEN);

    storage.delete(&key).await.unwrap();
}
