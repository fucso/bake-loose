//! 共有リンク（Trial の ID）から、未ログインの人も含めて完成した Trial を見る・レビューする操作を、
//! HTTP の入口から確かめる。

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use bake_loose::create_app;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::presentation::graphql::public_operations::PUBLIC_ROOT_FIELDS;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use support::{jwks, signed_token, valid_claims, PROJECT_ID};

const OWNER: &str = "uid-owner";
const REVIEWER: &str = "uid-reviewer";

fn app(pool: PgPool) -> Router {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), true, jwks());
    create_app(pool, Arc::new(verifier))
}

/// `uid` が None なら未ログイン、`browser` が None ならブラウザの識別子なし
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
    format!(r#"{{ sharedTrial(id: "{trial_id}") {{ name myRating canReview }} }}"#)
}

fn rate(trial_id: Uuid, rating: i32) -> String {
    format!(
        r#"mutation {{ rateSharedTrial(trialId: "{trial_id}", rating: {rating}) {{ myRating canReview }} }}"#
    )
}

fn code(body: &Value) -> &Value {
    &body["errors"][0]["extensions"]["code"]
}

async fn seed_trial(app: &Router, pool: &PgPool, status: &str) -> Uuid {
    call(app, Some(OWNER), None, "{ projects { id } }").await;
    let owner: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE firebase_uid = $1")
        .bind(OWNER)
        .fetch_one(pool)
        .await
        .unwrap();
    let project_id = Uuid::new_v4();
    sqlx::query("INSERT INTO projects (id, owner_id, name) VALUES ($1, $2, 'P')")
        .bind(project_id)
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
    let trial_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO trials (id, project_id, name, memo, status) VALUES ($1, $2, '共有する Trial', '秘密のメモ', $3)",
    )
    .bind(trial_id)
    .bind(project_id)
    .bind(status)
    .execute(pool)
    .await
    .unwrap();
    trial_id
}

