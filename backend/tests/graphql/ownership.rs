//! ユーザー A が B の ID を指定してすべての query・mutation を呼んでも、存在しない ID と同じ応答になり、B のデータが変わらないことを確かめる。

use std::collections::BTreeSet;

use async_graphql::Request;
use bake_loose::global;
use bake_loose::presentation::graphql::build_schema;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::graphql::schema::{
    execute_graphql_as, execute_graphql_with_errors_as, resources_without_keys, user_a, user_b,
};

struct Ids {
    project: String,
    trial: String,
    step: String,
    parameter: String,
}

impl Ids {
    fn nonexistent() -> Self {
        Self {
            project: Uuid::new_v4().to_string(),
            trial: Uuid::new_v4().to_string(),
            step: Uuid::new_v4().to_string(),
            parameter: Uuid::new_v4().to_string(),
        }
    }
}

/// 戻り値の型に依らず成否を見られるよう、`build` が作る文書の選択は `__typename` だけにする
struct Operation {
    field: &'static str,
    build: fn(&Ids) -> String,
}

const ID_OPERATIONS: &[Operation] = &[
    Operation {
        field: "project",
        build: |ids| format!(r#"{{ project(id: "{}") {{ __typename }} }}"#, ids.project),
    },
    Operation {
        field: "trial",
        build: |ids| format!(r#"{{ trial(id: "{}") {{ __typename }} }}"#, ids.trial),
    },
    Operation {
        field: "trialsByProject",
        build: |ids| {
            format!(
                r#"{{ trialsByProject(projectId: "{}") {{ __typename }} }}"#,
                ids.project
            )
        },
    },
    Operation {
        field: "createTrial",
        build: |ids| {
            format!(
                r#"mutation {{ createTrial(input: {{ projectId: "{}", name: "侵入" }}) {{ __typename }} }}"#,
                ids.project
            )
        },
    },
    Operation {
        field: "updateTrial",
        build: |ids| {
            format!(
                r#"mutation {{ updateTrial(id: "{}", input: {{ name: "改ざん" }}) {{ __typename }} }}"#,
                ids.trial
            )
        },
    },
    Operation {
        field: "addStep",
        build: |ids| {
            format!(
                r#"mutation {{ addStep(trialId: "{}", input: {{ name: "侵入" }}) {{ __typename }} }}"#,
                ids.trial
            )
        },
    },
    Operation {
        field: "updateStep",
        build: |ids| {
            format!(
                r#"mutation {{ updateStep(trialId: "{}", stepId: "{}", input: {{ name: "改ざん" }}) {{ __typename }} }}"#,
                ids.trial, ids.step
            )
        },
    },
    Operation {
        field: "addParameter",
        build: |ids| {
            format!(
                r#"mutation {{ addParameter(trialId: "{}", stepId: "{}", content: {{ type: "text", value: "侵入" }}) {{ __typename }} }}"#,
                ids.trial, ids.step
            )
        },
    },
    Operation {
        field: "updateParameter",
        build: |ids| {
            format!(
                r#"mutation {{ updateParameter(trialId: "{}", stepId: "{}", parameterId: "{}", content: {{ type: "text", value: "改ざん" }}) {{ __typename }} }}"#,
                ids.trial, ids.step, ids.parameter
            )
        },
    },
    Operation {
        field: "removeParameter",
        build: |ids| {
            format!(
                r#"mutation {{ removeParameter(trialId: "{}", stepId: "{}", parameterId: "{}") {{ __typename }} }}"#,
                ids.trial, ids.step, ids.parameter
            )
        },
    },
    Operation {
        field: "completeStep",
        build: |ids| {
            format!(
                r#"mutation {{ completeStep(trialId: "{}", stepId: "{}") {{ __typename }} }}"#,
                ids.trial, ids.step
            )
        },
    },
    Operation {
        field: "completeTrial",
        build: |ids| {
            format!(
                r#"mutation {{ completeTrial(id: "{}") {{ __typename }} }}"#,
                ids.trial
            )
        },
    },
    Operation {
        field: "rateTrial",
        build: |ids| {
            format!(
                r#"mutation {{ rateTrial(trialId: "{}", rating: 1) {{ __typename }} }}"#,
                ids.trial
            )
        },
    },
];

/// 自分のデータだけを返す・作る操作。所有者の扱いは `tests/graphql/projects/{list,create}.rs` で確かめている
const OWN_DATA_OPERATIONS: &[&str] = &["projects", "createProject"];

/// 共有リンク用の操作。他人の Trial を対象にできる例外で、所有者による制限は受けない。
/// 取得できる項目と、完成していない Trial の扱いは `tests/shared_trial.rs` で確かめている
const SHARED_LINK_OPERATIONS: &[&str] = &["sharedTrial", "rateSharedTrial"];

async fn seed_victim(pool: &PgPool) -> Ids {
    let b = user_b();
    let project = execute_graphql_as(
        pool.clone(),
        &b,
        r#"mutation { createProject(input: { name: "B の Project" }) { id } }"#,
    )
    .await;
    let project_id = project["createProject"]["id"].as_str().unwrap().to_string();

    let trial = execute_graphql_as(
        pool.clone(),
        &b,
        &format!(
            r#"mutation {{ createTrial(input: {{ projectId: "{project_id}", name: "B の Trial" }}) {{ id }} }}"#
        ),
    )
    .await;
    let trial_id = trial["createTrial"]["id"].as_str().unwrap().to_string();

    let step = execute_graphql_as(
        pool.clone(),
        &b,
        &format!(
            r#"mutation {{ addStep(trialId: "{trial_id}", input: {{ name: "B の Step" }}) {{ id }} }}"#
        ),
    )
    .await;
    let step_id = step["addStep"]["id"].as_str().unwrap().to_string();

    let parameter = execute_graphql_as(
        pool.clone(),
        &b,
        &format!(
            r#"mutation {{ addParameter(trialId: "{trial_id}", stepId: "{step_id}", content: {{ type: "text", value: "B のメモ" }}) {{ id }} }}"#
        ),
    )
    .await;
    let parameter_id = parameter["addParameter"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    Ids {
        project: project_id,
        trial: trial_id,
        step: step_id,
        parameter: parameter_id,
    }
}

async fn snapshot_of_b(pool: &PgPool, ids: &Ids) -> Value {
    let query = format!(
        r#"{{
            projects {{ id name }}
            trial(id: "{}") {{
                id name memo status completedAt myRating otherReviewCount weightedAverageRating
                steps {{ id name position isCompleted parameters {{ id content }} }}
            }}
            trialsByProject(projectId: "{}") {{ id }}
        }}"#,
        ids.trial, ids.project
    );
    execute_graphql_as(pool.clone(), &user_b(), &query).await
}

fn comparable(response: &async_graphql::Response) -> Value {
    let errors: Vec<Value> = response
        .errors
        .iter()
        .map(|e| {
            json!({
                "message": e.message,
                "code": e.extensions.as_ref().and_then(|x| x.get("code")).map(|c| c.to_string()),
            })
        })
        .collect();
    json!({
        "data": response.data.clone().into_json().unwrap(),
        "errors": errors,
    })
}

#[sqlx::test(migrations = "./migrations")]
async fn other_users_ids_get_the_same_response_as_nonexistent_ids(pool: PgPool) {
    let victim = seed_victim(&pool).await;
    let before = snapshot_of_b(&pool, &victim).await;

    for operation in ID_OPERATIONS {
        let against_victim =
            execute_graphql_with_errors_as(pool.clone(), &user_a(), &(operation.build)(&victim))
                .await;
        let against_nonexistent = execute_graphql_with_errors_as(
            pool.clone(),
            &user_a(),
            &(operation.build)(&Ids::nonexistent()),
        )
        .await;

        let observed = comparable(&against_victim);
        assert_eq!(
            observed,
            comparable(&against_nonexistent),
            "{}: 他のユーザーの ID への応答が、存在しない ID への応答と違う",
            operation.field
        );
        // 両方が「たまたま同じ形で成功した」状態を除く: 何も見つからない応答であること
        let found_nothing = observed["data"]
            .as_object()
            .map(|data| data.values().all(|v| v.is_null() || v == &json!([])))
            .unwrap_or(true);
        assert!(
            found_nothing,
            "{}: 他のユーザーのデータに到達できている: {observed}",
            operation.field
        );
    }

    assert_eq!(
        snapshot_of_b(&pool, &victim).await,
        before,
        "A の操作で B のデータが変わった"
    );
}

async fn complete_remaining_steps(pool: &PgPool, ids: &Ids) {
    let steps = execute_graphql_as(
        pool.clone(),
        &user_b(),
        &format!(
            r#"{{ trial(id: "{}") {{ steps {{ id isCompleted }} }} }}"#,
            ids.trial
        ),
    )
    .await;
    for step in steps["trial"]["steps"].as_array().unwrap() {
        if step["isCompleted"] == true {
            continue;
        }
        let response = execute_graphql_with_errors_as(
            pool.clone(),
            &user_b(),
            &format!(
                r#"mutation {{ completeStep(trialId: "{}", stepId: "{}") {{ __typename }} }}"#,
                ids.trial,
                step["id"].as_str().unwrap()
            ),
        )
        .await;
        assert!(response.errors.is_empty(), "{:?}", response.errors);
    }
}

/// 上のテストの GraphQL 文書が正しいことを、所有者 B 自身で呼んで確かめる
#[sqlx::test(migrations = "./migrations")]
async fn operations_succeed_for_the_owner(pool: PgPool) {
    let victim = seed_victim(&pool).await;

    // 状態遷移の都合で、ID_OPERATIONS の並び順に呼ぶ（Parameter の削除は Step の完了より前、Trial の完了、Trial のレビューの順）
    for operation in ID_OPERATIONS {
        if operation.field == "completeTrial" {
            complete_remaining_steps(&pool, &victim).await;
        }
        let response =
            execute_graphql_with_errors_as(pool.clone(), &user_b(), &(operation.build)(&victim))
                .await;
        assert!(
            response.errors.is_empty(),
            "{}: 所有者の呼び出しが失敗した: {:?}",
            operation.field,
            response.errors
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn every_operation_is_covered(pool: PgPool) {
    let schema = build_schema();
    let request = Request::new(
        r#"{
            __schema {
                queryType { fields { name } }
                mutationType { fields { name } }
            }
        }"#,
    );
    let response = global::scope(resources_without_keys(pool), schema.execute(request)).await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let data = response.data.into_json().unwrap();

    let in_schema: BTreeSet<String> = ["queryType", "mutationType"]
        .iter()
        .flat_map(|root| data["__schema"][root]["fields"].as_array().unwrap().clone())
        .map(|field| field["name"].as_str().unwrap().to_string())
        .collect();
    let covered: BTreeSet<String> = ID_OPERATIONS
        .iter()
        .map(|operation| operation.field)
        .chain(OWN_DATA_OPERATIONS.iter().copied())
        .chain(SHARED_LINK_OPERATIONS.iter().copied())
        .map(str::to_string)
        .collect();

    assert_eq!(
        in_schema, covered,
        "スキーマの query・mutation と、所有者による絞り込みのテストの対象が一致しない。\
         新しい操作を足したら tests/graphql/ownership.rs に加えること"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn shared_link_operations_reach_other_users_completed_trials(pool: PgPool) {
    let victim = seed_victim(&pool).await;
    complete_remaining_steps(&pool, &victim).await;
    execute_graphql_as(
        pool.clone(),
        &user_b(),
        &format!(
            r#"mutation {{ completeTrial(id: "{}") {{ id }} }}"#,
            victim.trial
        ),
    )
    .await;

    let viewed = execute_graphql_as(
        pool.clone(),
        &user_a(),
        &format!(r#"{{ sharedTrial(id: "{}") {{ name }} }}"#, victim.trial),
    )
    .await;
    let rated = execute_graphql_as(
        pool,
        &user_a(),
        &format!(
            r#"mutation {{ rateSharedTrial(trialId: "{}", rating: 3) {{ myRating }} }}"#,
            victim.trial
        ),
    )
    .await;

    assert_eq!(viewed, json!({ "sharedTrial": { "name": "B の Trial" } }));
    assert_eq!(rated, json!({ "rateSharedTrial": { "myRating": 3 } }));
}
