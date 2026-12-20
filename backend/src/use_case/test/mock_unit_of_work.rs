use std::sync::{Arc, Mutex as StdMutex};
use tokio::sync::Mutex;

use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::{User, UserId};
use crate::ports::project_repository::ProjectRepository;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::user_repository::UserRepository;
use crate::ports::{ProjectSort, ProjectSortColumn, RepositoryError, SortDirection, UnitOfWork};

/// モックは常に完全な Trial を持つため、PgTrialRepository と同じ観測結果になるよう scope 外のレイヤーを取り除く
fn truncate_to_scope(mut trial: Trial, scope: TrialScope) -> Trial {
    match scope {
        TrialScope::Trial => {
            trial.steps_mut().clear();
        }
        TrialScope::Step => {
            for step in trial.steps_mut() {
                step.parameters_mut().clear();
            }
        }
        TrialScope::Parameter => {}
    }
    trial
}

/// PgTrialRepository::save は scope 外のレイヤーに触れないため、scope 外は既存の内容を引き継ぐ
fn merge_with_scope(existing: Trial, incoming: Trial, scope: TrialScope) -> Trial {
    match scope {
        TrialScope::Trial => {
            let mut merged = incoming;
            *merged.steps_mut() = existing.steps().to_vec();
            merged
        }
        TrialScope::Step => {
            // 新規追加された Step は既存側にないため Parameter は空のまま
            let mut merged = incoming;
            for step in merged.steps_mut() {
                let preserved_parameters = existing
                    .step(step.id())
                    .map(|s| s.parameters().to_vec())
                    .unwrap_or_default();
                *step.parameters_mut() = preserved_parameters;
            }
            merged
        }
        TrialScope::Parameter => incoming,
    }
}

type SaveFailure = Arc<StdMutex<Option<RepositoryError>>>;

/// ロックを await をまたいで保持しないよう、同期関数として切り出している。
fn save_failure(failure: &SaveFailure) -> Option<RepositoryError> {
    failure.lock().expect("save failure lock poisoned").clone()
}

/// PgUnitOfWork はトランザクションの Arc を clone してリポジトリへ渡し、
/// commit/rollback は `Arc::try_unwrap` で取り出すため、リポジトリが生存していると失敗する
/// （`repository/pg_unit_of_work.rs`）。同型のハンドルでこの制約をモデル化する。
/// トランザクション外では pool を保持し Arc を掴まないため、リポジトリへ渡すハンドルは Option とする。
type TxHandle = Arc<()>;

fn transaction_is_free(handle: &TxHandle) -> bool {
    Arc::strong_count(handle) == 1
}

#[derive(Clone)]
pub struct MockProjectRepository {
    projects: Arc<Mutex<Vec<Project>>>,
    save_failure: SaveFailure,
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
    async fn find_by_id(
        &self,
        id: &ProjectId,
        owner_id: &UserId,
    ) -> Result<Option<Project>, RepositoryError> {
        let projects = self.projects.lock().await;
        Ok(projects
            .iter()
            .find(|p| p.id() == id && p.owner_id() == owner_id)
            .cloned())
    }

