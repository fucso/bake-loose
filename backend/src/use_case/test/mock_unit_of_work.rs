//! テスト用 MockUnitOfWork
//!
//! ユースケースのテストで使用する共通モック。

use std::sync::{Arc, Mutex as StdMutex};
use tokio::sync::Mutex;

use uuid::Uuid;

use crate::domain::models::parameter::{Parameter, ParameterId};
use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::step::{Step, StepId};
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_change::TrialChange;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{ProjectSort, ProjectSortColumn, RepositoryError, SortDirection, UnitOfWork};

/// find が返す Trial から、scope が含まないレイヤーを取り除く
///
/// `PgTrialRepository` は scope が満たさないレイヤーを SELECT しないのに対し、
/// モックは常にメモリ上の完全な Trial を扱うため、同じ観測結果になるよう明示的に取り除く。
/// 取得した Trial の変更履歴は空である。
fn truncate_to_scope(trial: Trial, scope: TrialScope) -> Trial {
    let steps = match scope {
        TrialScope::Trial => Vec::new(),
        TrialScope::Step => trial
            .steps()
            .iter()
            .map(|step| with_parameters(step, Vec::new()))
            .collect(),
        TrialScope::Parameter => trial.steps().to_vec(),
    };
    restore(&trial, steps)
}

/// `trial` の本体と `steps` から、変更履歴が空の Trial を復元する
fn restore(trial: &Trial, steps: Vec<Step>) -> Trial {
    Trial::from_raw(
        trial.id().clone(),
        trial.project_id().clone(),
        trial.name().map(str::to_string),
        trial.memo().map(str::to_string),
        *trial.status(),
        trial.completed_at().copied(),
        steps,
    )
}

fn with_parameters(step: &Step, parameters: Vec<Parameter>) -> Step {
    Step::from_raw(
        step.id().clone(),
        step.trial_id().clone(),
        step.name().to_string(),
        step.position(),
        step.started_at().copied(),
        step.completed_at().copied(),
        parameters,
    )
}

fn with_trial_id(step: &Step, trial_id: &TrialId, parameters: Vec<Parameter>) -> Step {
    Step::from_raw(
        step.id().clone(),
        trial_id.clone(),
        step.name().to_string(),
        step.position(),
        step.started_at().copied(),
        step.completed_at().copied(),
        parameters,
    )
}

/// steps の `UNIQUE (trial_id, position)` に対応する
fn require_unique_position(steps: &[Step], step: &Step) -> Result<(), RepositoryError> {
    if steps.iter().any(|s| s.position() == step.position()) {
        return Err(RepositoryError::Conflict {
            entity: "step".to_string(),
            field: "trial_id_position".to_string(),
        });
    }
    Ok(())
}

fn not_found(entity: &str, id: Uuid) -> RepositoryError {
    RepositoryError::NotFound {
        entity: entity.to_string(),
        id: id.to_string(),
    }
}

fn conflict(entity: &str) -> RepositoryError {
    RepositoryError::Conflict {
        entity: entity.to_string(),
        field: "id".to_string(),
    }
}

fn missing_in_aggregate(entity: &str, id: Uuid) -> RepositoryError {
    RepositoryError::Internal {
        message: format!("change refers to {entity} {id} not in the aggregate"),
    }
}

/// 保存済みの Trial の Step 一覧を編集する（本体と他の Step には触れない）
fn edit_steps(
    trials: &mut [Trial],
    trial_id: &TrialId,
    edit: impl FnOnce(&mut Vec<Step>) -> Result<(), RepositoryError>,
) -> Result<(), RepositoryError> {
    let stored = trials
        .iter_mut()
        .find(|t| t.id() == trial_id)
        .ok_or_else(|| not_found("trial", trial_id.0))?;
    let mut steps = stored.steps().to_vec();
    edit(&mut steps)?;
    *stored = restore(stored, steps);
    Ok(())
}

