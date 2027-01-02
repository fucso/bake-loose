use std::collections::HashMap;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::models::parameter::{Parameter, ParameterId};
use crate::domain::models::project::ProjectId;
use crate::domain::models::step::{Step, StepId};
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_change::TrialChange;
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::{ParameterRow, StepRow, TrialRow};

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

    async fn find_for_sharing(&self, id: &TrialId) -> Result<Option<Trial>, RepositoryError> {
        let query = sqlx::query_as::<_, TrialRow>("SELECT * FROM trials WHERE id = $1").bind(id.0);

        self.executor
            .fetch_optional(query)
            .await
            .map_err(|e| map_sqlx_error(e, "trial"))?
            .map(|row| row.into_domain(Vec::new()))
            .transpose()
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

    async fn save(&self, trial: &Trial) -> Result<(), RepositoryError> {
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

    /// 対象が 0 行（別リクエストが先に削除したなど）のとき、黙って成功させず `NotFound` を返す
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

    /// Step・Parameter をそれぞれ一括取得して Rust 側で組み立て、N+1 クエリを避ける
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
                    // 順序カラムがないため created_at 順。同一トランザクションで
                    // created_at が同値になり得るので id を tie-break に使う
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
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);

        let result = repo.save(&trial).await;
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

        let trial = Trial::new(project_id, Some("更新前".to_string()), None);
        repo.save(&trial).await.unwrap();

        let mut trial = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        trial.set_name(Some("更新後".to_string()));
        trial.complete(None);
        repo.save(&trial).await.unwrap();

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

        repo.save(&trial1).await.unwrap();
        repo.save(&trial2).await.unwrap();
        repo.save(&other_trial).await.unwrap();

        let result = repo
            .find_all_by_project(&project_id, &test_owner(), TrialScope::Parameter)
            .await;
        assert!(result.is_ok());
        let trials = result.unwrap();
        assert_eq!(trials.len(), 2);
        assert!(trials.iter().all(|t| t.project_id() == &project_id));
    }

    async fn reload(repo: &PgTrialRepository, trial: &Trial, scope: TrialScope) -> Trial {
        repo.find_by_id(trial.id(), &test_owner(), scope)
            .await
            .unwrap()
            .unwrap()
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
        kept = kept.with_parameter(Parameter::new(kept_id.clone(), text("打ち粉を追加")));
        trial.add_step(kept);
        let mut removed = Step::new(trial.id().clone(), "発酵".to_string(), 1, None);
        let removed_id = removed.id().clone();
        removed = removed.with_parameter(Parameter::new(removed_id.clone(), text("室温で60分")));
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
        step = step.with_parameter(removed);
        let kept = Parameter::new(step_id.clone(), text("残す"));
        let kept_id = kept.id().clone();
        step = step.with_parameter(kept);
        trial.add_step(step);
        repo.save(&trial).await.unwrap();

        let mut view = reload(&repo, &trial, TrialScope::Parameter).await;
        view.update_step(&step_id, |s| s.remove_parameter(&removed_id))
            .unwrap();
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
        view.update_step(&step_id, |s| {
            s.update_parameter(&existing_id, text("更新後"))
        })
        .unwrap();
        view.update_step(&step_id, |s| {
            Ok(s.add_parameter(Parameter::new(step_id.clone(), text("追加"))))
        })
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

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_with_trial_only_scope_does_not_fetch_steps(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("焼成温度検証".to_string()), None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(found.name(), Some("焼成温度検証"));
        assert!(found.steps().is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_with_with_steps_scope_fetches_steps_without_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial).await.unwrap();

        let found = repo
            .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(found.steps().len(), 1);
        assert_eq!(found.steps()[0].name(), "こね");
        assert!(found.steps()[0].parameters().is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_by_project_with_trial_only_scope_does_not_fetch_steps(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));

        let project_id = ProjectId::new();
        insert_test_project(&pool, project_id.0).await;

        let mut trial = Trial::new(project_id.clone(), None, None);
        trial.add_step(Step::new(trial.id().clone(), "こね".to_string(), 0, None));
        repo.save(&trial).await.unwrap();

        let trials = repo
            .find_all_by_project(&project_id, &test_owner(), TrialScope::Trial)
            .await
            .unwrap();

        assert_eq!(trials.len(), 1);
        assert!(trials[0].steps().is_empty());
    }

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

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_with_steps_found_trial_preserves_parameters(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        assert!(view.steps()[0].parameters().is_empty());
        view.update_step(&step_id, |s| Ok(s.set_name("発酵".to_string())))
            .unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps()[0].name(), "発酵");
        assert_eq!(found.steps()[0].parameters().len(), 1);
        assert_eq!(
            found.steps()[0].parameters()[0].content(),
            &text("打ち粉を追加")
        );
    }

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

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_error_when_updated_step_not_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        view.update_step(&step_id, |s| Ok(s.set_name("発酵".to_string())))
            .unwrap();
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
        view.update_step(&step_id, |s| s.remove_parameter(&parameter_id))
            .unwrap();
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

    /// 削除を先に処理するため、同じ position の Step の入れ替えが一意制約に途中で違反しない。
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

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_writes_parameter_under_the_step_it_was_added_to(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;
        let step_id = trial.steps()[0].id().clone();

        let mut view = reload(&repo, &trial, TrialScope::Step).await;
        view.update_step(&step_id, |s| {
            Ok(s.add_parameter(Parameter::new(StepId::new(), text("別の step_id"))))
        })
        .unwrap();
        repo.save(&view).await.unwrap();

        let found = reload(&repo, &trial, TrialScope::Parameter).await;
        assert_eq!(found.steps()[0].parameters().len(), 2);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_conflict_when_trial_id_already_exists(pool: PgPool) {
        let repo = PgTrialRepository::new(PgExecutor::from_pool(pool.clone()));
        let trial = seed_full_trial(&repo, &pool).await;

        let result = repo.save(&trial).await;

        assert!(matches!(result, Err(RepositoryError::Conflict { .. })));
    }

    /// テーブルを退避してアクセスを SQL エラーにし、「触れていない」ことを直接証明する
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

    async fn seed_full_trial(repo: &PgTrialRepository, pool: &PgPool) -> Trial {
        let project_id = ProjectId::new();
        insert_test_project(pool, project_id.0).await;

        let mut trial = Trial::new(project_id, Some("更新前".to_string()), None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        repo.save(&trial).await.unwrap();
        trial
    }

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
        view.update_step(&step_id, |s| Ok(s.set_name("発酵".to_string())))
            .unwrap();
        repo.save(&view)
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
        repo.save(&view)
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
        repo.save(&trial).await.unwrap();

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