async fn review_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM trial_reviews")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn users_and_guests_each_review_once_and_the_owner_sees_the_summary(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;
    let (guest_1, guest_2, guest_3) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let (reviewer_browser, owner_browser) = (Uuid::new_v4(), Uuid::new_v4());

    // ログイン中の別のユーザー: 2 回目は上書き
    for rating in [4, 2] {
        let (_, body) = call(
            &app,
            Some(REVIEWER),
            Some(reviewer_browser),
            &rate(trial_id, rating),
        )
        .await;
        assert_eq!(
            body,
            json!({ "data": { "rateSharedTrial": { "myRating": rating, "canReview": true } } })
        );
    }
    // 未ログインのブラウザ: 2 回目は上書き
    for rating in [3, 5] {
        call(&app, None, Some(guest_1), &rate(trial_id, rating)).await;
    }
    call(&app, None, Some(guest_2), &rate(trial_id, 1)).await;
    // 同じブラウザからの同時の投稿
    let posts: Vec<_> = (0..10)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move { call(&app, None, Some(guest_3), &rate(trial_id, 3)).await })
        })
        .collect();
    for post in posts {
        let (status, body) = post.await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert!(body["errors"].is_null(), "{body}");
    }
    // 所有者が共有リンクから投稿すると、自分のレビューとして数える（2 回目は上書き）
    for rating in [1, 5] {
        call(
            &app,
            Some(OWNER),
            Some(owner_browser),
            &rate(trial_id, rating),
        )
        .await;
    }

    assert_eq!(review_count(&pool).await, 5);
    // 所有者 5（重み 2）、他の人 2 + 5 + 1 + 3 = 11 を 4 件 → (10 + 11) / 6
    let (_, body) = call(
        &app,
        Some(OWNER),
        None,
        &format!(
            r#"{{ trial(id: "{trial_id}") {{ myRating otherReviewCount weightedAverageRating }} }}"#
        ),
    )
    .await;
    assert_eq!(
        body,
        json!({ "data": { "trial": {
            "myRating": 5, "otherReviewCount": 4, "weightedAverageRating": 3.5
        } } })
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_cannot_review_where_the_same_browser_reviewed_logged_in(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;
    let browser = Uuid::new_v4();
    call(&app, Some(REVIEWER), Some(browser), &rate(trial_id, 4)).await;

    let (status, body) = call(&app, None, Some(browser), &rate(trial_id, 1)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(code(&body), "REVIEWED_LOGIN_REQUIRED");
    assert!(
        !body.to_string().contains('4'),
        "つけてある星を返さない: {body}"
    );
    let ratings: Vec<i16> = sqlx::query_scalar("SELECT rating FROM trial_reviews")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ratings, vec![4]);

    let (_, same_browser) = call(&app, None, Some(browser), &view(trial_id)).await;
    assert_eq!(
        same_browser,
        json!({ "data": { "sharedTrial": {
            "name": "共有する Trial", "myRating": null, "canReview": false
        } } })
    );
    let (_, other_browser) = call(&app, None, Some(Uuid::new_v4()), &view(trial_id)).await;
    assert_eq!(other_browser["data"]["sharedTrial"]["canReview"], true);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_sees_only_the_shared_fields(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;
    let browser = Uuid::new_v4();

    let (_, body) = call(&app, None, Some(browser), &view(trial_id)).await;
    assert_eq!(
        body,
        json!({ "data": { "sharedTrial": {
            "name": "共有する Trial", "myRating": null, "canReview": true
        } } })
    );

    let (_, schema) = call(
        &app,
        None,
        None,
        r#"{ __type(name: "SharedTrial") { fields { name } } }"#,
    )
    .await;
    let fields: BTreeSet<&str> = schema["data"]["__type"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        fields,
        BTreeSet::from(["id", "name", "completedAt", "myRating", "canReview"])
    );

    // メモや他の人の評価は、型にないので選択できない
    for field in ["memo", "steps", "projectId", "otherReviewCount"] {
        let (_, body) = call(
            &app,
            None,
            Some(browser),
            &format!(r#"{{ sharedTrial(id: "{trial_id}") {{ {field} }} }}"#),
        )
        .await;
        assert!(body["data"].is_null(), "{field}: {body}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn in_progress_and_unknown_trials_get_the_same_not_found(pool: PgPool) {
    let app = app(pool.clone());
    let in_progress = seed_trial(&app, &pool, "in_progress").await;
    let browser = Uuid::new_v4();

    for uid in [None, Some(REVIEWER)] {
        let unknown = Uuid::new_v4();
        let (_, a) = call(&app, uid, Some(browser), &view(in_progress)).await;
        let (_, b) = call(&app, uid, Some(browser), &view(unknown)).await;
        assert_eq!(code(&a), "NOT_FOUND");
        assert_eq!(a, b);

        let (_, a) = call(&app, uid, Some(browser), &rate(in_progress, 3)).await;
        let (_, b) = call(&app, uid, Some(browser), &rate(unknown, 3)).await;
        assert_eq!(code(&a), "NOT_FOUND");
        assert_eq!(a, b);
    }
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_needs_a_browser_id_and_a_valid_rating(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;

    let (_, no_browser) = call(&app, None, None, &rate(trial_id, 3)).await;
    let (_, out_of_range) = call(&app, None, Some(Uuid::new_v4()), &rate(trial_id, 6)).await;

    assert_eq!(code(&no_browser), "VALIDATION_ERROR");
    assert_eq!(code(&out_of_range), "VALIDATION_ERROR");
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_can_call_only_the_shared_link_operations(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;

    assert_eq!(PUBLIC_ROOT_FIELDS, ["sharedTrial", "rateSharedTrial"]);

    let (_, schema) = call(
        &app,
        None,
        None,
        r#"{ __schema { queryType { fields { name } } mutationType { fields { name } } } }"#,
    )
    .await;
    let names = |root: &str| -> Vec<String> {
        schema["data"]["__schema"][root]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_string())
            .collect()
    };
    let (queries, mutations) = (names("queryType"), names("mutationType"));
    for public in PUBLIC_ROOT_FIELDS {
        assert!(
            queries.iter().chain(&mutations).any(|n| n == public),
            "許可リストの {public} がスキーマにない"
        );
    }

    let guarded = queries
        .iter()
        .map(|n| ("query", n))
        .chain(mutations.iter().map(|n| ("mutation", n)))
        .filter(|(_, n)| !PUBLIC_ROOT_FIELDS.contains(&n.as_str()));
    for (kind, name) in guarded {
        // 引数が足りなくても、入口で先に拒否される
        let (status, body) = call(
            &app,
            None,
            Some(Uuid::new_v4()),
            &format!("{kind} {{ {name} }}"),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}");
        assert_eq!(code(&body), "UNAUTHENTICATED", "{name}: {body}");
        assert!(body["data"].is_null(), "{name}: {body}");
    }

    // 共有リンク用の操作と同じリクエストに混ぜても拒否する（共有リンク用の操作も実行しない）
    let mixed = [
        format!(
            r#"mutation {{ rateSharedTrial(trialId: "{trial_id}", rating: 3) {{ myRating }} projects: createProject(input: {{ name: "x" }}) {{ id }} }}"#
        ),
        format!(
            r#"mutation {{ ...F }} fragment F on Mutation {{ rateSharedTrial(trialId: "{trial_id}", rating: 3) {{ myRating }} createProject(input: {{ name: "x" }}) {{ id }} }}"#
        ),
    ];
    for query in mixed {
        let (_, body) = call(&app, None, Some(Uuid::new_v4()), &query).await;
        assert_eq!(code(&body), "UNAUTHENTICATED", "{body}");
        assert!(body["data"].is_null(), "{body}");
    }
    assert_eq!(review_count(&pool).await, 0);
    let projects: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(projects, 1, "未ログインで Project が作られた");
}

#[sqlx::test(migrations = "./migrations")]
async fn invalid_token_is_rejected_even_for_shared_link_operations(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;
    let request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, "Bearer not-a-token")
        .header("X-Browser-Id", Uuid::new_v4().to_string())
        .body(Body::from(json!({ "query": view(trial_id) }).to_string()))
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