/// 保存済みの Step の Parameter 一覧を編集する
///
/// Step が存在しない場合も、`PgTrialRepository` と同じく Parameter の `NotFound` を返す
/// （Parameter への UPDATE / DELETE が 0 行になるため）。
fn edit_parameters(
    steps: &mut [Step],
    step_id: &StepId,
    parameter_id: &ParameterId,
    edit: impl FnOnce(&mut Vec<Parameter>) -> Result<(), RepositoryError>,
) -> Result<(), RepositoryError> {
    let stored = steps
        .iter_mut()
        .find(|s| s.id() == step_id)
        .ok_or_else(|| not_found("parameter", parameter_id.0))?;
    let mut parameters = stored.parameters().to_vec();
    edit(&mut parameters)?;
    *stored = with_parameters(stored, parameters);
    Ok(())
}

/// `incoming` が記録した変更だけを、保存済みの Trial 群へ反映する
///
/// `PgTrialRepository::save` と同じく、記録された変更に対応する書き込みだけを行い、
/// 更新・削除の対象が存在しなければ `NotFound`、追加が ID 重複なら `Conflict` を返す。
/// 呼び出し側が渡した Trial の内容のうち、変更履歴にないものは保存しない。
fn apply_changes(trials: &mut Vec<Trial>, incoming: &Trial) -> Result<(), RepositoryError> {
    let trial_id = incoming.id();
    // `PgTrialRepository::save` と同じく、削除を先に処理する
    let removals = incoming.changes().iter().filter(|c| c.is_removal());
    let others = incoming.changes().iter().filter(|c| !c.is_removal());
    for change in removals.chain(others) {
        match change {
            TrialChange::TrialAdded => {
                if trials.iter().any(|t| t.id() == trial_id) {
                    return Err(conflict("trial"));
                }
                trials.push(restore(incoming, Vec::new()));
            }
            TrialChange::TrialUpdated => {
                let stored = trials
                    .iter_mut()
                    .find(|t| t.id() == trial_id)
                    .ok_or_else(|| not_found("trial", trial_id.0))?;
                *stored = restore(incoming, stored.steps().to_vec());
            }
            TrialChange::StepAdded(step_id) => {
                let step = incoming
                    .step(step_id)
                    .ok_or_else(|| missing_in_aggregate("step", step_id.0))?;
                edit_steps(trials, trial_id, |steps| {
                    if steps.iter().any(|s| s.id() == step_id) {
                        return Err(conflict("step"));
                    }
                    require_unique_position(steps, step)?;
                    steps.push(with_trial_id(step, trial_id, step.parameters().to_vec()));
                    Ok(())
                })?;
            }
            TrialChange::StepUpdated(step_id) => {
                let step = incoming
                    .step(step_id)
                    .ok_or_else(|| missing_in_aggregate("step", step_id.0))?;
                edit_steps(trials, trial_id, |steps| {
                    let index = steps
                        .iter()
                        .position(|s| s.id() == step_id)
                        .ok_or_else(|| not_found("step", step_id.0))?;
                    let others: Vec<Step> = steps
                        .iter()
                        .filter(|s| s.id() != step_id)
                        .cloned()
                        .collect();
                    require_unique_position(&others, step)?;
                    steps[index] =
                        with_trial_id(step, trial_id, steps[index].parameters().to_vec());
                    Ok(())
                })?;
            }
            TrialChange::StepRemoved(step_id) => {
                edit_steps(trials, trial_id, |steps| {
                    let index = steps
                        .iter()
                        .position(|s| s.id() == step_id)
                        .ok_or_else(|| not_found("step", step_id.0))?;
                    steps.remove(index);
                    Ok(())
                })?;
            }
            TrialChange::ParameterAdded {
                step_id,
                parameter_id,
            } => {
                let parameter = incoming
                    .step(step_id)
                    .and_then(|s| s.parameter(parameter_id))
                    .ok_or_else(|| missing_in_aggregate("parameter", parameter_id.0))?;
                edit_steps(trials, trial_id, |steps| {
                    edit_parameters(steps, step_id, parameter_id, |parameters| {
                        if parameters.iter().any(|p| p.id() == parameter_id) {
                            return Err(conflict("parameter"));
                        }
                        parameters.push(Parameter::from_raw(
                            parameter.id().clone(),
                            step_id.clone(),
                            parameter.content().clone(),
                        ));
                        Ok(())
                    })
                })?;
            }
            TrialChange::ParameterUpdated {
                step_id,
                parameter_id,
            } => {
                let parameter = incoming
                    .step(step_id)
                    .and_then(|s| s.parameter(parameter_id))
                    .ok_or_else(|| missing_in_aggregate("parameter", parameter_id.0))?;
                edit_steps(trials, trial_id, |steps| {
                    edit_parameters(steps, step_id, parameter_id, |parameters| {
                        let stored = parameters
                            .iter_mut()
                            .find(|p| p.id() == parameter_id)
                            .ok_or_else(|| not_found("parameter", parameter_id.0))?;
                        *stored = Parameter::from_raw(
                            parameter.id().clone(),
                            step_id.clone(),
                            parameter.content().clone(),
                        );
                        Ok(())
                    })
                })?;
            }
            TrialChange::ParameterRemoved {
                step_id,
                parameter_id,
            } => {
                edit_steps(trials, trial_id, |steps| {
                    edit_parameters(steps, step_id, parameter_id, |parameters| {
                        let index = parameters
                            .iter()
                            .position(|p| p.id() == parameter_id)
                            .ok_or_else(|| not_found("parameter", parameter_id.0))?;
                        parameters.remove(index);
                        Ok(())
                    })
                })?;
            }
        }
    }
    Ok(())
}

