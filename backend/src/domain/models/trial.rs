//! Trial ドメインモデル

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::parameter::{Parameter, ParameterContent, ParameterId};
use super::step::{Step, StepId};
use super::trial_change::{ChangeLog, TrialChange};
use crate::domain::errors::trial_error::Error;
use crate::domain::models::project::ProjectId;
use crate::domain::timezone::JstDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrialId(pub Uuid);

impl TrialId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for TrialId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrialStatus {
    InProgress,
    Completed,
}

/// Trial（Project に紐づく試行。Step を含む aggregate root）
///
/// 自身と配下の Step / Parameter への変更は、すべて Trial のメソッドを通じて行い、
/// 変更履歴（[`TrialChange`]）として記録される。永続化層は履歴の変更だけを反映する。
/// 等価性は集約の状態だけで判定し、変更履歴は含めない。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trial {
    id: TrialId,
    project_id: ProjectId,
    name: Option<String>,
    memo: Option<String>,
    status: TrialStatus,
    completed_at: Option<JstDateTime>,
    steps: Vec<Step>,
    #[serde(skip)]
    changes: ChangeLog,
}

impl PartialEq for Trial {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.project_id == other.project_id
            && self.name == other.name
            && self.memo == other.memo
            && self.status == other.status
            && self.completed_at == other.completed_at
            && self.steps == other.steps
    }
}

impl Trial {
    /// 新しいTrialを作成する（ID は自動生成、status は InProgress）
    ///
    /// `TrialAdded` が記録された状態になる。
    pub fn new(project_id: ProjectId, name: Option<String>, memo: Option<String>) -> Self {
        Self {
            id: TrialId::new(),
            project_id,
            name,
            memo,
            status: TrialStatus::InProgress,
            completed_at: None,
            steps: Vec::new(),
            changes: ChangeLog::new_added(),
        }
    }

    /// DB から復元する（変更履歴は空）
    #[allow(clippy::too_many_arguments)]
    pub fn from_raw(
        id: TrialId,
        project_id: ProjectId,
        name: Option<String>,
        memo: Option<String>,
        status: TrialStatus,
        completed_at: Option<JstDateTime>,
        steps: Vec<Step>,
    ) -> Self {
        Self {
            id,
            project_id,
            name,
            memo,
            status,
            completed_at,
            steps,
            changes: ChangeLog::default(),
        }
    }

    pub fn id(&self) -> &TrialId {
        &self.id
    }

    pub fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn memo(&self) -> Option<&str> {
        self.memo.as_deref()
    }

    pub fn status(&self) -> &TrialStatus {
        &self.status
    }