    async fn find_all(
        &self,
        owner_id: &UserId,
        sort: ProjectSort,
    ) -> Result<Vec<Project>, RepositoryError> {
        let projects_guard = self.projects.lock().await;
        let mut projects: Vec<Project> = projects_guard
            .iter()
            .filter(|p| p.owner_id() == owner_id)
            .cloned()
            .collect();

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

    async fn exists_by_name(&self, owner_id: &UserId, name: &str) -> Result<bool, RepositoryError> {
        let projects = self.projects.lock().await;
        Ok(projects
            .iter()
            .any(|p| p.owner_id() == owner_id && p.name() == name))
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

pub fn test_owner() -> UserId {
    UserId(uuid::Uuid::from_u128(1))
}

fn owned_by(projects: &[Project], project_id: &ProjectId, owner_id: &UserId) -> bool {
    projects
        .iter()
        .any(|p| p.id() == project_id && p.owner_id() == owner_id)
}

#[derive(Clone)]
pub struct MockTrialRepository {
    trials: Arc<Mutex<Vec<Trial>>>,
    projects: Arc<Mutex<Vec<Project>>>,
    save_failure: SaveFailure,
    _tx_handle: Option<TxHandle>,
}

impl MockTrialRepository {
    fn new(
        trials: Arc<Mutex<Vec<Trial>>>,
        projects: Arc<Mutex<Vec<Project>>>,
        save_failure: SaveFailure,
        tx_handle: Option<TxHandle>,
    ) -> Self {
        Self {
            trials,
            projects,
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
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError> {
        let projects = self.projects.lock().await;
        let trials = self.trials.lock().await;
        Ok(trials
            .iter()
            .find(|t| t.id() == id && owned_by(&projects, t.project_id(), owner_id))
            .cloned()
            .map(|t| truncate_to_scope(t, scope)))
    }

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError> {
        let projects = self.projects.lock().await;
        let trials = self.trials.lock().await;
        Ok(trials
            .iter()
            .filter(|t| t.project_id() == project_id && owned_by(&projects, project_id, owner_id))
            .cloned()
            .map(|t| truncate_to_scope(t, scope))
            .collect())
    }

    async fn save(&self, trial: &Trial, scope: TrialScope) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }

        let mut trials = self.trials.lock().await;
        let merged = match trials.iter().find(|t| t.id() == trial.id()) {
            Some(existing) => merge_with_scope(existing.clone(), trial.clone(), scope),
            // PgTrialRepository は scope 外を INSERT しないため切り落とす（残すとモックだけ寛容になり実装ミスを隠す）
            None => truncate_to_scope(trial.clone(), scope),
        };
        trials.retain(|t| t.id() != trial.id());
        trials.push(merged);
        Ok(())
    }
}

/// MockUnitOfWork 内のユーザーを共有するリポジトリ
///
/// `PgUserRepository::save_if_absent` と同じく、同じ Firebase のユーザー ID が既にあれば何もしない。
#[derive(Clone)]
pub struct MockUserRepository {
    users: Arc<Mutex<Vec<User>>>,
    save_failure: SaveFailure,
    _tx_handle: Option<TxHandle>,
}

#[async_trait::async_trait]
impl UserRepository for MockUserRepository {
    async fn find_by_firebase_uid(
        &self,
        firebase_uid: &str,
    ) -> Result<Option<User>, RepositoryError> {
        let users = self.users.lock().await;
        Ok(users
            .iter()
            .find(|u| u.firebase_uid() == firebase_uid)
            .cloned())
    }

    async fn save_if_absent(&self, user: &User) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        let mut users = self.users.lock().await;
        if !users
            .iter()
            .any(|u| u.firebase_uid() == user.firebase_uid())
        {
            users.push(user.clone());
        }
        Ok(())
    }
}

pub struct MockUnitOfWork {
    projects: Arc<Mutex<Vec<Project>>>,
    trials: Arc<Mutex<Vec<Trial>>>,
    users: Arc<Mutex<Vec<User>>>,
    save_failure: SaveFailure,
    commit_count: usize,
    rollback_count: usize,
    rollback_success_count: usize,
    tx_handle: Option<TxHandle>,
}

impl Default for MockUnitOfWork {
    fn default() -> Self {
        Self {
            projects: Arc::new(Mutex::new(Vec::new())),
            trials: Arc::new(Mutex::new(Vec::new())),
            users: Arc::new(Mutex::new(Vec::new())),
            save_failure: Arc::new(StdMutex::new(None)),
            commit_count: 0,
            rollback_count: 0,
            rollback_success_count: 0,
            tx_handle: None,
        }
    }
}

impl MockUnitOfWork {
    pub async fn seed_project(&mut self, owner_id: &UserId) -> ProjectId {
        let project = Project::new(owner_id.clone(), "テスト用プロジェクト".to_string());
        let project_id = project.id().clone();
        self.projects.lock().await.push(project);
        project_id
    }

    pub fn fail_save(&mut self) {
        self.fail_save_with(RepositoryError::Internal {
            message: "save failed (mock)".to_string(),
        });
    }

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

    /// リポジトリが生存したまま rollback() を呼ぶと本番では ROLLBACK が発行されないため、
    /// ロールバック経路のテストでは呼び出し回数ではなくこちらをアサートすること
    pub fn rollback_success_count(&self) -> usize {
        self.rollback_success_count
    }
}

#[async_trait::async_trait]
impl UnitOfWork for MockUnitOfWork {
    type ProjectRepo = MockProjectRepository;
    type TrialRepo = MockTrialRepository;
    type UserRepo = MockUserRepository;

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
            self.projects.clone(),
            self.save_failure.clone(),
            self.tx_handle.clone(),
        )
    }

    fn user_repository(&mut self) -> Self::UserRepo {
        MockUserRepository {
            users: self.users.clone(),
            save_failure: self.save_failure.clone(),
            _tx_handle: self.tx_handle.clone(),
        }
    }

    async fn begin(&mut self) -> Result<(), RepositoryError> {
        if self.tx_handle.is_some() {
            return Err(RepositoryError::Internal {
                message: "Transaction already started".to_string(),
            });
        }
        // トランザクションごとに新しいハンドルを作り、直前のトランザクションのリポジトリ生存に引きずられないようにする
        self.tx_handle = Some(Arc::new(()));
        Ok(())
    }