/// `save()` を失敗させるエラー設定（リポジトリと UnitOfWork で共有する）
///
/// `None` の場合は通常どおり保存される。
type SaveFailure = Arc<StdMutex<Option<RepositoryError>>>;

/// ロックを await をまたいで保持しないよう、同期関数として切り出している。
fn save_failure(failure: &SaveFailure) -> Option<RepositoryError> {
    failure.lock().expect("save failure lock poisoned").clone()
}

/// トランザクションハンドルの共有状態を模したマーカー
///
/// `PgUnitOfWork` はトランザクションを `Arc<Mutex<Transaction>>` で保持し、
/// `xxx_repository()` のたびにその Arc を clone してリポジトリへ渡す。
/// `commit()` / `rollback()` は `Arc::try_unwrap` でトランザクションを取り出すため、
/// リポジトリが 1 つでも生存していると `Transaction is still in use` で失敗する
/// （`repository/pg_unit_of_work.rs`）。
///
/// モックが無条件に成功していると「rollback が呼ばれるが失敗する」という
/// 本番固有の不具合を再現できないため、同型のハンドルで同じ制約をモデル化する。
///
/// なお本番では `tx` が `None`（トランザクション外）のとき、リポジトリは
/// トランザクションではなく pool を保持するため、この Arc を掴まない。
/// そのためリポジトリへ渡すハンドルは `Option<TxHandle>` とし、
/// トランザクション中に取得したリポジトリだけがハンドルを保持する。
type TxHandle = Arc<()>;

fn transaction_is_free(handle: &TxHandle) -> bool {
    Arc::strong_count(handle) == 1
}

/// MockUnitOfWork 内のデータを共有するため Arc<Mutex> を使用
#[derive(Clone)]
pub struct MockProjectRepository {
    projects: Arc<Mutex<Vec<Project>>>,
    /// 設定されている場合 `save()` が必ずそのエラーで失敗する
    save_failure: SaveFailure,
    /// トランザクションハンドル（トランザクション中に取得した場合のみ `Some`）
    ///
    /// 保持している間は commit/rollback を失敗させる。
    /// トランザクション外で取得した場合は本番の pool 相当となり `None`。
    _tx_handle: Option<TxHandle>,
}

impl MockProjectRepository {
    fn new(
        projects: Arc<Mutex<Vec<Project>>>,
        save_failure: SaveFailure,
        tx_handle: Option<TxHandle>,
    ) -> Self {
        Self {
            projects,
            save_failure,
            _tx_handle: tx_handle,
        }
    }
}

#[async_trait::async_trait]
impl ProjectRepository for MockProjectRepository {
    async fn find_by_id(&self, id: &ProjectId) -> Result<Option<Project>, RepositoryError> {
        let projects = self.projects.lock().await;
        Ok(projects.iter().find(|p| p.id() == id).cloned())
    }

