mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use bake_loose::global::Resources;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::testing;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use support::{jwks, signed_token, valid_claims, PROJECT_ID};

const OWNER: &str = "uid-owner";
const REVIEWER: &str = "uid-reviewer";

const PUBLIC_OPERATIONS: &[&str] = &["sharedTrial", "rateSharedTrial"];

fn app(pool: PgPool) -> Router {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), true, jwks());
    testing::create_app(Resources {
        pool,
        token_verifier: Arc::new(verifier),
    })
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
    for rating in [3, 5] {
        call(&app, None, Some(guest_1), &rate(trial_id, rating)).await;
    }
    call(&app, None, Some(guest_2), &rate(trial_id, 1)).await;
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
    let (_, view_without_browser) = call(&app, None, None, &view(trial_id)).await;

    assert_eq!(code(&no_browser), "VALIDATION_ERROR");
    assert_eq!(code(&view_without_browser), "VALIDATION_ERROR");
    assert_eq!(code(&out_of_range), "VALIDATION_ERROR");
    assert_eq!(review_count(&pool).await, 0);
}

const SCHEMA: &str = r#"
    {
        __schema {
            subscriptionType { name }
            queryType { fields { name args { ...Input } type { ...TypeRef } } }
            mutationType { fields { name args { ...Input } type { ...TypeRef } } }
            types { name enumValues { name } inputFields { ...Input } }
        }
    }
    fragment Input on __InputValue { name defaultValue type { ...TypeRef } }
    fragment TypeRef on __Type {
        kind name ofType { kind name ofType { kind name ofType { kind name } } }
    }
"#;

fn required_arguments_with_dummy_values(
    inputs: &Value,
    types: &BTreeMap<&str, &Value>,
) -> Vec<String> {
    inputs
        .as_array()
        .unwrap()
        .iter()
        .filter(|input| input["type"]["kind"] == "NON_NULL" && input["defaultValue"].is_null())
        .map(|input| {
            let name = input["name"].as_str().unwrap();
            format!("{name}: {}", dummy_value(&input["type"], types))
        })
        .collect()
}

fn dummy_value(ty: &Value, types: &BTreeMap<&str, &Value>) -> String {
    let name = || ty["name"].as_str().unwrap();
    match ty["kind"].as_str().unwrap() {
        "NON_NULL" => dummy_value(&ty["ofType"], types),
        "LIST" => format!("[{}]", dummy_value(&ty["ofType"], types)),
        "ENUM" => types[name()]["enumValues"][0]["name"]
            .as_str()
            .unwrap()
            .to_string(),
        "INPUT_OBJECT" => format!(
            "{{ {} }}",
            required_arguments_with_dummy_values(&types[name()]["inputFields"], types).join(", ")
        ),
        _ => match name() {
            "ID" => format!(r#""{}""#, Uuid::new_v4()),
            "String" => r#""x""#.to_string(),
            "Int" => "1".to_string(),
            "Float" => "1.0".to_string(),
            "Boolean" => "true".to_string(),
            "JSON" => r#"{ type: "text", value: "x" }"#.to_string(),
            other => panic!("スカラー {other} の仮の値を dummy_value に足すこと"),
        },
    }
}

fn named_kind(ty: &Value) -> &str {
    if ty["ofType"].is_null() {
        ty["kind"].as_str().unwrap()
    } else {
        named_kind(&ty["ofType"])
    }
}

async fn row_counts(pool: &PgPool) -> Vec<i64> {
    let mut counts = Vec::new();
    for table in [
        "users",
        "projects",
        "trials",
        "steps",
        "parameters",
        "trial_reviews",
    ] {
        let count = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(pool)
            .await
            .unwrap();
        counts.push(count);
    }
    counts
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_can_call_only_the_shared_link_operations(pool: PgPool) {
    let app = app(pool.clone());
    seed_trial(&app, &pool, "completed").await;
    let before = row_counts(&pool).await;

    let (_, body) = call(&app, None, None, SCHEMA).await;
    let schema = &body["data"]["__schema"];
    assert!(
        schema["subscriptionType"].is_null(),
        "subscription を足したら、このテストの対象に含めること"
    );
    let types: BTreeMap<&str, &Value> = schema["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|ty| (ty["name"].as_str().unwrap(), ty))
        .collect();
    let operations: Vec<(&str, &Value)> = [("query", "queryType"), ("mutation", "mutationType")]
        .into_iter()
        .flat_map(|(kind, root)| {
            let fields = schema[root]["fields"].as_array().unwrap();
            fields.iter().map(move |field| (kind, field))
        })
        .collect();
    for public in PUBLIC_OPERATIONS {
        assert!(
            operations.iter().any(|(_, field)| field["name"] == *public),
            "許可リストの {public} がスキーマにない"
        );
    }

    for (kind, field) in operations {
        let name = field["name"].as_str().unwrap();
        if PUBLIC_OPERATIONS.contains(&name) {
            continue;
        }
        let arguments = required_arguments_with_dummy_values(&field["args"], &types);
        let arguments = if arguments.is_empty() {
            String::new()
        } else {
            format!("({})", arguments.join(", "))
        };
        let selection = match named_kind(&field["type"]) {
            "OBJECT" | "INTERFACE" | "UNION" => " { __typename }",
            _ => "",
        };
        let document = format!("{kind} {{ {name}{arguments}{selection} }}");

        let (status, body) = call(&app, None, Some(Uuid::new_v4()), &document).await;

        assert_eq!(status, StatusCode::OK, "{document}");
        assert_eq!(code(&body), "UNAUTHENTICATED", "{document}: {body}");
        assert!(body["data"][name].is_null(), "{document}: {body}");
    }
    assert_eq!(row_counts(&pool).await, before, "未ログインで書き込まれた");
}

/// mutation の項目は先頭から順に実行され、ログインは項目ごとに検証される。
/// 先に書いた共有リンク用の操作は保存され、応答の data は null になる
#[sqlx::test(migrations = "./migrations")]
async fn login_only_field_in_a_shared_link_request_is_rejected(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_trial(&app, &pool, "completed").await;
    let query = format!(
        r#"mutation {{ rateSharedTrial(trialId: "{trial_id}", rating: 3) {{ myRating }} createProject(input: {{ name: "x" }}) {{ id }} }}"#
    );

    let (_, body) = call(&app, None, Some(Uuid::new_v4()), &query).await;

    assert_eq!(code(&body), "UNAUTHENTICATED", "{body}");
    assert_eq!(body["errors"][0]["path"], json!(["createProject"]));
    assert!(body["data"].is_null(), "{body}");
    let projects: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(projects, 1, "未ログインで Project が作られた");
    assert_eq!(review_count(&pool).await, 1);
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
