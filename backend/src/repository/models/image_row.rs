use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::models::image::{Image, ImageId, ImageTarget};
use crate::domain::models::step::StepId;
use crate::domain::models::trial::TrialId;

#[derive(Debug, FromRow)]
pub struct ImageRow {
    pub id: Uuid,
    pub trial_id: Uuid,
    pub step_id: Option<Uuid>,
}

impl From<ImageRow> for Image {
    fn from(row: ImageRow) -> Self {
        let trial_id = TrialId(row.trial_id);
        let target = match row.step_id {
            Some(step_id) => ImageTarget::Step(trial_id, StepId(step_id)),
            None => ImageTarget::Trial(trial_id),
        };
        Image::from_raw(ImageId(row.id), target)
    }
}
