use async_graphql::Response;
use image::codecs::jpeg::JpegEncoder;
use image::RgbImage;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::graphql::schema::{execute_graphql, execute_upload_as, user_a};

pub fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::new(width, height)
        .write_with_encoder(JpegEncoder::new(&mut bytes))
        .expect("Failed to encode a JPEG");
    bytes
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(payload.len() + 2).expect("segment is too long");
    [&[0xFF, marker][..], &length.to_be_bytes(), payload].concat()
}

/// SOI（先頭の 2 バイト）の直後に差し込む
fn insert_after_soi(jpeg: &[u8], segments: &[u8]) -> Vec<u8> {
    [&jpeg[..2], segments, &jpeg[2..]].concat()
}

pub fn jpeg_with_exif_gps() -> Vec<u8> {
    let exif = [
        &b"Exif\0\0"[..],
        // TIFF ヘッダー（little endian、IFD0 は 8 バイト目）
        b"II\x2a\x00\x08\x00\x00\x00",
        // IFD0: GPS IFD ポインタ（0x8825、LONG、26 バイト目）
        b"\x01\x00\x25\x88\x04\x00\x01\x00\x00\x00\x1a\x00\x00\x00\x00\x00\x00\x00",
        // GPS IFD: GPSVersionID
        b"\x01\x00\x00\x00\x01\x00\x04\x00\x00\x00\x02\x03\x00\x00\x00\x00\x00\x00",
    ]
    .concat();
    insert_after_soi(&jpeg(8, 8), &segment(0xE1, &exif))
}

pub fn jpeg_with_xmp_gps() -> Vec<u8> {
    let xmp = b"http://ns.adobe.com/xap/1.0/\0<rdf:Description exif:GPSLatitude=\"35,39.5N\"/>";
    insert_after_soi(&jpeg(8, 8), &segment(0xE1, xmp))
}

/// コメント（COM）で埋めて、ちょうど `len` バイトにする
pub fn jpeg_of_len(len: usize) -> Vec<u8> {
    // マーカーと長さの 4 バイトに、長さの欄で表せる中身が最大 65533 バイト
    const MAX_SEGMENT: usize = 4 + 65533;
    let base = jpeg(8, 8);
    let mut remaining = len - base.len();
    let mut padding = Vec::with_capacity(remaining);
    while remaining > 0 {
        let mut size = remaining.min(MAX_SEGMENT);
        // 残りが 1〜3 バイトだと次のセグメントを作れない
        if (1..4).contains(&(remaining - size)) {
            size -= 4;
        }
        padding.extend(segment(0xFE, &vec![0; size - 4]));
        remaining -= size;
    }
    let padded = insert_after_soi(&base, &padding);
    assert_eq!(padded.len(), len);
    padded
}

/// ユーザー A の、工程を 1 件持つ Trial の ID と、その工程の ID
pub async fn create_trial_with_step(pool: &PgPool) -> (String, String) {
    let project = execute_graphql(
        pool.clone(),
        r#"mutation { createProject(input: { name: "食パン" }) { id } }"#,
    )
    .await;
    let project_id = project["createProject"]["id"].as_str().unwrap();
    let trial = execute_graphql(
        pool.clone(),
        &format!(r#"mutation {{ createTrial(input: {{ projectId: "{project_id}" }}) {{ id }} }}"#),
    )
    .await;
    let trial_id = trial["createTrial"]["id"].as_str().unwrap().to_string();
    let step = execute_graphql(
        pool.clone(),
        &format!(
            r#"mutation {{ addStep(trialId: "{trial_id}", input: {{ name: "焼成" }}) {{ id }} }}"#
        ),
    )
    .await;
    let step_id = step["addStep"]["id"].as_str().unwrap().to_string();
    (trial_id, step_id)
}

/// `step_id` が `None` なら `addTrialImage`、あれば `addStepImage`
pub fn add_image_operation(trial_id: &str, step_id: Option<&str>) -> (&'static str, String, Value) {
    match step_id {
        None => (
            "addTrialImage",
            "mutation($trialId: ID!, $image: Upload!) { \
             addTrialImage(trialId: $trialId, image: $image) { id url } }"
                .to_string(),
            json!({ "trialId": trial_id }),
        ),
        Some(step_id) => (
            "addStepImage",
            "mutation($trialId: ID!, $stepId: ID!, $image: Upload!) { \
             addStepImage(trialId: $trialId, stepId: $stepId, image: $image) { id url } }"
                .to_string(),
            json!({ "trialId": trial_id, "stepId": step_id }),
        ),
    }
}

pub async fn add_image(
    pool: &PgPool,
    trial_id: &str,
    step_id: Option<&str>,
    file: &[u8],
) -> Response {
    let (_, query, variables) = add_image_operation(trial_id, step_id);
    execute_upload_as(pool.clone(), &user_a(), &query, variables, file).await
}

/// 追加に成功した画像の `{ id, url }`
pub async fn added_image(
    pool: &PgPool,
    trial_id: &str,
    step_id: Option<&str>,
    file: &[u8],
) -> Value {
    let (field, ..) = add_image_operation(trial_id, step_id);
    let response = add_image(pool, trial_id, step_id, file).await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    response.data.into_json().unwrap()[field].clone()
}

pub fn error_code(response: &Response) -> String {
    assert_eq!(response.errors.len(), 1, "{:?}", response.errors);
    response.errors[0]
        .extensions
        .as_ref()
        .and_then(|extensions| extensions.get("code"))
        .map(|code| code.to_string().trim_matches('"').to_string())
        .expect("error code")
}

pub async fn image_row_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM images")
        .fetch_one(pool)
        .await
        .unwrap()
}
