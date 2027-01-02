use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use tokio::sync::Mutex;

use uuid::Uuid;

use crate::domain::models::accessor::{Accessor, BrowserId};
use crate::domain::models::parameter::{Parameter, ParameterId};
use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::step::{Step, StepId};
use crate::domain::models::trial::review_summary::ReviewTally;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_change::TrialChange;
use crate::domain::models::trial_review::TrialReview;
use crate::domain::models::user::{User, UserId};
use crate::ports::project_repository::ProjectRepository;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::trial_review_repository::{
    GuestSaveOutcome, ReviewerStanding, TrialReviewRepository,
};
use crate::ports::user_repository::UserRepository;
use crate::ports::{ProjectSort, ProjectSortColumn, RepositoryError, SortDirection, UnitOfWork};

/// モックは常に完全な Trial を持つため、PgTrialRepository と同じ観測結果になるよう scope 外のレイヤーを取り除く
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

/// `PgTrialRepository::save` と同じく、記録された変更だけを書き込む。
/// 更新・削除の対象が無ければ `NotFound`、追加の ID 重複は `Conflict` を返す。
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

pub fn test_accessor() -> Accessor {
    Accessor::logged_in(User::from_raw(test_owner()), None)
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

    async fn find_for_sharing(&self, id: &TrialId) -> Result<Option<Trial>, RepositoryError> {
        let trials = self.trials.lock().await;
        Ok(trials
            .iter()
            .find(|t| t.id() == id)
            .cloned()
            .map(|t| truncate_to_scope(t, TrialScope::Trial)))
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

#[derive(Clone)]
pub struct MockTrialReviewRepository {
    reviews: Arc<Mutex<Vec<TrialReview>>>,
    trials: Arc<Mutex<Vec<Trial>>>,
    projects: Arc<Mutex<Vec<Project>>>,
    tally_count: Arc<AtomicUsize>,
    save_failure: SaveFailure,
    _tx_handle: Option<TxHandle>,
}

#[async_trait::async_trait]
impl TrialReviewRepository for MockTrialReviewRepository {
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        if !self
            .trials
            .lock()
            .await
            .iter()
            .any(|t| t.id() == review.trial_id())
        {
            return Err(not_found("trial", review.trial_id().0));
        }

        let mut reviews = self.reviews.lock().await;
        let existing = review.user_id().and_then(|user_id| {
            reviews
                .iter()
                .position(|r| r.trial_id() == review.trial_id() && r.user_id() == Some(user_id))
        });
        match existing {
            Some(index) => {
                let id = reviews.remove(index).id().clone();
                reviews.push(TrialReview::from_raw(
                    id,
                    review.trial_id().clone(),
                    review.user_id().cloned(),
                    *review.browser_id(),
                    review.rating(),
                ));
            }
            None => reviews.push(review.clone()),
        }
        Ok(())
    }

    async fn save_guest(&self, review: &TrialReview) -> Result<GuestSaveOutcome, RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        let mut reviews = self.reviews.lock().await;
        let blocked = reviews.iter().any(|r| {
            r.trial_id() == review.trial_id()
                && r.browser_id() == review.browser_id()
                && r.user_id().is_some()
        });
        if blocked {
            return Ok(GuestSaveOutcome::BlockedByLoggedInReview);
        }
        let existing = reviews.iter().position(|r| {
            r.trial_id() == review.trial_id()
                && r.browser_id() == review.browser_id()
                && r.user_id().is_none()
        });
        match existing {
            Some(index) => {
                let id = reviews[index].id().clone();
                reviews[index] = TrialReview::from_raw(
                    id,
                    review.trial_id().clone(),
                    None,
                    *review.browser_id(),
                    review.rating(),
                );
            }
            None => reviews.push(review.clone()),
        }
        Ok(GuestSaveOutcome::Saved)
    }

    async fn has_guest_reviews_from_browser(
        &self,
        browser_id: &BrowserId,
    ) -> Result<bool, RepositoryError> {
        let reviews = self.reviews.lock().await;
        Ok(reviews
            .iter()
            .any(|r| r.browser_id() == browser_id && r.user_id().is_none()))
    }

    async fn claim_guest_reviews(
        &self,
        browser_id: &BrowserId,
        user_id: &UserId,
    ) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        let mut reviews = self.reviews.lock().await;
        let owned: Vec<TrialId> = reviews
            .iter()
            .filter(|r| r.user_id() == Some(user_id))
            .map(|r| r.trial_id().clone())
            .collect();
        reviews.retain(|r| {
            !(r.browser_id() == browser_id && r.user_id().is_none() && owned.contains(r.trial_id()))
        });
        for review in reviews.iter_mut() {
            if review.browser_id() == browser_id && review.user_id().is_none() {
                *review = TrialReview::from_raw(
                    review.id().clone(),
                    review.trial_id().clone(),
                    Some(user_id.clone()),
                    *review.browser_id(),
                    review.rating(),
                );
            }
        }
        Ok(())
    }

    async fn standing(
        &self,
        trial_id: &TrialId,
        accessor: &Accessor,
    ) -> Result<ReviewerStanding, RepositoryError> {
        let reviews = self.reviews.lock().await;
        let of_trial = reviews.iter().filter(|r| r.trial_id() == trial_id);
        Ok(match accessor.user_id() {
            Some(user_id) => ReviewerStanding {
                my_rating: of_trial
                    .filter(|r| r.user_id() == Some(user_id))
                    .map(|r| r.rating())
                    .next(),
                requires_login: false,
            },
            None => {
                let same_browser: Vec<_> = of_trial
                    .filter(|r| Some(*r.browser_id()) == accessor.browser_id())
                    .collect();
                // save は上書きしたレビューを末尾に移すので、後ろにあるものほど新しい
                let logged_in_review = same_browser.iter().rev().find(|r| r.user_id().is_some());
                ReviewerStanding {
                    my_rating: logged_in_review
                        .or(same_browser.first())
                        .map(|r| r.rating()),
                    requires_login: logged_in_review.is_some(),
                }
            }
        })
    }

    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<std::collections::HashMap<TrialId, ReviewTally>, RepositoryError> {
        self.tally_count.fetch_add(1, Ordering::SeqCst);
        let projects = self.projects.lock().await;
        let trials = self.trials.lock().await;
        let reviews = self.reviews.lock().await;
        let mut tallies = std::collections::HashMap::new();
        for review in reviews.iter() {
            let owned = trials.iter().any(|t| {
                t.id() == review.trial_id() && owned_by(&projects, t.project_id(), owner_id)
            });
            if !owned || !trial_ids.contains(review.trial_id()) {
                continue;
            }
            let tally: &mut ReviewTally = tallies.entry(review.trial_id().clone()).or_default();
            if review.user_id() == Some(owner_id) {
                tally.my_rating = Some(review.rating());
            } else {
                tally.others_count += 1;
                tally.others_rating_sum += i64::from(review.rating());
            }
        }
        Ok(tallies)
    }
}

