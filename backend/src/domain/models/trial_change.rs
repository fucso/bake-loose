//! Trial 集約が記録する変更履歴

use super::parameter::ParameterId;
use super::step::StepId;

/// Trial 集約に加えた変更の種類
///
/// `Trial` のメソッドを通じた操作だけが積む。永続化層は履歴に記録された変更だけを反映する。
///
/// 履歴は正規化されている。`Added` / `Updated` が指す Step / Parameter は集約に必ず存在し、
/// `Removed` が指す Step / Parameter は永続化済みである（同じ履歴内で追加して削除したものは、
/// どちらも記録されない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialChange {
    /// Trial の追加（配下に既にある Step / Parameter は別の変更として記録されない。
    /// 追加時点の Step は `StepAdded` で記録される）
    TrialAdded,
    /// Trial 本体（name / memo / status / completed_at）の更新
    TrialUpdated,
    StepAdded(StepId),
    StepUpdated(StepId),
    StepRemoved(StepId),
    ParameterAdded {
        step_id: StepId,
        parameter_id: ParameterId,
    },
    ParameterUpdated {
        step_id: StepId,
        parameter_id: ParameterId,
    },
    ParameterRemoved {
        step_id: StepId,
        parameter_id: ParameterId,
    },
}

impl TrialChange {
    /// 削除の変更か
    pub fn is_removal(&self) -> bool {
        matches!(self, Self::StepRemoved(_) | Self::ParameterRemoved { .. })
    }

    /// この変更が指す Step
    fn step_id(&self) -> Option<&StepId> {
        match self {
            Self::TrialAdded | Self::TrialUpdated => None,
            Self::StepAdded(id) | Self::StepUpdated(id) | Self::StepRemoved(id) => Some(id),
            Self::ParameterAdded { step_id, .. }
            | Self::ParameterUpdated { step_id, .. }
            | Self::ParameterRemoved { step_id, .. } => Some(step_id),
        }
    }
}

/// 変更履歴。記録時に正規化する
#[derive(Debug, Clone, Default)]
pub(super) struct ChangeLog(Vec<TrialChange>);

impl ChangeLog {
    pub(super) fn new_added() -> Self {
        Self(vec![TrialChange::TrialAdded])
    }

    pub(super) fn as_slice(&self) -> &[TrialChange] {
        &self.0
    }

    pub(super) fn trial_updated(&mut self) {
        if !self.0.contains(&TrialChange::TrialAdded)
            && !self.0.contains(&TrialChange::TrialUpdated)
        {
            self.0.push(TrialChange::TrialUpdated);
        }
    }

    pub(super) fn step_added(&mut self, step_id: StepId) {
        self.0.push(TrialChange::StepAdded(step_id));
    }

    pub(super) fn step_updated(&mut self, step_id: &StepId) {
        // 追加済み（未永続化）の Step は、保存時に現在の状態で INSERT される
        if !self.has_pending_step(step_id) {
            self.0.push(TrialChange::StepUpdated(step_id.clone()));
        }
    }

    pub(super) fn step_removed(&mut self, step_id: &StepId) {
        let was_added = self.0.contains(&TrialChange::StepAdded(step_id.clone()));
        // 削除 → 同じ ID で再追加 → 再削除、のように永続化済みの Step が履歴にある場合は、
        // 削除を残す
        let was_persisted =
            !was_added || self.0.contains(&TrialChange::StepRemoved(step_id.clone()));
        self.0.retain(|change| change.step_id() != Some(step_id));
        if was_persisted {
            self.0.push(TrialChange::StepRemoved(step_id.clone()));
        }
    }

    pub(super) fn parameter_added(&mut self, step_id: &StepId, parameter_id: ParameterId) {
        // 追加済み（未永続化）の Step の Parameter は、Step の INSERT と一緒に書かれる
        if !self.0.contains(&TrialChange::StepAdded(step_id.clone())) {
            self.0.push(TrialChange::ParameterAdded {
                step_id: step_id.clone(),
                parameter_id,
            });
        }
    }

    pub(super) fn parameter_updated(&mut self, step_id: &StepId, parameter_id: &ParameterId) {
        if !self.has_pending_parameter(step_id, parameter_id)
            && !self.0.contains(&TrialChange::StepAdded(step_id.clone()))
        {
            self.0.push(TrialChange::ParameterUpdated {
                step_id: step_id.clone(),
                parameter_id: parameter_id.clone(),
            });
        }
    }

    pub(super) fn parameter_removed(&mut self, step_id: &StepId, parameter_id: &ParameterId) {
        if self.0.contains(&TrialChange::StepAdded(step_id.clone())) {
            return;
        }
        let was_added = self.0.contains(&TrialChange::ParameterAdded {
            step_id: step_id.clone(),
            parameter_id: parameter_id.clone(),
        });
        self.0.retain(|change| {
            !matches!(change,
                TrialChange::ParameterAdded { parameter_id: id, .. }
                | TrialChange::ParameterUpdated { parameter_id: id, .. }
                if id == parameter_id)
        });
        if !was_added {
            self.0.push(TrialChange::ParameterRemoved {
                step_id: step_id.clone(),
                parameter_id: parameter_id.clone(),
            });
        }
    }

    fn has_pending_step(&self, step_id: &StepId) -> bool {
        self.0.contains(&TrialChange::StepAdded(step_id.clone()))
            || self.0.contains(&TrialChange::StepUpdated(step_id.clone()))
    }

    fn has_pending_parameter(&self, step_id: &StepId, parameter_id: &ParameterId) -> bool {
        self.0.contains(&TrialChange::ParameterAdded {
            step_id: step_id.clone(),
            parameter_id: parameter_id.clone(),
        }) || self.0.contains(&TrialChange::ParameterUpdated {
            step_id: step_id.clone(),
            parameter_id: parameter_id.clone(),
        })
    }
}
