use async_graphql::{EmptySubscription, MergedObject, Schema};

use crate::presentation::graphql::mutation::image::ImageMutation;
use crate::presentation::graphql::mutation::project::ProjectMutation;
use crate::presentation::graphql::mutation::trial::TrialMutation;

use super::query::{ProjectQuery, TrialQuery};

#[derive(MergedObject, Default)]
pub struct QueryRoot(ProjectQuery, TrialQuery);

#[derive(MergedObject, Default)]
pub struct MutationRoot(ProjectMutation, TrialMutation, ImageMutation);

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn build_schema() -> AppSchema {
    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .finish()
}
