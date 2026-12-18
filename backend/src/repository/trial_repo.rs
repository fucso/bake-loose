//! PgTrialRepository 実装

use std::collections::HashMap;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::models::parameter::Parameter;
use crate::domain::models::project::ProjectId;
use crate::domain::models::step::Step;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::{ParameterRow, StepRow, TrialRow};

/// PostgreSQL 用の TrialRepository 実装
///
/// `PgExecutor` を使用して、pool 直接または
/// トランザクション内のどちらでも動作する。
#[derive(Clone)]
pub struct PgTrialRepository {
    executor: PgExecutor,
}

impl PgTrialRepository {
    pub fn new(executor: PgExecutor) -> Self {
        Self { executor }
    }
}

#[async_trait]
impl TrialRepository for PgTrialRepository {
    async fn find_by_id(
        &self,
        id: &TrialId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError> {
        let query = sqlx::query_as::<_, TrialRow>(
            r#"
            SELECT trials.* FROM trials
            JOIN projects ON projects.id = trials.project_id
            WHERE trials.id = $1 AND projects.owner_id = $2
            "#,
        )
        .bind(id.0)
        .bind(owner_id.0);

        let trial_row = self
            .executor
            .fetch_optional(query)
            .await
            .map_err(|e| map_sqlx_error(e, "trial"))?;

        let Some(trial_row) = trial_row else {
            return Ok(None);
        };

        let steps = if scope < TrialScope::Step {
            Vec::new()
        } else {
            self.fetch_steps_by_trial_ids(&[trial_row.id], scope == TrialScope::Parameter)
                .await?
                .remove(&trial_row.id)
                .unwrap_or_default()
        };

        Ok(Some(trial_row.into_domain(steps)?))
    }

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError> {
        // created_at が同時刻になり得るため id もキーに加えて順序を決定的にする
        let query = sqlx::query_as::<_, TrialRow>(
            r#"
            SELECT trials.* FROM trials
            JOIN projects ON projects.id = trials.project_id
            WHERE trials.project_id = $1 AND projects.owner_id = $2
            ORDER BY trials.created_at, trials.id
            "#,
        )
        .bind(project_id.0)
        .bind(owner_id.0);

        let trial_rows = self
            .executor
            .fetch_all(query)
            .await
            .map_err(|e| map_sqlx_error(e, "trial"))?;

        let mut steps_by_trial = if scope < TrialScope::Step {
            HashMap::new()
        } else {
            let trial_ids: Vec<Uuid> = trial_rows.iter().map(|row| row.id).collect();
            self.fetch_steps_by_trial_ids(&trial_ids, scope == TrialScope::Parameter)
                .await?
        };

        trial_rows
            .into_iter()
            .map(|row| {
                let steps = steps_by_trial.remove(&row.id).unwrap_or_default();
                row.into_domain(steps)
            })
            .collect()
    }

    async fn save(&self, trial: &Trial, scope: TrialScope) -> Result<(), RepositoryError> {
        let status = TrialRow::status_column(trial.status());

        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO trials (id, project_id, name, memo, status, completed_at, created_at, updated_at)
                    VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())
                    ON CONFLICT (id) DO UPDATE SET
                        name = EXCLUDED.name,
                        memo = EXCLUDED.memo,
                        status = EXCLUDED.status,
                        completed_at = EXCLUDED.completed_at,
                        updated_at = NOW()
                    "#,
                )
                .bind(trial.id().0)
                .bind(trial.project_id().0)
                .bind(trial.name())
                .bind(trial.memo())
                .bind(status)
                .bind(trial.completed_at().copied().map(|d| d.into_fixed_offset())),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "trial"))?;

        if scope < TrialScope::Step {
            return Ok(());
        }

        // aggregate から取り除かれた Step を削除する（cascade で Parameter も削除される）
        let step_ids: Vec<Uuid> = trial.steps().iter().map(|step| step.id().0).collect();

        self.executor
            .execute(
                sqlx::query("DELETE FROM steps WHERE trial_id = $1 AND NOT (id = ANY($2))")
                    .bind(trial.id().0)
                    .bind(step_ids),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "step"))?;

        for step in trial.steps() {
            self.executor
                .execute(
                    sqlx::query(
                        r#"
                        INSERT INTO steps (id, trial_id, name, position, started_at, completed_at, created_at, updated_at)
                        VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())
                        ON CONFLICT (id) DO UPDATE SET
                            name = EXCLUDED.name,
                            position = EXCLUDED.position,
                            started_at = EXCLUDED.started_at,
                            completed_at = EXCLUDED.completed_at,
                            updated_at = NOW()
                        "#,
                    )
                    .bind(step.id().0)
                    .bind(trial.id().0)
                    .bind(step.name())
                    .bind(step.position())
                    .bind(step.started_at().copied().map(|d| d.into_fixed_offset()))
                    .bind(step.completed_at().copied().map(|d| d.into_fixed_offset())),
                )
                .await
                .map_err(|e| map_sqlx_error(e, "step"))?;

            if scope < TrialScope::Parameter {
                continue;
            }

            // aggregate から取り除かれた Parameter を削除する
            let parameter_ids: Vec<Uuid> =
                step.parameters().iter().map(|param| param.id().0).collect();

            self.executor
                .execute(
                    sqlx::query("DELETE FROM parameters WHERE step_id = $1 AND NOT (id = ANY($2))")
                        .bind(step.id().0)
                        .bind(parameter_ids),
                )
                .await
                .map_err(|e| map_sqlx_error(e, "parameter"))?;

            for parameter in step.parameters() {
                self.executor
                    .execute(
                        sqlx::query(
                            r#"
                            INSERT INTO parameters (id, step_id, content, created_at, updated_at)
                            VALUES ($1, $2, $3, NOW(), NOW())
                            ON CONFLICT (id) DO UPDATE SET
                                content = EXCLUDED.content,
                                updated_at = NOW()
                            "#,
                        )
                        .bind(parameter.id().0)
                        .bind(step.id().0)
                        .bind(sqlx::types::Json(parameter.content().clone())),
                    )
                    .await
                    .map_err(|e| map_sqlx_error(e, "parameter"))?;
            }
        }

        Ok(())
    }
}