    async fn find_all(&self, sort: ProjectSort) -> Result<Vec<Project>, RepositoryError> {
        let projects_guard = self.projects.lock().await;
        let mut projects = projects_guard.clone();

        projects.sort_by(|a, b| {
            let cmp = match sort.column {
                ProjectSortColumn::Name => a.name().cmp(b.name()),
                // created_at, updated_at はドメインモデルにないのでテスト用に name で代用
                ProjectSortColumn::CreatedAt | ProjectSortColumn::UpdatedAt => {
                    a.name().cmp(b.name())
                }
            };
            match sort.direction {
                SortDirection::Asc => cmp,
                SortDirection::Desc => cmp.reverse(),
            }
        });

        Ok(projects)
    }

    async fn exists_by_name(&self, name: &str) -> Result<bool, RepositoryError> {
        let projects = self.projects.lock().await;
        Ok(projects.iter().any(|p| p.name() == name))
    }

    async fn save(&self, project: &Project) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }

        let mut projects = self.projects.lock().await;
        projects.retain(|p| p.id() != project.id());
        projects.push(project.clone());
        Ok(())
    }
}

/// MockUnitOfWork 内のデータを共有するため Arc<Mutex> を使用
#[derive(Clone)]
pub struct MockTrialRepository {
    trials: Arc<Mutex<Vec<Trial>>>,
    /// 設定されている場合 `save()` が必ずそのエラーで失敗する
    save_failure: SaveFailure,
    /// トランザクションハンドル（トランザクション中に取得した場合のみ `Some`）
    ///
    /// 保持している間は commit/rollback を失敗させる。
    /// トランザクション外で取得した場合は本番の pool 相当となり `None`。
    _tx_handle: Option<TxHandle>,
}

impl MockTrialRepository {
    fn new(
        trials: Arc<Mutex<Vec<Trial>>>,
        save_failure: SaveFailure,
        tx_handle: Option<TxHandle>,
    ) -> Self {
        Self {
            trials,
            save_failure,
            _tx_handle: tx_handle,
        }
    }
}

#[async_trait::async_trait]
impl TrialRepository for MockTrialRepository {
    async fn find_by_id(
        &self,
        id: &TrialId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError> {
        let trials = self.trials.lock().await;
        Ok(trials
            .iter()
            .find(|t| t.id() == id)
            .cloned()
            .map(|t| truncate_to_scope(t, scope)))
    }

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError> {
        let trials = self.trials.lock().await;
        Ok(trials
            .iter()
            .filter(|t| t.project_id() == project_id)
            .cloned()
            .map(|t| truncate_to_scope(t, scope))
            .collect())
    }

    async fn save(&self, trial: &Trial) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }

        // 途中で失敗した場合に一部の変更だけが残らないよう、複製に適用してから差し替える
        let mut trials = self.trials.lock().await;
        let mut applied = trials.clone();
        apply_changes(&mut applied, trial)?;
        *trials = applied;
        Ok(())
    }
}

pub struct MockUnitOfWork {
    projects: Arc<Mutex<Vec<Project>>>,
    trials: Arc<Mutex<Vec<Trial>>>,
    /// リポジトリと共有する `save()` 失敗設定
    save_failure: SaveFailure,
    /// `commit()` が呼ばれた回数
    commit_count: usize,
    /// `rollback()` が呼ばれた回数
    rollback_count: usize,
    /// `rollback()` が成功した回数
    rollback_success_count: usize,
    /// 進行中のトランザクションを表すハンドル
    ///
    /// 本番の `PgUnitOfWork::tx` に対応し、`Some` の間だけトランザクション中とみなす。
    /// トランザクション状態を別のフラグで二重管理すると本番と挙動がずれるため、
    /// このフィールドだけで状態を表す。
    tx_handle: Option<TxHandle>,
}

impl Default for MockUnitOfWork {
    fn default() -> Self {
        Self {
            projects: Arc::new(Mutex::new(Vec::new())),
            trials: Arc::new(Mutex::new(Vec::new())),
            save_failure: Arc::new(StdMutex::new(None)),
            commit_count: 0,
            rollback_count: 0,
            rollback_success_count: 0,
            tx_handle: None,
        }
    }
}

impl MockUnitOfWork {
    /// 以降のすべての `save()` を内部エラーで失敗させる
    ///
    /// 永続化失敗時のロールバック経路を検証するテストで使用する。
    /// テストデータの投入後に呼び出すこと。
    pub fn fail_save(&mut self) {
        self.fail_save_with(RepositoryError::Internal {
            message: "save failed (mock)".to_string(),
        });
    }

