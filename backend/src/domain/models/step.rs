use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::parameter::{Parameter, ParameterContent, ParameterId};
use super::trial::TrialId;
use super::trial_change::TrialChange;
use crate::domain::errors::trial_error::Error;
use crate::domain::timezone::JstDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StepId(pub Uuid);

impl StepId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for StepId {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
#[derive(Debug)]
pub struct StepChange(TrialChange);

impl StepChange {
    pub(super) fn into_inner(self) -> TrialChange {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    id: StepId,
    trial_id: TrialId,
    name: String,
    position: i16,
    started_at: Option<JstDateTime>,
    completed_at: Option<JstDateTime>,
    parameters: Vec<Parameter>,
}

impl Step {
    pub fn new(
        trial_id: TrialId,
        name: String,
        position: i16,
        started_at: Option<JstDateTime>,
    ) -> Self {
        Self {
            id: StepId::new(),
            trial_id,
            name,
            position,
            started_at,
            completed_at: None,
            parameters: Vec::new(),
        }
    }

    pub fn from_raw(
        id: StepId,
        trial_id: TrialId,
        name: String,
        position: i16,
        started_at: Option<JstDateTime>,
        completed_at: Option<JstDateTime>,
        parameters: Vec<Parameter>,
    ) -> Self {
        Self {
            id,
            trial_id,
            name,
            position,
            started_at,
            completed_at,
            parameters,
        }
    }

    pub fn id(&self) -> &StepId {
        &self.id
    }

    pub fn trial_id(&self) -> &TrialId {
        &self.trial_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: String) -> StepChange {
        self.name = name;
        self.updated()
    }

    pub fn position(&self) -> i16 {
        self.position
    }

    pub fn started_at(&self) -> Option<&JstDateTime> {
        self.started_at.as_ref()
    }

    pub fn completed_at(&self) -> Option<&JstDateTime> {
        self.completed_at.as_ref()
    }

    pub fn is_completed(&self) -> bool {
        self.completed_at.is_some()
    }

    /// `None` を渡すと開始日時を未設定に戻す（`update_step` で開始日時をクリアするために使う）。
    pub fn start(&mut self, started_at: Option<JstDateTime>) -> StepChange {
        self.started_at = started_at;
        self.updated()
    }

    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    pub fn parameter(&self, id: &ParameterId) -> Option<&Parameter> {
        self.parameters.iter().find(|p| p.id() == id)
    }