impl PgTrialRepository {
    /// 指定した Trial ID 群に紐づく Step を取得する
    ///
    /// `include_parameters` が `true` のときだけ Parameter を併せて取得する。
    /// scope からの判定（Step を取得するか、Parameter まで取得するか）は呼び出し側で行う。
    ///
    /// Step・Parameter をそれぞれ一括取得してから Rust 側で組み立てることで、
    /// Trial 件数・Step 件数に対する N+1 クエリを避ける。
    async fn fetch_steps_by_trial_ids(
        &self,
        trial_ids: &[Uuid],
        include_parameters: bool,
    ) -> Result<HashMap<Uuid, Vec<Step>>, RepositoryError> {
        let step_rows = self.fetch_step_rows(trial_ids).await?;

        let mut parameters_by_step = if include_parameters {
            let step_ids: Vec<Uuid> = step_rows.iter().map(|row| row.id).collect();
            self.fetch_parameters_by_step_ids(&step_ids).await?
        } else {
            HashMap::new()
        };

        let mut steps_by_trial: HashMap<Uuid, Vec<Step>> = HashMap::new();
        for row in step_rows {
            let trial_id = row.trial_id;
            let parameters = parameters_by_step.remove(&row.id).unwrap_or_default();
            steps_by_trial
                .entry(trial_id)
                .or_default()
                .push(row.into_domain(parameters));
        }

        Ok(steps_by_trial)
    }