    /// 以降のすべての `save()` を指定したエラーで失敗させる
    ///
    /// 一意制約違反（`RepositoryError::Conflict`）など、
    /// エラー種別ごとのユースケースの振る舞いを検証するテストで使用する。
    pub fn fail_save_with(&mut self, error: RepositoryError) {
        *self
            .save_failure
            .lock()
            .expect("save failure lock poisoned") = Some(error);
    }

    pub fn commit_count(&self) -> usize {
        self.commit_count
    }

    pub fn rollback_count(&self) -> usize {
        self.rollback_count
    }

    /// `rollback()` が成功した回数
    ///
    /// 「呼ばれた」だけでは不十分で、リポジトリの一時値が生存したまま
    /// `rollback()` を呼ぶと本番では ROLLBACK が発行されない。
    /// ロールバック経路のテストではこちらをアサートすること。
    pub fn rollback_success_count(&self) -> usize {
        self.rollback_success_count
    }
}

#[async_trait::async_trait]
impl UnitOfWork for MockUnitOfWork {
    type ProjectRepo = MockProjectRepository;
    type TrialRepo = MockTrialRepository;

    fn project_repository(&mut self) -> Self::ProjectRepo {
        MockProjectRepository::new(
            self.projects.clone(),
            self.save_failure.clone(),
            self.tx_handle.clone(),
        )
    }

    fn trial_repository(&mut self) -> Self::TrialRepo {
        MockTrialRepository::new(
            self.trials.clone(),
            self.save_failure.clone(),
            self.tx_handle.clone(),
        )
    }

    async fn begin(&mut self) -> Result<(), RepositoryError> {
        if self.tx_handle.is_some() {
            return Err(RepositoryError::Internal {
                message: "Transaction already started".to_string(),
            });
        }
        // 本番の `self.tx = Some(Arc::new(Mutex::new(tx)))` に対応する。
        // トランザクションごとに新しいハンドルを作ることで、
        // 直前のトランザクションで配ったリポジトリの生存に引きずられない。
        self.tx_handle = Some(Arc::new(()));
        Ok(())
    }

    async fn commit(&mut self) -> Result<(), RepositoryError> {
        self.commit_count += 1;
        // 本番は `self.tx.take()` を先に行うため、
        // この先どの経路で失敗してもトランザクション状態は解除される
        let handle = self
            .tx_handle
            .take()
            .ok_or_else(|| RepositoryError::Internal {
                message: "No transaction to commit".to_string(),
            })?;
        // PgUnitOfWork の Arc::try_unwrap 失敗と同じ条件を再現する
        if !transaction_is_free(&handle) {
            return Err(RepositoryError::Internal {
                message: "Transaction is still in use".to_string(),
            });
        }
        Ok(())
    }

