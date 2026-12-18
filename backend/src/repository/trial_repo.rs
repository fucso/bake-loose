//! PgTrialRepository 実装

use std::collections::HashMap;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::models::parameter::{Parameter, ParameterId};
use crate::domain::models::project::ProjectId;
use crate::domain::models::step::{Step, StepId};
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_change::TrialChange;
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
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError> {
        let query = sqlx::query_as::<_, TrialRow>("SELECT * FROM trials WHERE id = $1").bind(id.0);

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
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError> {
        // created_at が同時刻になり得るため id もキーに加えて順序を決定的にする
        let query = sqlx::query_as::<_, TrialRow>(
            "SELECT * FROM trials WHERE project_id = $1 ORDER BY created_at, id",
        )
        .bind(project_id.0);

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

    async fn save(&self, trial: &Trial) -> Result<(), RepositoryError> {
        // 削除を先に処理する。追加と削除が混在しても、最終状態で有効な集約なら
        // 一意制約（steps の trial_id, position）に途中で違反しない
        let removals = trial.changes().iter().filter(|c| c.is_removal());
        let others = trial.changes().iter().filter(|c| !c.is_removal());
        for change in removals.chain(others) {
            match change {
                TrialChange::TrialAdded => self.insert_trial(trial).await?,
                TrialChange::TrialUpdated => self.update_trial(trial).await?,
                TrialChange::StepAdded(step_id) => {
                    let step = Self::step_of(trial, step_id)?;
                    self.insert_step(trial.id(), step).await?;
                    for parameter in step.parameters() {
                        self.insert_parameter(step_id, parameter).await?;
                    }
                }
                TrialChange::StepUpdated(step_id) => {
                    self.update_step(trial.id(), Self::step_of(trial, step_id)?)
                        .await?
                }
                TrialChange::StepRemoved(step_id) => {
                    // 配下の Parameter は ON DELETE CASCADE で消える
                    self.expect_one_row(
                        sqlx::query("DELETE FROM steps WHERE id = $1 AND trial_id = $2")
                            .bind(step_id.0)
                            .bind(trial.id().0),
                        "step",
                        step_id.0,
                    )
                    .await?
                }
                TrialChange::ParameterAdded {
                    step_id,
                    parameter_id,
                } => {
                    let parameter = Self::parameter_of(trial, step_id, parameter_id)?;
                    self.insert_parameter(step_id, parameter).await?
                }
                TrialChange::ParameterUpdated {
                    step_id,
                    parameter_id,
                } => {
                    let parameter = Self::parameter_of(trial, step_id, parameter_id)?;
                    self.expect_one_row(
                        sqlx::query(
                            "UPDATE parameters SET content = $1, updated_at = NOW() WHERE id = $2 AND step_id = $3",
                        )
                        .bind(sqlx::types::Json(parameter.content().clone()))
                        .bind(parameter_id.0)
                        .bind(step_id.0),
                        "parameter",
                        parameter_id.0,
                    )
                    .await?
                }
                TrialChange::ParameterRemoved {
                    step_id,
                    parameter_id,
                } => {
                    self.expect_one_row(
                        sqlx::query("DELETE FROM parameters WHERE id = $1 AND step_id = $2")
                            .bind(parameter_id.0)
                            .bind(step_id.0),
                        "parameter",
                        parameter_id.0,
                    )
                    .await?
                }
            }
        }

        Ok(())
    }
}

impl PgTrialRepository {
    fn step_of<'a>(trial: &'a Trial, step_id: &StepId) -> Result<&'a Step, RepositoryError> {
        trial
            .step(step_id)
            .ok_or_else(|| RepositoryError::Internal {
                message: format!("change refers to step {} not in the aggregate", step_id.0),
            })
    }

    fn parameter_of<'a>(
        trial: &'a Trial,
        step_id: &StepId,
        parameter_id: &ParameterId,
    ) -> Result<&'a Parameter, RepositoryError> {
        Self::step_of(trial, step_id)?
            .parameter(parameter_id)
            .ok_or_else(|| RepositoryError::Internal {
                message: format!(
                    "change refers to parameter {} not in the aggregate",
                    parameter_id.0
                ),
            })
    }

    /// UPDATE / DELETE の対象がちょうど 1 行であることを確認する
    ///
    /// 対象が存在しない場合（別リクエストが先に削除したなど）は黙って成功させず `NotFound` を返す。
    async fn expect_one_row(
        &self,
        query: sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments>,
        entity: &str,
        id: Uuid,
    ) -> Result<(), RepositoryError> {
        let result = self
            .executor
            .execute(query)
            .await
            .map_err(|e| map_sqlx_error(e, entity))?;
        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound {
                entity: entity.to_string(),
                id: id.to_string(),
            });
        }
        Ok(())
    }

    async fn insert_trial(&self, trial: &Trial) -> Result<(), RepositoryError> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO trials (id, project_id, name, memo, status, completed_at, created_at, updated_at)
                    VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())
                    "#,
                )
                .bind(trial.id().0)
                .bind(trial.project_id().0)
                .bind(trial.name())
                .bind(trial.memo())
                .bind(TrialRow::status_column(trial.status()))
                .bind(trial.completed_at().copied().map(|d| d.into_fixed_offset())),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "trial"))?;
        Ok(())
    }

    async fn update_trial(&self, trial: &Trial) -> Result<(), RepositoryError> {
        self.expect_one_row(
            sqlx::query(
                r#"
                UPDATE trials
                SET name = $1, memo = $2, status = $3, completed_at = $4, updated_at = NOW()
                WHERE id = $5
                "#,
            )
            .bind(trial.name())
            .bind(trial.memo())
            .bind(TrialRow::status_column(trial.status()))
            .bind(trial.completed_at().copied().map(|d| d.into_fixed_offset()))
            .bind(trial.id().0),
            "trial",
            trial.id().0,
        )
        .await
    }

    async fn insert_step(&self, trial_id: &TrialId, step: &Step) -> Result<(), RepositoryError> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO steps (id, trial_id, name, position, started_at, completed_at, created_at, updated_at)
                    VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())
                    "#,
                )
                .bind(step.id().0)
                .bind(trial_id.0)
                .bind(step.name())
                .bind(step.position())
                .bind(step.started_at().copied().map(|d| d.into_fixed_offset()))
                .bind(step.completed_at().copied().map(|d| d.into_fixed_offset())),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "step"))?;
        Ok(())
    }

    async fn update_step(&self, trial_id: &TrialId, step: &Step) -> Result<(), RepositoryError> {
        self.expect_one_row(
            sqlx::query(
                r#"
                UPDATE steps
                SET name = $1, position = $2, started_at = $3, completed_at = $4, updated_at = NOW()
                WHERE id = $5 AND trial_id = $6
                "#,
            )
            .bind(step.name())
            .bind(step.position())
            .bind(step.started_at().copied().map(|d| d.into_fixed_offset()))
            .bind(step.completed_at().copied().map(|d| d.into_fixed_offset()))
            .bind(step.id().0)
            .bind(trial_id.0),
            "step",
            step.id().0,
        )
        .await
    }

    async fn insert_parameter(
        &self,
        step_id: &StepId,
        parameter: &Parameter,
    ) -> Result<(), RepositoryError> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO parameters (id, step_id, content, created_at, updated_at)
                    VALUES ($1, $2, $3, NOW(), NOW())
                    "#,
                )
                .bind(parameter.id().0)
                .bind(step_id.0)
                .bind(sqlx::types::Json(parameter.content().clone())),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "parameter"))?;
        Ok(())
    }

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
    use sqlx::PgPool;

    /// テスト用の Project 行を投入する（Trial の外部キー制約を満たすため）
    ///
    /// name は一意制約があるため、id を含めて衝突を避ける
    async fn insert_test_project(pool: &PgPool, id: Uuid) {
        sqlx::query(
            r#"
            INSERT INTO projects (id, name, created_at, updated_at)
            VALUES ($1, $2, NOW(), NOW())
            "#,
        )
        .bind(id)
        .bind(format!("テスト用プロジェクト-{id}"))
        .execute(pool)
        .await
        .expect("Failed to insert test project");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_returns_none_when_not_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool));

        let result = repo
            .find_by_id(&TrialId::new(), TrialScope::Parameter)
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

        let result = repo.save(&trial).await;
        assert!(result.is_ok());

        let found = repo
            .find_by_id(trial.id(), TrialScope::Parameter)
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

        let trial = Trial::new(project_id, Some("更新前".to_string()), None);
        repo.save(&trial).await.unwrap();

        let mut trial = repo
            .find_by_id(trial.id(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        trial.set_name(Some("更新後".to_string()));
        trial.complete(None);
        repo.save(&trial).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), TrialScope::Parameter)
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

        repo.save(&trial1).await.unwrap();
        repo.save(&trial2).await.unwrap();
        repo.save(&other_trial).await.unwrap();

        let result = repo
            .find_all_by_project(&project_id, TrialScope::Parameter)
            .await;
        assert!(result.is_ok());
        let trials = result.unwrap();
        assert_eq!(trials.len(), 2);
        assert!(trials.iter().all(|t| t.project_id() == &project_id));
    }

    /// DB から取得した Trial を、`find` の scope で再取得して返す
    async fn reload(repo: &PgTrialRepository, trial: &Trial, scope: TrialScope) -> Trial {
        repo.find_by_id(trial.id(), scope).await.unwrap().unwrap()
    }

    fn text(value: &str) -> ParameterContent {
        ParameterContent::Text {
            value: value.to_string(),
        }
    }

    async fn count(pool: &PgPool, table: &str) -> i64 {
        sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_removes_only_explicitly_removed_step(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut kept = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let kept_id = kept.id().clone();
        kept.add_parameter(Parameter::new(kept_id.clone(), text("打ち粉を追加")));
        trial.add_step(kept);
        let mut removed = Step::new(trial.id().clone(), "発酵".to_string(), 1, None);
        let removed_id = removed.id().clone();
        removed.add_parameter(Parameter::new(removed_id.clone(), text("室温で60分")));
        trial.add_step(removed);
        repo.save(&trial).await.unwrap();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        view.remove_step(&removed_id).unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].id(), &kept_id);
        assert_eq!(found.steps()[0].parameters().len(), 1);
        // 削除した Step の Parameter は ON DELETE CASCADE で消える
        assert_eq!(count(&pool, "parameters").await, 1);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_removes_only_explicitly_removed_parameter(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        let removed = Parameter::new(step_id.clone(), text("消す"));
        let removed_id = removed.id().clone();
        step.add_parameter(removed);
        let kept = Parameter::new(step_id.clone(), text("残す"));
        let kept_id = kept.id().clone();
        step.add_parameter(kept);
        trial.add_step(step);
        repo.save(&trial).await.unwrap();

        let mut view = reload(&repo, &trial, TrialScope::Parameter).await;
        view.remove_parameter(&step_id, &removed_id).unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(found.steps()[0].parameters()[0].id(), &kept_id);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_adds_and_updates_parameters_of_existing_step(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();
        let existing_id = trial.steps()[0].parameters()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Parameter).await;
        view.set_parameter_content(&step_id, &existing_id, text("更新後"))
            .unwrap();
        view.add_parameter(&step_id, Parameter::new(step_id.clone(), text("追加")))
            .unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        let contents: Vec<_> = found.steps()[0]
            .parameters()
            .iter()
            .map(|p| p.content().clone())
            .collect();
        assert_eq!(contents, vec![text("更新後"), text("追加")]);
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
        repo.save(&trial).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), TrialScope::Trial)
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
        repo.save(&trial).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), TrialScope::Step)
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
        repo.save(&trial).await.unwrap();

        let trials = repo
            .find_all_by_project(&project_id, TrialScope::Trial)
            .await
            .unwrap();

        assert_eq!(trials.len(), 1);
        assert!(trials[0].steps().is_empty());
    }

    /// `TrialOnly` 相当（Trial）で find し、name を変更して save しても、
    /// 読み込んでいない既存の Step / Parameter が残ることを確認する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_trial_only_found_trial_preserves_steps(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        let mut view = reload(&repo, &trial, TrialScope::Trial).await;
        assert!(view.steps().is_empty());
        view.set_name(Some("更新後".to_string()));
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.name(), Some("更新後"));
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].parameters().len(), 1);
    }

    /// `Step` で find し、Step を更新して save しても、既存の Parameter が残ることを確認する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_steps_found_trial_preserves_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        assert!(view.steps()[0].parameters().is_empty());
        view.set_step_name(&step_id, "発酵".to_string()).unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps()[0].name(), "発酵");
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(
            found.steps()[0].parameters()[0].content(),
            &text("打ち粉を追加")
        );
    }

    /// 変更履歴が空なら書き込みを発行しない。
    ///
    /// 行を消した後でも成功する（書き込みを発行すると UPDATE の対象がなく失敗する）ことで証明する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_without_changes_issues_no_writes(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        let view = reload(&repo, &trial, TrialScope::Parameter).await;
        assert!(view.changes().is_empty());
        sqlx::query("DELETE FROM trials WHERE id = $1")
            .bind(trial.id().0)
            .execute(&pool)
            .await
            .unwrap();

        repo.save(&view).await.unwrap();

        assert_eq!(count(&pool, "trials").await, 0);
    }

    /// find の後に別経路で追加された Step が、save で消えない。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_does_not_remove_step_added_by_other_request(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        let mut view = reload(&repo, &trial, TrialScope::Parameter).await;
        // find の後に、別リクエストが Step を追加して commit した状況を再現する
        let other_step_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO steps (id, trial_id, name, position, created_at, updated_at) VALUES ($1, $2, $3, 1, NOW(), NOW())",
        )
        .bind(other_step_id)
        .bind(trial.id().0)
        .bind("別リクエストの工程")
        .execute(&pool)
        .await
        .unwrap();

        view.set_name(Some("更新後".to_string()));
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.name(), Some("更新後"));
        let ids: Vec<_> = found.steps().iter().map(|s| s.id().clone()).collect();
        assert!(ids.iter().any(|id| id.0 == other_step_id));
        assert_eq!(found.steps().len(), 2);
    }

    /// 更新対象の Step が DB にない場合はエラーになる。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_error_when_updated_step_not_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        view.set_step_name(&step_id, "発酵".to_string()).unwrap();
        sqlx::query("DELETE FROM steps WHERE id = $1")
            .bind(step_id.0)
            .execute(&pool)
            .await
            .unwrap();

        let result = repo.save(&view).await;

        assert!(matches!(
            result,
            Err(RepositoryError::NotFound { entity, .. }) if entity == "step"
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_error_when_removed_parameter_not_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();
        let parameter_id = trial.steps()[0].parameters()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Parameter).await;
        view.remove_parameter(&step_id, &parameter_id).unwrap();
        sqlx::query("DELETE FROM parameters WHERE id = $1")
            .bind(parameter_id.0)
            .execute(&pool)
            .await
            .unwrap();

        let result = repo.save(&view).await;

        assert!(matches!(
            result,
            Err(RepositoryError::NotFound { entity, .. }) if entity == "parameter"
        ));
    }

    /// 追加と削除が混在し、最終状態では position が重複しない集約を保存できる
    /// （削除を先に処理するため、一意制約に途中で違反しない）。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_replaces_step_at_same_position(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let old_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        let new_step = Step::new(trial.id().clone(), "置き換え".to_string(), 0, None);
        let new_id = new_step.id().clone();
        view.add_step(new_step);
        view.remove_step(&old_id).unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].id(), &new_id);
    }

    /// 追加した Parameter は、渡した Step の下に保存される。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_writes_parameter_under_the_step_it_was_added_to(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        view.add_parameter(
            &step_id,
            Parameter::new(StepId::new(), text("別の step_id")),
        )
        .unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps()[0].parameters().len(), 2);
    }

    /// 追加が ID の重複で失敗した場合は `map_sqlx_error` の変換（Conflict）に従う。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_conflict_when_trial_id_already_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        let result = repo.save(&trial).await;

        assert!(matches!(result, Err(RepositoryError::Conflict { .. })));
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
        repo.save(&trial).await.unwrap();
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
            .find_by_id(trial.id(), TrialScope::Step)
            .await
            .expect("Step の find は parameters テーブルにアクセスしてはならない")
            .unwrap();
        view.set_step_name(&step_id, "発酵".to_string()).unwrap();
        repo.save(&view)
            .await
            .expect("Step の save は parameters テーブルにアクセスしてはならない");

        let listed = repo
            .find_all_by_project(trial.project_id(), TrialScope::Step)
            .await
            .expect("Step の find_all_by_project は parameters テーブルにアクセスしてはならない");
        assert_eq!(listed[0].steps()[0].name(), "発酵");

        restore_table(&pool, "parameters").await;
        let found = repo
            .find_by_id(trial.id(), TrialScope::Parameter)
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
            .find_by_id(trial.id(), TrialScope::Trial)
            .await
            .expect("Trial の find は steps / parameters テーブルにアクセスしてはならない")
            .unwrap();
        view.set_name(Some("更新後".to_string()));
        repo.save(&view)
            .await
            .expect("Trial の save は steps / parameters テーブルにアクセスしてはならない");

        let listed = repo
            .find_all_by_project(trial.project_id(), TrialScope::Trial)
            .await
            .expect("Trial の find_all_by_project は steps / parameters テーブルにアクセスしてはならない");
        assert_eq!(listed[0].name(), Some("更新後"));

        restore_table(&pool, "steps").await;
        restore_table(&pool, "parameters").await;
        let found = repo
            .find_by_id(trial.id(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].parameters().len(), 1);
    }
}
