use reqwest::StatusCode;
use serde_json::{json, Value};
use sqlx::PgPool;

use super::helpers::{added_image, create_trial_with_step, jpeg};
use crate::graphql::schema::execute_graphql;

/// `image` は `id` と `url` を持つ
async fn assert_readable(image: &Value, expected: &[u8]) {
    let url = image["url"].as_str().unwrap();
    let key = format!("/images/{}.jpg?", image["id"].as_str().unwrap());
    assert!(url.contains(&key), "{url}");
    assert!(url.contains("X-Amz-Expires=3600"), "{url}");

    let response = reqwest::get(url).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "image/jpeg");
    assert!(
        response.bytes().await.unwrap() == expected,
        "読んだ中身が、追加した画像と違う"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn images_of_completed_trial_and_step_are_listed_in_order_readable_and_removable(
    pool: PgPool,
) {
    let (trial_id, step_id) = create_trial_with_step(&pool).await;
    execute_graphql(
        pool.clone(),
        &format!(
            r#"mutation {{ completeStep(trialId: "{trial_id}", stepId: "{step_id}") {{ id }} }}"#
        ),
    )
    .await;
    execute_graphql(
        pool.clone(),
        &format!(r#"mutation {{ completeTrial(id: "{trial_id}") {{ id }} }}"#),
    )
    .await;

    // 大きさを変えて、中身で画像を区別できるようにする
    let trial_files = [jpeg(8, 8), jpeg(16, 8), jpeg(24, 8)];
    let step_files = [jpeg(8, 16), jpeg(8, 24)];
    let mut on_trial = Vec::new();
    for file in &trial_files {
        on_trial.push(added_image(&pool, &trial_id, None, file).await);
    }
    let mut on_step = Vec::new();
    for file in &step_files {
        on_step.push(added_image(&pool, &trial_id, Some(&step_id), file).await);
    }

    let ids = |images: &[Value]| -> Vec<Value> {
        images
            .iter()
            .map(|image| json!({ "id": image["id"] }))
            .collect()
    };
    let list_ids = format!(
        r#"{{ trial(id: "{trial_id}") {{ images {{ id }} steps {{ images {{ id }} }} }} }}"#
    );
    assert_eq!(
        execute_graphql(pool.clone(), &list_ids).await,
        json!({ "trial": {
            "images": ids(&on_trial),
            "steps": [{ "images": ids(&on_step) }],
        } })
    );

    // 追加の応答の URL と、取得した URL の両方で中身を読める
    let listed = execute_graphql(
        pool.clone(),
        &format!(
            r#"{{ trial(id: "{trial_id}") {{ images {{ id url }} steps {{ images {{ id url }} }} }} }}"#
        ),
    )
    .await;
    for (index, file) in trial_files.iter().enumerate() {
        assert_readable(&on_trial[index], file).await;
        assert_readable(&listed["trial"]["images"][index], file).await;
    }
    for (index, file) in step_files.iter().enumerate() {
        assert_readable(&on_step[index], file).await;
        assert_readable(&listed["trial"]["steps"][0]["images"][index], file).await;
    }

    for removed in [&on_trial[1], &on_step[0]] {
        let id = removed["id"].as_str().unwrap();
        assert_eq!(
            execute_graphql(
                pool.clone(),
                &format!(r#"mutation {{ removeImage(id: "{id}") }}"#)
            )
            .await,
            json!({ "removeImage": id })
        );
        let response = reqwest::get(removed["url"].as_str().unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(
        execute_graphql(pool.clone(), &list_ids).await,
        json!({ "trial": {
            "images": ids(&[on_trial[0].clone(), on_trial[2].clone()]),
            "steps": [{ "images": ids(&on_step[1..]) }],
        } })
    );
}