    /// 指定した Trial ID 群に紐づく StepRow を取得する（trial_id, position 順）
    ///
    /// `trial_ids` が空の場合は steps テーブルへのクエリを発行しない。
    async fn fetch_step_rows(&self, trial_ids: &[Uuid]) -> Result<Vec<StepRow>, RepositoryError> {
        if trial_ids.is_empty() {
            return Ok(Vec::new());
        }

        self.executor
            .fetch_all(
                sqlx::query_as::<_, StepRow>(
                    "SELECT * FROM steps WHERE trial_id = ANY($1) ORDER BY trial_id, position",
                )
                .bind(trial_ids),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "step"))
    }

    /// 指定した Step ID 群に紐づく Parameter を step_id ごとにまとめて取得する
    ///
    /// `step_ids` が空の場合は parameters テーブルへのクエリを発行しない。
    async fn fetch_parameters_by_step_ids(
        &self,
        step_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<Parameter>>, RepositoryError> {
        if step_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let parameter_rows = self
            .executor
            .fetch_all(
                sqlx::query_as::<_, ParameterRow>(
                    // Parameter には順序を表すカラムがないため、登録順（created_at）で
                    // 決定的に整列する。同一トランザクションで投入され created_at が
                    // 同値になる場合に備えて id を tie-break に用いる。
                    "SELECT * FROM parameters WHERE step_id = ANY($1) ORDER BY step_id, created_at, id",
                )
                .bind(step_ids),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "parameter"))?;

        let mut parameters_by_step: HashMap<Uuid, Vec<Parameter>> = HashMap::new();
        for row in parameter_rows {
            parameters_by_step
                .entry(row.step_id)
                .or_default()
                .push(row.into());
        }

        Ok(parameters_by_step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::parameter::ParameterContent;
    use crate::domain::models::step::Step;
    use crate::domain::models::trial::TrialStatus;
    use crate::domain::models::user::UserId;
    use crate::repository::test_support::{insert_project_owned_by, test_owner};
    use sqlx::PgPool;

    async fn insert_test_project(pool: &PgPool, id: Uuid) {
        insert_project_owned_by(pool, id, &test_owner()).await;
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_returns_none_when_not_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool));

        let result = repo
            .find_by_id(&TrialId::new(), &test_owner(), TrialScope::Parameter)
            .await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_and_find_by_id_roundtrip(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(
            project_id.clone(),
            Some("焼成温度検証".to_string()),
            Some("メモ".to_string()),
        );
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);

        let result = repo.save(&trial, TrialScope::Parameter).await;
        assert!(result.is_ok());

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.id(), trial.id());
        assert_eq!(found.project_id(), &project_id);
        assert_eq!(found.name(), Some("焼成温度検証"));
        assert_eq!(found.memo(), Some("メモ"));
        assert_eq!(found.status(), &TrialStatus::InProgress);
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].name(), "こね");
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(
            found.steps()[0].parameters()[0].content(),
            &ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            }
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_updates_existing_trial(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("更新前".to_string()), None);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        trial.set_name(Some("更新後".to_string()));
        trial.complete(None);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.name(), Some("更新後"));
        assert_eq!(found.status(), &TrialStatus::Completed);
        // DB は マイクロ秒精度のため、ナノ秒まで含む厳密一致ではなくマイクロ秒単位で比較する
        assert_eq!(
            found
                .completed_at()
                .map(|d| d.into_fixed_offset().timestamp_micros()),
            trial
                .completed_at()
                .map(|d| d.into_fixed_offset().timestamp_micros())
        );
        assert!(found.completed_at().is_some());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_by_project_returns_all_trials_for_project(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;
        let other_project_id = ProjectId::new();
        insert_test_project(&pool, other_project_id.0).await;

        let trial1 = Trial::new(project_id.clone(), Some("試行1".to_string()), None);
        let trial2 = Trial::new(project_id.clone(), Some("試行2".to_string()), None);
        let other_trial = Trial::new(other_project_id, Some("別プロジェクト".to_string()), None);

        repo.save(&trial1, TrialScope::Parameter).await.unwrap();
        repo.save(&trial2, TrialScope::Parameter).await.unwrap();
        repo.save(&other_trial, TrialScope::Parameter)
            .await
            .unwrap();

        let result = repo
            .find_all_by_project(&project_id, &test_owner(), TrialScope::Parameter)
            .await;
        assert!(result.is_ok());
        let trials = result.unwrap();
        assert_eq!(trials.len(), 2);
        assert!(trials.iter().all(|t| t.project_id() == &project_id));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_removes_steps_not_in_aggregate(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps().len(), 1);

        trial.steps_mut().retain(|s| s.id() != &step_id);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found_after = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert!(found_after.steps().is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_removes_parameters_not_in_aggregate(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let parameter = Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        step.add_parameter(parameter);
        let step_id = step.id().clone();
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps()[0].parameters().len(), 1);

        let step_mut = trial
            .steps_mut()
            .iter_mut()
            .find(|s| s.id() == &step_id)
            .unwrap();
        step_mut.remove_parameter(&parameter_id);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found_after = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert!(found_after.steps()[0].parameters().is_empty());
    }

    /// Trial+Step+Parameter を Parameter scope で投入したうえで `Trial` で find すると
    /// steps テーブル・parameters テーブルへのアクセスが発生せず、
    /// 返される Trial の steps が常に空になることを確認する
    /// （空になっている＝取得していないことの間接的な証跡）。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_with_trial_only_scope_does_not_fetch_steps(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("焼成温度検証".to_string()), None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(found.name(), Some("焼成温度検証"));
        assert!(found.steps().is_empty());
    }

    /// `Step` で find すると Step は取得されるが、既存の Parameter があっても
    /// 各 Step の parameters は空で返ることを確認する（Parameter を取得していない証跡）。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_with_with_steps_scope_fetches_steps_without_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].name(), "こね");
        assert!(found.steps()[0].parameters().is_empty());
    }

    /// find_all_by_project も Trial では steps を取得しない
    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_by_project_with_trial_only_scope_does_not_fetch_steps(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id.clone(), None, None);
        trial.add_step(Step::new(trial.id().clone(), "こね".to_string(), 0, None));
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        let trials = repo
            .find_all_by_project(&project_id, &test_owner(), TrialScope::Trial)
            .await
            .unwrap();

        assert_eq!(trials.len(), 1);
        assert!(trials[0].steps().is_empty());
    }

    /// `test_save_removes_steps_not_in_aggregate` と対になる非破壊ケース。
    /// `Trial` で取得した（steps が空の）Trial の name だけ変更して `Trial` で
    /// save しても、既存の Step/Parameter が削除されないことを確認する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_trial_only_scope_preserves_existing_steps_and_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("更新前".to_string()), None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        // update_trial ユースケース同様、Trial で find した（steps が空の）Trial を編集する
        let mut trial_only_view = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
            .await
            .unwrap()
            .unwrap();
        assert!(trial_only_view.steps().is_empty());
        trial_only_view.set_name(Some("更新後".to_string()));

        repo.save(&trial_only_view, TrialScope::Trial)
            .await
            .unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.name(), Some("更新後"));
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].parameters().len(), 1);
    }

    /// `Step` で取得した（parameters が空の）Trial の Step 名だけ変更して
    /// `Step` で save しても、既存の Parameter が削除されないことを確認する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_with_steps_scope_preserves_existing_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step.add_parameter(Parameter::new(
            step_id.clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        // update_step ユースケース同様、Step で find した（parameters が空の）Trial を編集する
        let mut with_steps_view = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
            .await
            .unwrap()
            .unwrap();
        assert!(with_steps_view.steps()[0].parameters().is_empty());
        with_steps_view
            .steps_mut()
            .iter_mut()
            .find(|s| s.id() == &step_id)
            .unwrap()
            .set_name("発酵".to_string());

        repo.save(&with_steps_view, TrialScope::Step).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps()[0].name(), "発酵");
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(
            found.steps()[0].parameters()[0].content(),
            &ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            }
        );
    }

    /// 未保存の Trial を `Step` で save すると Step は INSERT されるが
    /// Parameter は INSERT されないことを確認する。
    ///
    /// モック側の `test_save_with_with_steps_scope_does_not_insert_parameters_for_new_trial`
    /// と対になるケース。既存行の更新パスだけでなく新規挿入パスでも
    /// 「scope が満たさないレイヤーへ INSERT を発行しない」ことを保証する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_with_steps_scope_does_not_insert_parameters_for_new_trial(
        pool: PgPool,
    ) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step.add_parameter(Parameter::new(
            step_id.clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);

        repo.save(&trial, TrialScope::Step).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].id(), &step_id);
        assert!(found.steps()[0].parameters().is_empty());

        // parameters テーブルへ INSERT が飛んでいないことを直接確認する
        let parameter_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM parameters")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(parameter_count, 0);
    }

    /// `test_save_removes_steps_not_in_aggregate` の `Step` 版。
    /// aggregate から取り除いた Step は `Step` でも Step 本体と、
    /// 外部キーの ON DELETE CASCADE によりその Parameter ごと削除される。
    /// 残した Step の Parameter は scope 外のため保持される。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_with_steps_scope_removes_steps_not_in_aggregate(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);

        let mut kept_step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let kept_step_id = kept_step.id().clone();
        kept_step.add_parameter(Parameter::new(
            kept_step_id.clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(kept_step);

        let mut removed_step = Step::new(trial.id().clone(), "発酵".to_string(), 1, None);
        let removed_step_id = removed_step.id().clone();
        let removed_parameter = Parameter::new(
            removed_step_id.clone(),
            ParameterContent::Text {
                value: "室温で60分".to_string(),
            },
        );
        let removed_parameter_id = removed_parameter.id().clone();
        removed_step.add_parameter(removed_parameter);
        trial.add_step(removed_step);

        repo.save(&trial, TrialScope::Parameter).await.unwrap();

        // delete_step ユースケース同様、Step で find した（parameters が空の）Trial から Step を取り除く
        let mut with_steps_view = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(with_steps_view.steps().len(), 2);
        assert!(with_steps_view
            .steps()
            .iter()
            .all(|s| s.parameters().is_empty()));
        with_steps_view
            .steps_mut()
            .retain(|s| s.id() != &removed_step_id);

        repo.save(&with_steps_view, TrialScope::Step).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].id(), &kept_step_id);
        // 残した Step の Parameter は scope 外のため削除されない
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(
            found.steps()[0].parameters()[0].content(),
            &ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            }
        );

        // 取り除いた Step の Parameter が cascade で削除されていることを直接確認する
        let removed_parameter_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM parameters WHERE id = $1")
                .bind(removed_parameter_id.0)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(removed_parameter_count, 0);
    }

    /// テーブルを別名に退避し、そのテーブルへのアクセスを必ず失敗させる
    ///
    /// 「触れていない」ことを結果の空・不変ではなく、アクセスしたら SQL エラーになる
    /// ことで直接証明するために使う。
    async fn hide_table(pool: &PgPool, table: &str) {
        sqlx::query(&format!("ALTER TABLE {table} RENAME TO {table}_hidden"))
            .execute(pool)
            .await
            .expect("Failed to hide table");
    }

    async fn restore_table(pool: &PgPool, table: &str) {
        sqlx::query(&format!("ALTER TABLE {table}_hidden RENAME TO {table}"))
            .execute(pool)
            .await
            .expect("Failed to restore table");
    }

    /// Trial+Step+Parameter を持つ Trial を `Parameter` で保存して返す
    async fn seed_full_trial(repo: &PgTrialRepository, pool: &PgPool) -> Trial {
        let project_id = ProjectId::new();
        insert_test_project(pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("更新前".to_string()), None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial, TrialScope::Parameter).await.unwrap();
        trial
    }

    /// `Step` の find / save は parameters テーブルにアクセスしないことを、
    /// テーブルを退避しても成功することで直接証明する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_step_scope_find_and_save_do_not_access_parameters_table(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        hide_table(&pool, "parameters").await;

        let mut view = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
            .await
            .expect("Step の find は parameters テーブルにアクセスしてはならない")
            .unwrap();
        view.steps_mut()
            .iter_mut()
            .find(|s| s.id() == &step_id)
            .unwrap()
            .set_name("発酵".to_string());
        repo.save(&view, TrialScope::Step)
            .await
            .expect("Step の save は parameters テーブルにアクセスしてはならない");

        let listed = repo
            .find_all_by_project(trial.project_id(), &test_owner(), TrialScope::Step)
            .await
            .expect("Step の find_all_by_project は parameters テーブルにアクセスしてはならない");
        assert_eq!(listed[0].steps()[0].name(), "発酵");

        restore_table(&pool, "parameters").await;
        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps()[0].parameters().len(), 1);
    }

    /// `Trial` の find / save は steps / parameters テーブルにアクセスしないことを、
    /// テーブルを退避しても成功することで直接証明する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_trial_scope_find_and_save_do_not_access_steps_or_parameters_tables(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        hide_table(&pool, "steps").await;
        hide_table(&pool, "parameters").await;

        let mut view = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
            .await
            .expect("Trial の find は steps / parameters テーブルにアクセスしてはならない")
            .unwrap();
        view.set_name(Some("更新後".to_string()));
        repo.save(&view, TrialScope::Trial)
            .await
            .expect("Trial の save は steps / parameters テーブルにアクセスしてはならない");

        let listed = repo
            .find_all_by_project(trial.project_id(), &test_owner(), TrialScope::Trial)
            .await
            .expect("Trial の find_all_by_project は steps / parameters テーブルにアクセスしてはならない");
        assert_eq!(listed[0].name(), Some("更新後"));

        restore_table(&pool, "steps").await;
        restore_table(&pool, "parameters").await;
        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].parameters().len(), 1);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_hides_trials_of_projects_owned_by_another_user(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let other_owner = UserId::new();
        let project_id = ProjectId::new();
        insert_project_owned_by(&pool, project_id.0, &other_owner).await;
        let trial = Trial::new(project_id.clone(), None, None);
        repo.save(&trial, TrialScope::Trial).await.unwrap();

        let by_owner = repo
            .find_by_id(trial.id(), &other_owner, TrialScope::Trial)
            .await
            .unwrap();
        let by_other = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
            .await
            .unwrap();
        let list_by_owner = repo
            .find_all_by_project(&project_id, &other_owner, TrialScope::Trial)
            .await
            .unwrap();
        let list_by_other = repo
            .find_all_by_project(&project_id, &test_owner(), TrialScope::Trial)
            .await
            .unwrap();

        assert!(by_owner.is_some());
        assert!(by_other.is_none());
        assert_eq!(list_by_owner.len(), 1);
        assert!(list_by_other.is_empty());
    }
}