    pub fn completed_at(&self) -> Option<&JstDateTime> {
        self.completed_at.as_ref()
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn step(&self, id: &StepId) -> Option<&Step> {
        self.steps.iter().find(|step| step.id() == id)
    }

    /// 記録された変更を、記録順に返す
    pub fn changes(&self) -> &[TrialChange] {
        self.changes.as_slice()
    }

    pub fn add_step(&mut self, step: Step) {
        self.changes.step_added(step.id().clone());
        self.steps.push(step);
    }

    /// Step を削除する（配下の Parameter も含む）
    pub fn remove_step(&mut self, step_id: &StepId) -> Result<(), Error> {
        let index = self
            .steps
            .iter()
            .position(|step| step.id() == step_id)
            .ok_or(Error::StepNotFound)?;
        self.steps.remove(index);
        self.changes.step_removed(step_id);
        Ok(())
    }

    pub fn set_step_name(&mut self, step_id: &StepId, name: String) -> Result<(), Error> {
        self.update_step(step_id, |step| step.set_name(name))
    }

    /// `None` を渡した場合は無着手状態にクリアする
    pub fn start_step(
        &mut self,
        step_id: &StepId,
        started_at: Option<JstDateTime>,
    ) -> Result<(), Error> {
        self.update_step(step_id, |step| step.start(started_at))
    }

    /// completed_at が未指定の場合は現在時刻を採用する
    pub fn complete_step(
        &mut self,
        step_id: &StepId,
        completed_at: Option<JstDateTime>,
    ) -> Result<(), Error> {
        self.update_step(step_id, |step| step.complete(completed_at))
    }

    pub fn add_parameter(&mut self, step_id: &StepId, parameter: Parameter) -> Result<(), Error> {
        let parameter_id = parameter.id().clone();
        self.step_mut(step_id)?.add_parameter(parameter);
        self.changes.parameter_added(step_id, parameter_id);
        Ok(())
    }

    pub fn set_parameter_content(
        &mut self,
        step_id: &StepId,
        parameter_id: &ParameterId,
        content: ParameterContent,
    ) -> Result<(), Error> {
        let step = self.step_mut(step_id)?;
        step.set_parameter_content(parameter_id, content)?;
        self.changes.parameter_updated(step_id, parameter_id);
        Ok(())
    }

    pub fn remove_parameter(
        &mut self,
        step_id: &StepId,
        parameter_id: &ParameterId,
    ) -> Result<(), Error> {
        let step = self.step_mut(step_id)?;
        step.parameter(parameter_id)
            .ok_or(Error::ParameterNotFound)?;
        step.remove_parameter(parameter_id);
        self.changes.parameter_removed(step_id, parameter_id);
        Ok(())
    }

    pub fn set_name(&mut self, name: Option<String>) {
        self.name = name;
        self.changes.trial_updated();
    }

    pub fn set_memo(&mut self, memo: Option<String>) {
        self.memo = memo;
        self.changes.trial_updated();
    }

    /// completed_at が未指定の場合は現在時刻を採用する
    pub fn complete(&mut self, completed_at: Option<JstDateTime>) {
        self.status = TrialStatus::Completed;
        self.completed_at = Some(completed_at.unwrap_or_else(JstDateTime::now));
        self.changes.trial_updated();
    }

    fn step_mut(&mut self, step_id: &StepId) -> Result<&mut Step, Error> {
        self.steps
            .iter_mut()
            .find(|step| step.id() == step_id)
            .ok_or(Error::StepNotFound)
    }

    fn update_step(
        &mut self,
        step_id: &StepId,
        update: impl FnOnce(&mut Step),
    ) -> Result<(), Error> {
        update(self.step_mut(step_id)?);
        self.changes.step_updated(step_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trial_id_new_generates_unique_ids() {
        let id1 = TrialId::new();
        let id2 = TrialId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_trial_new_creates_in_progress_with_no_steps() {
        let trial = Trial::new(ProjectId::new(), Some("焼成温度検証".to_string()), None);
        assert_eq!(trial.status(), &TrialStatus::InProgress);
        assert!(trial.steps().is_empty());
        assert_eq!(trial.name(), Some("焼成温度検証"));
        assert_eq!(trial.memo(), None);
    }

    #[test]
    fn test_complete_transitions_status_to_completed() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        assert_eq!(trial.status(), &TrialStatus::InProgress);

        trial.complete(None);
        assert_eq!(trial.status(), &TrialStatus::Completed);
    }

    #[test]
    fn test_complete_uses_specified_completed_at() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let completed_at = JstDateTime::now();

        trial.complete(Some(completed_at));

        assert_eq!(trial.completed_at(), Some(&completed_at));
    }

    #[test]
    fn test_complete_defaults_completed_at_to_now_when_unspecified() {
        let mut trial = Trial::new(ProjectId::new(), None, None);

        trial.complete(None);

        assert!(trial.completed_at().is_some());
    }

    #[test]
    fn test_add_step_appends_to_steps() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();

        trial.add_step(step);

        assert_eq!(trial.steps().len(), 1);
        assert_eq!(trial.steps()[0].id(), &step_id);
    }

    #[test]
    fn test_step_returns_matching_step_by_id() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);

