pub mod add_image;
pub mod list_images;
pub mod remove_image;

use crate::domain::models::image::Image;
use crate::ports::{ImageStorage, RepositoryError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageWithUrl {
    pub image: Image,
    pub url: String,
}

async fn with_url<S: ImageStorage + ?Sized>(
    storage: &S,
    image: Image,
) -> Result<ImageWithUrl, RepositoryError> {
    let url = storage.url(image.id()).await?;
    Ok(ImageWithUrl { image, url })
}

#[cfg(test)]
mod test_support {
    use crate::domain::models::step::{Step, StepId};
    use crate::domain::models::trial::{Trial, TrialId};
    use crate::ports::trial_repository::TrialRepository;
    use crate::ports::UnitOfWork;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    pub async fn seed_completed_trial(uow: &mut MockUnitOfWork) -> (TrialId, StepId) {
        let project_id = uow.seed_project(&test_owner()).await;
        let mut trial = Trial::new(project_id, None, None);
        let step = Step::new(trial.id().clone(), "焼成".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);
        trial
            .update_step(&step_id, |step| Ok(step.complete(None)))
            .unwrap();
        trial.complete(None);
        uow.trial_repository().save(&trial).await.unwrap();
        (trial.id().clone(), step_id)
    }
}