    async fn commit(&mut self) -> Result<(), RepositoryError> {
        self.commit_count += 1;
        // 本番同様に先に tx を take するため、以降どの経路で失敗しても状態は解除される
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
        // commit と同様に先に take する。ROLLBACK 失敗後の commit() は "No transaction to commit" になる
        let handle = self
            .tx_handle
            .take()
            .ok_or_else(|| RepositoryError::Internal {
                message: "No transaction to rollback".to_string(),
            })?;
        // PgUnitOfWork の Arc::try_unwrap 失敗と同じ条件を再現する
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
    /// 本番では tx が None のときリポジトリは pool を保持するため、`Arc::try_unwrap` は失敗しない。
    #[tokio::test]
    async fn test_commit_succeeds_while_repository_obtained_outside_transaction_is_alive() {
        let mut uow = MockUnitOfWork::default();
        // トランザクション開始前（読み取り目的）に取得したリポジトリを保持し続ける
        let read_repo = uow.trial_repository();

        uow.begin().await.unwrap();
        uow.commit().await.unwrap();

        // pool 相当のリポジトリなので commit 後も利用できる
        assert!(read_repo
            .find_by_id(
                &TrialId(Uuid::new_v4()),
                &test_owner(),
                TrialScope::Parameter
            )
            .await
            .unwrap()
            .is_none());
    }

    /// rollback が失敗してもトランザクション状態は解除される
    ///
    /// 本番は先に tx を take するため、ROLLBACK 失敗後の commit() は「No transaction to commit」で失敗する。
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

    /// TrialScope に応じたモックの find/save の振る舞いが
    /// `PgTrialRepository` と同じ観測結果になることを確認する
    mod trial_scope {
        use super::*;
        use crate::domain::models::parameter::{Parameter, ParameterContent};
        use crate::domain::models::step::Step;

        async fn trial_with_step_and_parameter(
            uow: &mut MockUnitOfWork,
        ) -> (Trial, crate::domain::models::step::StepId) {
            let mut trial = Trial::new(
                uow.seed_project(&test_owner()).await,
                Some("元の名前".to_string()),
                None,
            );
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

        #[tokio::test]
        async fn test_find_by_id_with_trial_only_scope_returns_empty_steps() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = trial_with_step_and_parameter(&mut uow).await;
            uow.trial_repository()
                .save(&trial, TrialScope::Parameter)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
                .await
                .unwrap()
                .unwrap();

            assert!(found.steps().is_empty());
        }

        #[tokio::test]
        async fn test_find_by_id_with_with_steps_scope_returns_steps_without_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = trial_with_step_and_parameter(&mut uow).await;
            uow.trial_repository()
                .save(&trial, TrialScope::Parameter)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
                .await
                .unwrap()
                .unwrap();

            assert_eq!(found.steps().len(), 1);
            assert!(found.steps()[0].parameters().is_empty());
        }

        #[tokio::test]
        async fn test_save_with_trial_only_scope_preserves_existing_steps_and_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = trial_with_step_and_parameter(&mut uow).await;
            uow.trial_repository()
                .save(&trial, TrialScope::Parameter)
                .await
                .unwrap();

            // Trial で取得した（steps が空の）Trial の name だけ変更して save する
            let mut trial_only_view = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Trial)
                .await
                .unwrap()
                .unwrap();
            trial_only_view.set_name(Some("新しい名前".to_string()));
            uow.trial_repository()
                .save(&trial_only_view, TrialScope::Trial)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(found.name(), Some("新しい名前"));
            assert_eq!(found.steps().len(), 1);
            assert_eq!(found.steps()[0].id(), &step_id);
            assert_eq!(found.steps()[0].parameters().len(), 1);
        }

        #[tokio::test]
        async fn test_save_with_with_steps_scope_preserves_existing_parameters() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = trial_with_step_and_parameter(&mut uow).await;
            uow.trial_repository()
                .save(&trial, TrialScope::Parameter)
                .await
                .unwrap();

            // Step で取得した（parameters が空の）Trial の Step 名だけ変更して save する
            let mut with_steps_view = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Step)
                .await
                .unwrap()
                .unwrap();
            with_steps_view
                .steps_mut()
                .iter_mut()
                .find(|s| s.id() == &step_id)
                .unwrap()
                .set_name("発酵".to_string());
            uow.trial_repository()
                .save(&with_steps_view, TrialScope::Step)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(found.steps()[0].name(), "発酵");
            assert_eq!(found.steps()[0].parameters().len(), 1);
        }

        /// 未保存の Trial を `Trial` で save しても Step は保存されない
        /// （`PgTrialRepository` が steps を INSERT しないことに対応）
        #[tokio::test]
        async fn test_save_with_trial_only_scope_does_not_insert_steps_for_new_trial() {
            let mut uow = MockUnitOfWork::default();
            let (trial, _) = trial_with_step_and_parameter(&mut uow).await;

            uow.trial_repository()
                .save(&trial, TrialScope::Trial)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(found.name(), Some("元の名前"));
            assert!(found.steps().is_empty());
        }

        /// 未保存の Trial を `Step` で save すると Step は保存されるが
        /// Parameter は保存されない（`PgTrialRepository` が parameters を INSERT しないことに対応）
        #[tokio::test]
        async fn test_save_with_with_steps_scope_does_not_insert_parameters_for_new_trial() {
            let mut uow = MockUnitOfWork::default();
            let (trial, step_id) = trial_with_step_and_parameter(&mut uow).await;

            uow.trial_repository()
                .save(&trial, TrialScope::Step)
                .await
                .unwrap();

            let found = uow
                .trial_repository()
                .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(found.steps().len(), 1);
            assert_eq!(found.steps()[0].id(), &step_id);
            assert!(found.steps()[0].parameters().is_empty());
        }
    }
}
