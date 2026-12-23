mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use bake_loose::create_app;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use support::{jwks, signed_token, valid_claims, PROJECT_ID};

const OWNER: &str = "uid-owner";
const REVIEWER: &str = "uid-reviewer";
const OTHER: &str = "uid-other";

fn app(pool: PgPool) -> Router {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), true, jwks());
    create_app(pool, Arc::new(verifier))
}

async fn call(
    app: &Router,
    uid: Option<&str>,
    browser: Option<Uuid>,
    query: &str,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(uid) = uid {
        let token = signed_token(&valid_claims(uid));
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(browser) = browser {
        request = request.header("X-Browser-Id", browser.to_string());
    }
    let body = json!({ "query": query }).to_string();
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

fn view(trial_id: Uuid) -> String {
    format!(r#"{{ sharedTrial(id: "{trial_id}") {{ myRating canReview }} }}"#)
}

fn rate(trial_id: Uuid, rating: i32) -> String {
    format!(
        r#"mutation {{ rateSharedTrial(trialId: "{trial_id}", rating: {rating}) {{ myRating canReview }} }}"#
    )
}

fn summary(trial_id: Uuid) -> String {
    format!(
        r#"{{ trial(id: "{trial_id}") {{ myRating otherReviewCount weightedAverageRating }} }}"#
    )
}

async fn user_id(pool: &PgPool, uid: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM users WHERE firebase_uid = $1")
        .bind(uid)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn seed_trials(app: &Router, pool: &PgPool, count: usize) -> Vec<Uuid> {
    call(app, Some(OWNER), None, "{ projects { id } }").await;
    let owner = user_id(pool, OWNER).await;
    let mut ids = Vec::new();
    for index in 0..count {
        let project_id = Uuid::new_v4();
        sqlx::query("INSERT INTO projects (id, owner_id, name) VALUES ($1, $2, $3)")
            .bind(project_id)
            .bind(owner)
            .bind(format!("P{index}"))
            .execute(pool)
            .await
            .unwrap();
        let trial_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO trials (id, project_id, name, status) VALUES ($1, $2, 'T', 'completed')",
        )
        .bind(trial_id)
        .bind(project_id)
        .execute(pool)
        .await
        .unwrap();
        ids.push(trial_id);
    }
    ids
}

async fn guest_rates(app: &Router, browser: Uuid, trials: &[Uuid], ratings: &[i32]) {
    for (trial_id, rating) in trials.iter().zip(ratings) {
        let (_, body) = call(app, None, Some(browser), &rate(*trial_id, *rating)).await;
        assert!(body["errors"].is_null(), "{body}");
    }
}

/// (trial_id, user の firebase_uid（未ログインは None）, rating)
async fn reviews(pool: &PgPool) -> Vec<(Uuid, Option<String>, i16)> {
    sqlx::query_as(
        r#"
        SELECT r.trial_id, u.firebase_uid, r.rating
        FROM trial_reviews r LEFT JOIN users u ON u.id = r.user_id
        ORDER BY r.trial_id, r.rating
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

fn owned_by(uid: &str, ratings_by_trial: &[(Uuid, i16)]) -> Vec<(Uuid, Option<String>, i16)> {
    let mut rows: Vec<_> = ratings_by_trial
        .iter()
        .map(|(trial_id, rating)| (*trial_id, Some(uid.to_string()), *rating))
        .collect();
    rows.sort();
    rows
}

#[sqlx::test(migrations = "./migrations")]
async fn a_new_user_gets_every_guest_review_of_the_browser_in_the_first_response(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 3).await;
    let browser = Uuid::new_v4();
    guest_rates(&app, browser, &trials, &[3, 4, 5]).await;

    let (status, body) = call(&app, Some(REVIEWER), Some(browser), &view(trials[1])).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "data": { "sharedTrial": { "myRating": 4, "canReview": true } } })
    );
    assert_eq!(
        reviews(&pool).await,
        owned_by(REVIEWER, &[(trials[0], 3), (trials[1], 4), (trials[2], 5)])
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn an_existing_user_gets_every_guest_review_of_the_browser(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 2).await;
    call(
        &app,
        Some(REVIEWER),
        Some(Uuid::new_v4()),
        "{ projects { id } }",
    )
    .await;
    let browser = Uuid::new_v4();
    guest_rates(&app, browser, &trials, &[2, 5]).await;

    call(&app, Some(REVIEWER), Some(browser), "{ projects { id } }").await;

    assert_eq!(
        reviews(&pool).await,
        owned_by(REVIEWER, &[(trials[0], 2), (trials[1], 5)])
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn the_users_own_review_wins_and_the_summary_counts_it_once(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 2).await;
    call(
        &app,
        Some(REVIEWER),
        Some(Uuid::new_v4()),
        &rate(trials[0], 5),
    )
    .await;
    let browser = Uuid::new_v4();
    guest_rates(&app, browser, &trials, &[1, 3]).await;

    call(&app, Some(REVIEWER), Some(browser), "{ projects { id } }").await;

    assert_eq!(
        reviews(&pool).await,
        owned_by(REVIEWER, &[(trials[0], 5), (trials[1], 3)])
    );
    let (_, body) = call(&app, Some(OWNER), None, &summary(trials[0])).await;
    assert_eq!(
        body,
        json!({ "data": { "trial": {
            "myRating": null, "otherReviewCount": 1, "weightedAverageRating": 5.0
        } } })
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn reviews_already_linked_to_a_user_stay_when_another_user_logs_in(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 2).await;
    let browser = Uuid::new_v4();
    call(&app, Some(REVIEWER), Some(browser), &rate(trials[0], 4)).await;
    guest_rates(&app, browser, &trials[1..], &[2]).await;

    call(&app, Some(OTHER), Some(browser), "{ projects { id } }").await;
    call(&app, Some(OWNER), Some(browser), "{ projects { id } }").await;

    let mut expected = owned_by(REVIEWER, &[(trials[0], 4)]);
    expected.extend(owned_by(OTHER, &[(trials[1], 2)]));
    expected.sort();
    assert_eq!(reviews(&pool).await, expected);
}

#[sqlx::test(migrations = "./migrations")]
async fn other_browsers_reviews_are_not_linked(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 1).await;
    let other_browser = Uuid::new_v4();
    guest_rates(&app, other_browser, &trials, &[2]).await;

    call(
        &app,
        Some(REVIEWER),
        Some(Uuid::new_v4()),
        "{ projects { id } }",
    )
    .await;
    call(&app, Some(REVIEWER), None, "{ projects { id } }").await;

    assert_eq!(reviews(&pool).await, vec![(trials[0], None, 2)]);
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_requests_of_one_user_link_each_review_once(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 4).await;
    let browser = Uuid::new_v4();
    guest_rates(&app, browser, &trials, &[1, 2, 3, 4]).await;
    // 紐づけと同時に、同じユーザーが別のブラウザから同じ Trial にレビューする
    let writer_browser = Uuid::new_v4();

    let requests: Vec<_> = (0..12)
        .map(|index| {
            let app = app.clone();
            let trial_id = trials[0];
            tokio::spawn(async move {
                if index % 3 == 0 {
                    call(
                        &app,
                        Some(REVIEWER),
                        Some(writer_browser),
                        &rate(trial_id, 5),
                    )
                    .await
                } else {
                    call(&app, Some(REVIEWER), Some(browser), &view(trial_id)).await
                }
            })
        })
        .collect();
    for request in requests {
        let (status, body) = request.await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert!(body["errors"].is_null(), "{body}");
    }

    let rows = reviews(&pool).await;
    assert_eq!(rows.len(), 4);
    assert!(rows
        .iter()
        .all(|(_, uid, _)| uid.as_deref() == Some(REVIEWER)));
    let rating_of = |trial_id: Uuid| rows.iter().find(|(id, _, _)| *id == trial_id).unwrap().2;
    assert_eq!(
        [
            rating_of(trials[1]),
            rating_of(trials[2]),
            rating_of(trials[3])
        ],
        [2, 3, 4]
    );
    assert!(matches!(rating_of(trials[0]), 1 | 5));
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_logins_of_two_users_give_the_reviews_to_one_of_them(pool: PgPool) {
    let app = app(pool.clone());
    let trials = seed_trials(&app, &pool, 4).await;
    let browser = Uuid::new_v4();
    guest_rates(&app, browser, &trials, &[1, 2, 3, 4]).await;

    let requests: Vec<_> = (0..10)
        .map(|index| {
            let app = app.clone();
            let uid = if index % 2 == 0 { REVIEWER } else { OTHER };
            tokio::spawn(async move {
                call(&app, Some(uid), Some(browser), "{ projects { id } }").await
            })
        })
        .collect();
    for request in requests {
        let (status, body) = request.await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert!(body["errors"].is_null(), "{body}");
    }

    let rows = reviews(&pool).await;
    assert_eq!(rows.len(), 4);
    let winner = rows[0].1.clone();
    assert!(winner.is_some());
    assert!(rows.iter().all(|(_, uid, _)| *uid == winner));
}