    async fn rollback(&mut self) -> Result<(), RepositoryError> {
        self.rollback_count += 1;
        // commit と同様、本番は `self.tx.take()` を先に行う。
        // ROLLBACK の発行に失敗してもトランザクションは破棄済みなので、
        // その後の commit() は "No transaction to commit" になる
        let handle = self
            .tx_handle
            .take()
            .ok_or_else(|| RepositoryError::Internal {
                message: "No transaction to rollback".to_string(),
            })?;
        // PgUnitOfWork の Arc::try_unwrap 失敗と同じ条件を再現する。
        // リポジトリの一時値が生存したまま rollback() を呼ぶと、
        // 本番では明示的な ROLLBACK が発行されない。
        if !transaction_is_free(&handle) {
            return Err(RepositoryError::Internal {
                message: "Transaction is still in use".to_string(),
            });
        }
        self.rollback_success_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    /// トランザクション外で取得したリポジトリは commit を妨げない
    ///
    /// 本番では `tx` が `None` のときリポジトリは pool を保持するため、
    /// 読み取りのために取得したリポジトリを持ち続けていても
    /// `commit()` の `Arc::try_unwrap` は失敗しない。
    /// 以前のモックはハンドルを無条件に clone して渡していたため、
    /// この読み取り経路まで「Transaction is still in use」で弾いており、
    /// 本番より厳しい挙動になっていた。
    #[tokio::test]
    async fn test_commit_succeeds_while_repository_obtained_outside_transaction_is_alive() {
        let mut uow = MockUnitOfWork::default();
        // トランザクション開始前（読み取り目的）に取得したリポジトリを保持し続ける
        let read_repo = uow.trial_repository();

        uow.begin().await.unwrap();
        uow.commit().await.unwrap();

        // pool 相当のリポジトリなので commit 後も利用できる
        assert!(read_repo
            .find_by_id(&TrialId(Uuid::new_v4()), TrialScope::Parameter)
            .await
            .unwrap()
            .is_none());
    }

    /// rollback が失敗してもトランザクション状態は解除される
    ///
    /// 本番は `self.tx.take()` を先に行うため、ROLLBACK の発行に失敗しても
    /// トランザクションは破棄され、後続の `commit()` は
    /// 「No transaction to commit」で失敗する。
    /// 以前のモックは失敗時にフラグを立てたままにしており、
    /// ロールバック失敗という再現対象そのものが本番より緩くなっていた。
    #[tokio::test]
    async fn test_failed_rollback_clears_transaction_like_production() {
        let mut uow = MockUnitOfWork::default();
        uow.begin().await.unwrap();
        // トランザクション中に取得したリポジトリを保持したまま rollback する
        let repo = uow.trial_repository();

        let rollback_error = uow.rollback().await.unwrap_err();
        assert!(matches!(
            rollback_error,
            RepositoryError::Internal { message } if message == "Transaction is still in use"
        ));
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(uow.rollback_success_count(), 0);

        drop(repo);

        // 本番ではこの時点でトランザクションは取り出し済みのため commit はできない
        let commit_error = uow.commit().await.unwrap_err();
        assert!(matches!(
            commit_error,
            RepositoryError::Internal { message } if message == "No transaction to commit"
        ));
    }

    /// トランザクション中に取得したリポジトリが生存していると commit は失敗する
    ///
    /// 本番の `Arc::try_unwrap` 失敗に対応する、モックの本来の役割。
    #[tokio::test]
    async fn test_commit_fails_while_repository_obtained_in_transaction_is_alive() {
        let mut uow = MockUnitOfWork::default();
        uow.begin().await.unwrap();
        let repo = uow.trial_repository();

        let error = uow.commit().await.unwrap_err();

        assert!(matches!(
            error,
            RepositoryError::Internal { message } if message == "Transaction is still in use"
        ));
        drop(repo);
    }

    /// 変更履歴を反映するモックの find/save が `PgTrialRepository` と同じ観測結果になることを確認する
    mod trial_changes {
        use super::*;
        use crate::domain::models::parameter::ParameterContent;
        use crate::domain::models::project::ProjectId;

        fn trial_with_step_and_parameter() -> (Trial, StepId) {
            let mut trial = Trial::new(ProjectId::new(), Some("元の名前".to_string()), None);
            let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
            step.add_parameter(Parameter::new(
                step.id().clone(),
                ParameterContent::Text {
                    value: "打ち粉を追加".to_string(),
                },
            ));
            let step_id = step.id().clone();
            trial.add_step(step);
            (trial, step_id)
        }

        async fn saved(uow: &mut MockUnitOfWork) -> (Trial, StepId) {
            let (trial, step_id) = trial_with_step_and_parameter();
            uow.trial_repository().save(&trial).await.unwrap();
            (trial, step_id)
        }

        async fn find(uow: &mut MockUnitOfWork, id: &TrialId, scope: TrialScope) -> Trial {
            uow.trial_repository()
                .find_by_id(id, scope)
                .await
                .unwrap()
                .unwrap()
        }

        #[tokio::test]
        async fn test_find_by_id_with_trial_scope_returns_empty_steps() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let found = find(&mut uow, trial.id(), TrialScope::Trial).await;

            assert!(found.steps().is_empty());
        }

        #[tokio::test]
        async fn test_find_by_id_with_step_scope_returns_steps_without_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let found = find(&mut uow, trial.id(), TrialScope::Step).await;

            assert_eq!(found.steps().len(), 1);
            assert!(found.steps()[0].parameters().is_empty());
        }

        #[tokio::test]
        async fn test_found_trial_has_no_changes() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;