        assert_eq!(trial.step(&step_id).unwrap().id(), &step_id);
        assert!(trial.step(&StepId::new()).is_none());
    }

    #[test]
    fn test_set_name_can_set_and_clear() {
        let mut trial = Trial::new(ProjectId::new(), Some("元の名前".to_string()), None);

        trial.set_name(Some("新しい名前".to_string()));
        assert_eq!(trial.name(), Some("新しい名前"));

        trial.set_name(None);
        assert_eq!(trial.name(), None);
    }

    #[test]
    fn test_set_memo_can_set_and_clear() {
        let mut trial = Trial::new(ProjectId::new(), None, Some("元のメモ".to_string()));

        trial.set_memo(Some("新しいメモ".to_string()));
        assert_eq!(trial.memo(), Some("新しいメモ"));

        trial.set_memo(None);
        assert_eq!(trial.memo(), None);
    }

    #[test]
    fn test_restored_trial_has_no_changes() {
        let trial = Trial::from_raw(
            TrialId::new(),
            ProjectId::new(),
            None,
            None,
            TrialStatus::InProgress,
            None,
            vec![Step::new(TrialId::new(), "こね".to_string(), 0, None)],
        );

        assert!(trial.changes().is_empty());
    }

    #[test]
    fn test_new_trial_records_trial_added() {
        let trial = Trial::new(ProjectId::new(), None, None);

        assert_eq!(trial.changes(), &[TrialChange::TrialAdded]);
    }

    #[test]
    fn test_set_name_on_restored_trial_records_trial_updated_once() {
        let mut trial = restored_trial_with_step_and_parameter().0;

        trial.set_name(Some("新しい名前".to_string()));
        trial.set_memo(None);

        assert_eq!(trial.changes(), &[TrialChange::TrialUpdated]);
    }

    #[test]
    fn test_trial_added_absorbs_later_trial_updates() {
        let mut trial = Trial::new(ProjectId::new(), None, None);

        trial.complete(None);

        assert_eq!(trial.changes(), &[TrialChange::TrialAdded]);
    }

    #[test]
    fn test_add_step_records_step_added() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();

        trial.add_step(step);

        assert_eq!(
            trial.changes(),
            &[TrialChange::TrialAdded, TrialChange::StepAdded(step_id)]
        );
    }

    fn restored_trial_with_step_and_parameter() -> (Trial, StepId, ParameterId) {
        let trial_id = TrialId::new();
        let step_id = StepId::new();
        let parameter = Parameter::new(
            step_id.clone(),
            ParameterContent::Text {
                value: "打ち粉".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        let step = Step::from_raw(
            step_id.clone(),
            trial_id.clone(),
            "こね".to_string(),
            0,
            None,
            None,
            vec![parameter],
        );
        let trial = Trial::from_raw(
            trial_id,
            ProjectId::new(),
            None,
            None,
            TrialStatus::InProgress,
            None,
            vec![step],
        );
        (trial, step_id, parameter_id)
    }

    #[test]
    fn test_update_step_records_step_updated() {
        let (mut trial, step_id, _) = restored_trial_with_step_and_parameter();
        let started_at = JstDateTime::now();

        trial
            .set_step_name(&step_id, "ミキシング".to_string())
            .unwrap();
        trial.start_step(&step_id, Some(started_at)).unwrap();

        assert_eq!(trial.step(&step_id).unwrap().name(), "ミキシング");
        assert_eq!(
            trial.step(&step_id).unwrap().started_at(),
            Some(&started_at)
        );
        assert_eq!(trial.changes(), &[TrialChange::StepUpdated(step_id)]);
    }

    #[test]
    fn test_remove_step_records_step_removed_and_drops_pending_child_changes() {
        let (mut trial, step_id, parameter_id) = restored_trial_with_step_and_parameter();
        trial
            .set_parameter_content(
                &step_id,
                &parameter_id,
                ParameterContent::Text {
                    value: "変更".to_string(),
                },
            )
            .unwrap();

        trial.remove_step(&step_id).unwrap();

        assert!(trial.step(&step_id).is_none());
        assert_eq!(trial.changes(), &[TrialChange::StepRemoved(step_id)]);
    }

    #[test]
    fn test_remove_step_added_in_same_session_records_nothing() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);
        trial
            .add_parameter(
                &step_id,
                Parameter::new(
                    step_id.clone(),
                    ParameterContent::Text {
                        value: "x".to_string(),
                    },
                ),
            )
            .unwrap();

        trial.remove_step(&step_id).unwrap();

        assert_eq!(trial.changes(), &[TrialChange::TrialAdded]);
    }

    #[test]
    fn test_remove_readd_remove_persisted_step_keeps_step_removed() {
        let (mut trial, step_id, _) = restored_trial_with_step_and_parameter();
        let step = trial.step(&step_id).unwrap().clone();

        trial.remove_step(&step_id).unwrap();
        trial.add_step(step);
        trial.remove_step(&step_id).unwrap();

        assert_eq!(trial.changes(), &[TrialChange::StepRemoved(step_id)]);
    }

    #[test]
    fn test_add_parameter_records_parameter_added() {
        let (mut trial, step_id, _) = restored_trial_with_step_and_parameter();
        let parameter = Parameter::new(
            step_id.clone(),
            ParameterContent::Text {
                value: "新規".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();

        trial.add_parameter(&step_id, parameter).unwrap();

        assert_eq!(
            trial.changes(),
            &[TrialChange::ParameterAdded {
                step_id,
                parameter_id
            }]
        );
    }

    #[test]
    fn test_remove_parameter_records_parameter_removed() {
        let (mut trial, step_id, parameter_id) = restored_trial_with_step_and_parameter();

        trial.remove_parameter(&step_id, &parameter_id).unwrap();

        assert!(trial.step(&step_id).unwrap().parameters().is_empty());
        assert_eq!(
            trial.changes(),
            &[TrialChange::ParameterRemoved {
                step_id,
                parameter_id
            }]
        );
    }

    #[test]
    fn test_remove_parameter_added_in_same_session_records_nothing() {
        let (mut trial, step_id, _) = restored_trial_with_step_and_parameter();
        let parameter = Parameter::new(
            step_id.clone(),
            ParameterContent::Text {
                value: "新規".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        trial.add_parameter(&step_id, parameter).unwrap();

        trial.remove_parameter(&step_id, &parameter_id).unwrap();

        assert!(trial.changes().is_empty());
    }

    #[test]
    fn test_update_parameter_records_parameter_updated() {
        let (mut trial, step_id, parameter_id) = restored_trial_with_step_and_parameter();

        trial
            .set_parameter_content(
                &step_id,
                &parameter_id,
                ParameterContent::Text {
                    value: "更新".to_string(),
                },
            )
            .unwrap();

        assert_eq!(
            trial.changes(),
            &[TrialChange::ParameterUpdated {
                step_id,
                parameter_id
            }]
        );
    }

    #[test]
    fn test_operations_on_missing_step_or_parameter_return_error_without_recording() {
        let (mut trial, step_id, _) = restored_trial_with_step_and_parameter();

        assert_eq!(
            trial.set_step_name(&StepId::new(), "x".to_string()),
            Err(Error::StepNotFound)
        );
        assert_eq!(trial.remove_step(&StepId::new()), Err(Error::StepNotFound));
        assert_eq!(
            trial.remove_parameter(&step_id, &ParameterId::new()),
            Err(Error::ParameterNotFound)
        );
        assert!(trial.changes().is_empty());
    }
}
