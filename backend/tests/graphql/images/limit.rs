//! 同時に追加されても、1 つの対象の画像は 10 枚を超えない

use sqlx::PgPool;

use super::helpers::{
    add_image_operation, added_image, create_trial_with_step, error_code, image_row_count, jpeg,
};
use crate::graphql::schema::{schema, upload_request, user_a};

/// `existing` 枚ある対象に `concurrent` 件を同時に追加し、成功した件数を返す。失敗はすべて上限の超過
async fn add_concurrently(
    pool: &PgPool,
    on_step: bool,
    existing: usize,
    concurrent: usize,
) -> usize {
    let (trial_id, step_id) = create_trial_with_step(pool).await;
    let step_id = on_step.then_some(step_id.as_str());
    let file = jpeg(8, 8);
    for _ in 0..existing {
        added_image(pool, &trial_id, step_id, &file).await;
    }

    let (_, query, variables) = add_image_operation(&trial_id, step_id);
    let mut requests = Vec::new();
    for _ in 0..concurrent {
        requests.push(upload_request(pool, &user_a(), &query, variables.clone(), &file).await);
    }
    let schema = schema(pool.clone());
    let handles: Vec<_> = requests
        .into_iter()
        .map(|request| {
            let schema = schema.clone();
            tokio::spawn(async move { schema.execute(request).await })
        })
        .collect();

    let mut succeeded = 0;
    for handle in handles {
        let response = handle.await.unwrap();
        if response.errors.is_empty() {
            succeeded += 1;
        } else {
            assert_eq!(error_code(&response), "IMAGE_LIMIT_EXCEEDED");
        }
    }
    succeeded
}

#[sqlx::test(migrations = "./migrations")]
async fn only_one_of_two_concurrent_adds_fills_the_last_slot_of_a_trial(pool: PgPool) {
    assert_eq!(add_concurrently(&pool, false, 9, 2).await, 1);
    assert_eq!(image_row_count(&pool).await, 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn only_one_of_two_concurrent_adds_fills_the_last_slot_of_a_step(pool: PgPool) {
    assert_eq!(add_concurrently(&pool, true, 9, 2).await, 1);
    assert_eq!(image_row_count(&pool).await, 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn twelve_concurrent_adds_to_an_empty_trial_save_ten(pool: PgPool) {
    assert_eq!(add_concurrently(&pool, false, 0, 12).await, 10);
    assert_eq!(image_row_count(&pool).await, 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn twelve_concurrent_adds_to_an_empty_step_save_ten(pool: PgPool) {
    assert_eq!(add_concurrently(&pool, true, 0, 12).await, 10);
    assert_eq!(image_row_count(&pool).await, 10);
}
