use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::step::StepId;
use super::trial::TrialId;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageId(pub Uuid);

impl ImageId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ImageId {
    fn default() -> Self {
        Self::new()
    }
}

/// 画像を付ける先
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageTarget {
    Trial(TrialId),
    Step(TrialId, StepId),
}

impl ImageTarget {
    pub fn trial_id(&self) -> &TrialId {
        match self {
            Self::Trial(trial_id) | Self::Step(trial_id, _) => trial_id,
        }
    }

    pub fn step_id(&self) -> Option<&StepId> {
        match self {
            Self::Trial(_) => None,
            Self::Step(_, step_id) => Some(step_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    id: ImageId,
    target: ImageTarget,
}

impl Image {
    pub fn new(target: ImageTarget) -> Self {
        Self {
            id: ImageId::new(),
            target,
        }
    }

    pub fn from_raw(id: ImageId, target: ImageTarget) -> Self {
        Self { id, target }
    }

    pub fn id(&self) -> &ImageId {
        &self.id
    }

    pub fn target(&self) -> &ImageTarget {
        &self.target
    }
}
