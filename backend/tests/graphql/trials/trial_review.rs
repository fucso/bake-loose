use bake_loose::domain::models::accessor::Accessor;
use bake_loose::domain::models::user::{User, UserId};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::graphql::schema::{
    execute_graphql, execute_graphql_with_errors, execute_graphql_with_errors_as, user_b,
    TEST_BROWSER_ID, USER_A_ID,
};

const TRIAL_ID: &str = "33333333-3333-3333-3333-333333333333";
const COMPLETED_TRIAL_ID: &str = "66666666-6666-6666-6666-666666666666";
const OTHER_COMPLETED_TRIAL_ID: &str = "77777777-7777-7777-7777-777777777777";

fn rate(trial_id: &str, rating: i32) -> String {
    format!(
        r#"mutation {{ rateTrial(trialId: "{trial_id}", rating: {rating}) {{
            id myRating otherReviewCount weightedAverageRating
        }} }}"#
    )
}

fn summary_query(trial_id: &str) -> String {
    format!(
        r#"{{ trial(id: "{trial_id}") {{ myRating otherReviewCount weightedAverageRating }} }}"#
    )
}

/// 所有者以外・未ログインのレビューは GraphQL からはまだ投稿できないため、DB に直接入れる
async fn insert_review(pool: &PgPool, trial_id: &str, user_id: Option<Uuid>, rating: i16) {
    if let Some(id) = user_id {
        sqlx::query("INSERT INTO users (id, firebase_uid) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(format!("uid-{id}"))
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO trial_reviews (id, trial_id, user_id, browser_id, rating) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::parse_str(trial_id).unwrap())
    .bind(user_id)
    .bind(Uuid::new_v4())
    .bind(rating)
    .execute(pool)
    .await
    .unwrap();
}

async fn review_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM trial_reviews")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn error_code(response: &async_graphql::Response) -> Option<String> {
    response.errors.first().and_then(|e| {
        e.extensions
            .as_ref()
            .and_then(|x| x.get("code"))
            .map(|c| c.to_string())
    })
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn rates_a_completed_trial_and_overwrites_it(pool: PgPool) {
    let first = execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 5)).await;
    assert_eq!(
        first,
        json!({ "rateTrial": {
            "id": COMPLETED_TRIAL_ID,
            "myRating": 5,
            "otherReviewCount": 0,
            "weightedAverageRating": 5.0
        } })
    );

    let second = execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 2)).await;
    assert_eq!(second["rateTrial"]["myRating"], json!(2));
    assert_eq!(review_count(&pool).await, 1);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn stores_the_browser_id_with_the_review(pool: PgPool) {
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 3)).await;

    let stored: (Uuid, Option<Uuid>) =
        sqlx::query_as("SELECT browser_id, user_id FROM trial_reviews")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, (TEST_BROWSER_ID, Some(USER_A_ID)));
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn concurrent_ratings_leave_one_review(pool: PgPool) {
    let handles: Vec<_> = (0..6)
        .map(|i| {
            let pool = pool.clone();
            tokio::spawn(async move {
                execute_graphql_with_errors(pool, &rate(COMPLETED_TRIAL_ID, i % 6)).await
            })
        })
        .collect();
    for handle in handles {
        let response = handle.await.unwrap();
        assert!(response.errors.is_empty(), "{:?}", response.errors);
    }

    assert_eq!(review_count(&pool).await, 1);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn rejects_a_trial_that_is_not_completed(pool: PgPool) {
    let response = execute_graphql_with_errors(pool.clone(), &rate(TRIAL_ID, 3)).await;

    assert_eq!(
        error_code(&response).as_deref(),
        Some("\"VALIDATION_ERROR\"")
    );
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn rejects_out_of_range_ratings(pool: PgPool) {
    for rating in [-1, 6] {
        let response =
            execute_graphql_with_errors(pool.clone(), &rate(COMPLETED_TRIAL_ID, rating)).await;
        assert_eq!(
            error_code(&response).as_deref(),
            Some("\"VALIDATION_ERROR\"")
        );
    }
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn other_users_trial_looks_like_a_missing_trial(pool: PgPool) {
    let other =
        execute_graphql_with_errors_as(pool.clone(), &user_b(), &rate(COMPLETED_TRIAL_ID, 3)).await;
    let missing = execute_graphql_with_errors_as(
        pool.clone(),
        &user_b(),
        &rate(&Uuid::new_v4().to_string(), 3),
    )
    .await;

    assert_eq!(other.errors[0].message, missing.errors[0].message);
    assert_eq!(error_code(&other), error_code(&missing));
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn rejects_a_missing_browser_id(pool: PgPool) {
    let query = rate(COMPLETED_TRIAL_ID, 3);
    let accessor_without_browser_id = Accessor::logged_in(User::from_raw(UserId(USER_A_ID)), None);

    let response =
        execute_graphql_with_errors_as(pool.clone(), &accessor_without_browser_id, &query).await;

    assert_eq!(
        error_code(&response).as_deref(),
        Some("\"VALIDATION_ERROR\"")
    );
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn summary_with_own_five_and_four_others_at_three(pool: PgPool) {
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 5)).await;
    let b = Uuid::from_u128(0xbbbbbbbb_bbbb_bbbb_bbbb_bbbbbbbbbbbb);
    insert_review(&pool, COMPLETED_TRIAL_ID, Some(b), 3).await;
    insert_review(&pool, COMPLETED_TRIAL_ID, Some(Uuid::new_v4()), 3).await;
    insert_review(&pool, COMPLETED_TRIAL_ID, None, 3).await;
    insert_review(&pool, COMPLETED_TRIAL_ID, None, 3).await;

    let data = execute_graphql(pool, &summary_query(COMPLETED_TRIAL_ID)).await;

    assert_eq!(data["trial"]["myRating"], json!(5));
    assert_eq!(data["trial"]["otherReviewCount"], json!(4));
    let average = data["trial"]["weightedAverageRating"].as_f64().unwrap();
    assert!((average - 22.0 / 6.0).abs() < 1e-9, "{average}");
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn summary_with_only_own_review(pool: PgPool) {
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 4)).await;

    let data = execute_graphql(pool, &summary_query(COMPLETED_TRIAL_ID)).await;

    assert_eq!(
        data,
        json!({ "trial": { "myRating": 4, "otherReviewCount": 0, "weightedAverageRating": 4.0 } })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn summary_with_only_others_reviews(pool: PgPool) {
    insert_review(&pool, COMPLETED_TRIAL_ID, None, 5).await;
    insert_review(&pool, COMPLETED_TRIAL_ID, Some(Uuid::new_v4()), 2).await;

    let data = execute_graphql(pool, &summary_query(COMPLETED_TRIAL_ID)).await;

    assert_eq!(
        data,
        json!({ "trial": { "myRating": null, "otherReviewCount": 2, "weightedAverageRating": 3.5 } })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn summary_without_reviews_is_null(pool: PgPool) {
    let data = execute_graphql(pool, &summary_query(COMPLETED_TRIAL_ID)).await;

    assert_eq!(
        data,
        json!({ "trial": { "myRating": null, "otherReviewCount": 0, "weightedAverageRating": null } })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures(
        "../../fixtures/projects.sql",
        "../../fixtures/trials.sql",
        "../../fixtures/steps.sql"
    )
)]
async fn completing_a_trial_returns_an_empty_summary(pool: PgPool) {
    sqlx::query("UPDATE steps SET completed_at = NOW() WHERE completed_at IS NULL")
        .execute(&pool)
        .await
        .unwrap();
    let data = execute_graphql(
        pool,
        &format!(
            r#"mutation {{ completeTrial(id: "{TRIAL_ID}") {{
                myRating otherReviewCount weightedAverageRating
            }} }}"#
        ),
    )
    .await;

    assert_eq!(
        data,
        json!({ "completeTrial": { "myRating": null, "otherReviewCount": 0, "weightedAverageRating": null } })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn creating_a_trial_returns_an_empty_summary(pool: PgPool) {
    let data = execute_graphql(
        pool,
        r#"mutation { createTrial(input: { projectId: "11111111-1111-1111-1111-111111111111" }) {
            myRating otherReviewCount weightedAverageRating
        } }"#,
    )
    .await;

    assert_eq!(
        data,
        json!({ "createTrial": { "myRating": null, "otherReviewCount": 0, "weightedAverageRating": null } })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn own_zero_stars_is_distinct_from_unreviewed(pool: PgPool) {
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 0)).await;
    insert_review(&pool, COMPLETED_TRIAL_ID, None, 3).await;

    let data = execute_graphql(pool, &summary_query(COMPLETED_TRIAL_ID)).await;

    assert_eq!(data["trial"]["myRating"], json!(0));
    assert_eq!(data["trial"]["otherReviewCount"], json!(1));
    assert_eq!(data["trial"]["weightedAverageRating"], json!(1.0));
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn trial_list_summarizes_each_trial(pool: PgPool) {
    sqlx::query(
        "INSERT INTO trials (id, project_id, name, status) VALUES ($1, '11111111-1111-1111-1111-111111111111', 'Second Completed', 'completed')",
    )
    .bind(Uuid::parse_str(OTHER_COMPLETED_TRIAL_ID).unwrap())
    .execute(&pool)
    .await
    .unwrap();
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 5)).await;
    insert_review(&pool, OTHER_COMPLETED_TRIAL_ID, None, 1).await;

    let data = execute_graphql(
        pool,
        r#"{ trialsByProject(projectId: "11111111-1111-1111-1111-111111111111") {
            id myRating otherReviewCount weightedAverageRating
        } }"#,
    )
    .await;

    let by_id = |id: &str| -> Value {
        data["trialsByProject"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by_id(COMPLETED_TRIAL_ID)["myRating"], json!(5));
    assert_eq!(by_id(OTHER_COMPLETED_TRIAL_ID)["myRating"], json!(null));
    assert_eq!(
        by_id(OTHER_COMPLETED_TRIAL_ID)["otherReviewCount"],
        json!(1)
    );
    assert_eq!(by_id(TRIAL_ID)["weightedAverageRating"], json!(null));
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn deleting_a_trial_deletes_its_reviews(pool: PgPool) {
    execute_graphql(pool.clone(), &rate(COMPLETED_TRIAL_ID, 3)).await;

    sqlx::query("DELETE FROM trials WHERE id = $1")
        .bind(Uuid::parse_str(COMPLETED_TRIAL_ID).unwrap())
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(review_count(&pool).await, 0);
}