    pub fn with_parameter(mut self, parameter: Parameter) -> Self {
        self.parameters.push(parameter);
        self
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> StepChange {
        let change = TrialChange::ParameterAdded {
            step_id: self.id.clone(),
            parameter_id: parameter.id().clone(),
        };
        self.parameters.push(parameter);
        StepChange(change)
    }

    pub fn remove_parameter(&mut self, parameter_id: &ParameterId) -> Result<StepChange, Error> {
        let index = self
            .parameters
            .iter()
            .position(|p| p.id() == parameter_id)
            .ok_or(Error::ParameterNotFound)?;
        self.parameters.remove(index);
        Ok(StepChange(TrialChange::ParameterRemoved {
            step_id: self.id.clone(),
            parameter_id: parameter_id.clone(),
        }))
    }

    pub fn update_parameter(
        &mut self,
        parameter_id: &ParameterId,
        content: ParameterContent,
    ) -> Result<StepChange, Error> {
        self.parameters
            .iter_mut()
            .find(|p| p.id() == parameter_id)
            .ok_or(Error::ParameterNotFound)?
            .set_content(content);
        Ok(StepChange(TrialChange::ParameterUpdated {
            step_id: self.id.clone(),
            parameter_id: parameter_id.clone(),
        }))
    }

    pub fn complete(&mut self, completed_at: Option<JstDateTime>) -> StepChange {
        self.completed_at = Some(completed_at.unwrap_or_else(JstDateTime::now));
        self.updated()
    }

    fn updated(&self) -> StepChange {
        StepChange(TrialChange::StepUpdated(self.id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_step_id_new_generates_unique_ids() {
        let id1 = StepId::new();
        let id2 = StepId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_step_new_keeps_started_at_none_when_unspecified() {
        let step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        assert!(step.started_at().is_none());
        assert!(step.completed_at().is_none());
        assert!(!step.is_completed());
    }

    #[test]
    fn test_step_new_uses_specified_started_at() {
        let started_at = JstDateTime::now() - chrono::Duration::hours(1);
        let step = Step::new(TrialId::new(), "こね".to_string(), 0, Some(started_at));
        assert_eq!(step.started_at(), Some(&started_at));
    }

    #[test]
    fn test_set_name_updates_name() {
        let mut step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let change = step.set_name("発酵".to_string());
        assert_eq!(step.name(), "発酵");
        assert_eq!(
            change.into_inner(),
            TrialChange::StepUpdated(step.id().clone())
        );
    }

    #[test]
    fn test_start_can_set_and_clear() {
        let mut step = Step::new(TrialId::new(), "こね".to_string(), 0, None);

        let new_started_at = JstDateTime::now();
        let _ = step.start(Some(new_started_at));
        assert_eq!(step.started_at(), Some(&new_started_at));

        let _ = step.start(None);
        assert_eq!(step.started_at(), None);
    }

    #[test]
    fn test_complete_uses_specified_completed_at() {
        let mut step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let completed_at = JstDateTime::now();

        let _ = step.complete(Some(completed_at));

        assert_eq!(step.completed_at(), Some(&completed_at));
        assert!(step.is_completed());
    }

    #[test]
    fn test_complete_defaults_completed_at_to_now_when_unspecified() {
        let mut step = Step::new(TrialId::new(), "こね".to_string(), 0, None);

        let _ = step.complete(None);

        assert!(step.completed_at().is_some());
        assert!(step.is_completed());
    }

    #[test]
    fn test_is_completed_reflects_completed_at() {
        let trial_id = TrialId::new();
        let in_progress = Step::new(trial_id.clone(), "こね".to_string(), 0, None);
        assert!(!in_progress.is_completed());

        let completed = Step::from_raw(
            StepId::new(),
            trial_id,
            "こね".to_string(),
            0,
            Some(JstDateTime::now()),
            Some(JstDateTime::now()),
            Vec::new(),
        );
        assert!(completed.is_completed());
    }

    #[test]
    fn test_new_step_has_no_parameters() {
        let step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        assert!(step.parameters().is_empty());
    }

    #[test]
    fn test_add_parameter_appends_to_parameters() {
        use super::super::parameter::{Parameter, ParameterContent};

        let mut step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let parameter = Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();

        let change = step.add_parameter(parameter);

        assert_eq!(
            change.into_inner(),
            TrialChange::ParameterAdded {
                step_id: step.id().clone(),
                parameter_id: parameter_id.clone()
            }
        );
        assert_eq!(step.parameters().len(), 1);
        assert_eq!(step.parameters()[0].id(), &parameter_id);
    }

    #[test]
    fn test_parameter_returns_matching_parameter_by_id() {
        use super::super::parameter::{Parameter, ParameterContent, ParameterId};

        let step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let parameter = Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        let step = step.with_parameter(parameter);

        assert_eq!(step.parameter(&parameter_id).unwrap().id(), &parameter_id);
        assert!(step.parameter(&ParameterId::new()).is_none());
    }

    #[test]
    fn test_remove_parameter_only_removes_matching_id() {
        use super::super::parameter::{Parameter, ParameterContent, ParameterId};

        let step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let parameter = Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        let mut step = step.with_parameter(parameter);

        assert_eq!(
            step.remove_parameter(&ParameterId::new()).unwrap_err(),
            Error::ParameterNotFound
        );
        assert_eq!(step.parameters().len(), 1);

        let change = step.remove_parameter(&parameter_id).unwrap();
        assert_eq!(
            change.into_inner(),
            TrialChange::ParameterRemoved {
                step_id: step.id().clone(),
                parameter_id
            }
        );
        assert_eq!(step.parameters().len(), 0);
    }

    #[test]
    fn test_update_parameter_replaces_content_by_id() {
        use super::super::parameter::{Parameter, ParameterContent};

        let step = Step::new(TrialId::new(), "こね".to_string(), 0, None);
        let parameter = Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        );
        let parameter_id = parameter.id().clone();
        let mut step = step.with_parameter(parameter);

        let _ = step
            .update_parameter(
                &parameter_id,
                ParameterContent::Text {
                    value: "更新後のメモ".to_string(),
                },
            )
            .unwrap();

        assert_eq!(
            step.parameters()[0].content(),
            &ParameterContent::Text {
                value: "更新後のメモ".to_string(),
            }
        );
    }
}