            assert!(found.changes().is_empty());
        }

        #[tokio::test]
        async fn test_save_new_trial_stores_steps_and_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = saved(&mut uow).await;

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;

            assert_eq!(found, trial);
            assert_eq!(found.steps()[0].id(), &step_id);
        }

        #[tokio::test]
        async fn test_save_trial_scope_view_preserves_existing_steps_and_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = saved(&mut uow).await;

            let mut view = find(&mut uow, trial.id(), TrialScope::Trial).await;
            view.set_name(Some("新しい名前".to_string()));
            uow.trial_repository().save(&view).await.unwrap();

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            assert_eq!(found.name(), Some("新しい名前"));
            assert_eq!(found.steps().len(), 1);
            assert_eq!(found.steps()[0].id(), &step_id);
            assert_eq!(found.steps()[0].parameters().len(), 1);
        }

        #[tokio::test]
        async fn test_save_step_scope_view_preserves_existing_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = saved(&mut uow).await;

            let mut view = find(&mut uow, trial.id(), TrialScope::Step).await;
            view.set_step_name(&step_id, "発酵".to_string()).unwrap();
            uow.trial_repository().save(&view).await.unwrap();

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            assert_eq!(found.steps()[0].name(), "発酵");
            assert_eq!(found.steps()[0].parameters().len(), 1);
        }

        #[tokio::test]
        async fn test_save_without_changes_writes_nothing() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let view = find(&mut uow, trial.id(), TrialScope::Trial).await;
            uow.trial_repository().save(&view).await.unwrap();

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            assert_eq!(found, trial);
        }

        #[tokio::test]
        async fn test_save_removes_only_explicitly_removed_step() {
            let mut uow = MockUnitOfWork::default();
            let (mut trial, step_id) = saved(&mut uow).await;
            let other = Step::new(trial.id().clone(), "焼成".to_string(), 1, None);
            let other_id = other.id().clone();
            trial.add_step(other);
            let mut view = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            view.add_step(trial.step(&other_id).unwrap().clone());
            uow.trial_repository().save(&view).await.unwrap();

            let mut view = find(&mut uow, trial.id(), TrialScope::Step).await;
            view.remove_step(&step_id).unwrap();
            uow.trial_repository().save(&view).await.unwrap();

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            assert_eq!(found.steps().len(), 1);
            assert_eq!(found.steps()[0].id(), &other_id);
        }

        #[tokio::test]
        async fn test_save_returns_not_found_when_update_target_does_not_exist() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = saved(&mut uow).await;
            let mut view = find(&mut uow, trial.id(), TrialScope::Step).await;
            view.set_step_name(&step_id, "発酵".to_string()).unwrap();

            // 別リクエストが先に Trial ごと削除した状況を再現する
            let mut other = MockUnitOfWork::default();
            let result = other.trial_repository().save(&view).await;

            assert!(matches!(result, Err(RepositoryError::NotFound { .. })));
        }

        #[tokio::test]
        async fn test_save_returns_conflict_when_step_position_is_duplicated() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let mut view = find(&mut uow, trial.id(), TrialScope::Step).await;
            view.add_step(Step::new(trial.id().clone(), "重複".to_string(), 0, None));
            let result = uow.trial_repository().save(&view).await;

            assert!(matches!(result, Err(RepositoryError::Conflict { .. })));
        }

        #[tokio::test]
        async fn test_save_replaces_step_at_same_position() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = saved(&mut uow).await;

            let mut view = find(&mut uow, trial.id(), TrialScope::Step).await;
            view.add_step(Step::new(
                trial.id().clone(),
                "置き換え".to_string(),
                0,
                None,
            ));
            view.remove_step(&step_id).unwrap();
            uow.trial_repository().save(&view).await.unwrap();

            let found = find(&mut uow, trial.id(), TrialScope::Parameter).await;
            assert_eq!(found.steps().len(), 1);
            assert_eq!(found.steps()[0].name(), "置き換え");
        }

        #[tokio::test]
        async fn test_save_returns_conflict_when_trial_id_already_exists() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = saved(&mut uow).await;

            let result = uow.trial_repository().save(&trial).await;

            assert!(matches!(result, Err(RepositoryError::Conflict { .. })));
        }
    }
}