#[derive(Clone)]
pub struct MockUserRepository {
    users: Arc<Mutex<Vec<(String, User)>>>,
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
            .find(|(uid, _)| uid == firebase_uid)
            .map(|(_, user)| user.clone()))
    }

    async fn save_if_absent(&self, user: &User, firebase_uid: &str) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        let mut users = self.users.lock().await;
        if !users.iter().any(|(uid, _)| uid == firebase_uid) {
            users.push((firebase_uid.to_string(), user.clone()));
        }
        Ok(())
    }
}

pub struct MockUnitOfWork {
    projects: Arc<Mutex<Vec<Project>>>,
    trials: Arc<Mutex<Vec<Trial>>>,
    reviews: Arc<Mutex<Vec<TrialReview>>>,
    users: Arc<Mutex<Vec<(String, User)>>>,
    save_failure: SaveFailure,
    tally_count: Arc<AtomicUsize>,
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
            reviews: Arc::new(Mutex::new(Vec::new())),
            tally_count: Arc::new(AtomicUsize::new(0)),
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

    pub async fn seed_guest_review(&mut self, browser_id: &BrowserId, rating: u8) {
        let review = TrialReview::new(TrialId(uuid::Uuid::new_v4()), None, *browser_id, rating);
        self.reviews.lock().await.push(review);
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

    pub fn tally_count(&self) -> usize {
        self.tally_count.load(Ordering::SeqCst)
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
    type TrialReviewRepo = MockTrialReviewRepository;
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

    fn trial_review_repository(&mut self) -> Self::TrialReviewRepo {
        MockTrialReviewRepository {
            reviews: self.reviews.clone(),
            tally_count: self.tally_count.clone(),
            trials: self.trials.clone(),
            projects: self.projects.clone(),
            save_failure: self.save_failure.clone(),
            _tx_handle: self.tx_handle.clone(),
        }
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

    /// 変更履歴を反映するモックの find/save が `PgTrialRepository` と同じ観測結果になることを確認する
    mod trial_changes {
        use super::*;
        use crate::domain::models::parameter::ParameterContent;
        use crate::domain::models::project::ProjectId;

        fn trial_with_step_and_parameter(project_id: ProjectId) -> (Trial, StepId) {
            let mut trial = Trial::new(project_id, Some("元の名前".to_string()), None);
            let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
            let step_id = step.id().clone();
            step = step.with_parameter(Parameter::new(
                step_id,
                ParameterContent::Text {
                    value: "打ち粉を追加".to_string(),
                },
            ));
            let step_id = step.id().clone();
            trial.add_step(step);
            (trial, step_id)
        }

        async fn saved(uow: &mut MockUnitOfWork) -> (Trial, StepId) {
            let project_id = uow.seed_project(&test_owner()).await;
            let (trial, step_id) = trial_with_step_and_parameter(project_id);
            uow.trial_repository().save(&trial).await.unwrap();
            (trial, step_id)
        }

        async fn find(uow: &mut MockUnitOfWork, id: &TrialId, scope: TrialScope) -> Trial {
            uow.trial_repository()
                .find_by_id(id, &test_owner(), scope)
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
            view.update_step(&step_id, |s| Ok(s.set_name("発酵".to_string())))
                .unwrap();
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
            view.update_step(&step_id, |s| Ok(s.set_name("発酵".to_string())))
                .unwrap();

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
