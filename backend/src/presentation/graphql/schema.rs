use async_graphql::{EmptySubscription, MergedObject, Schema};

use crate::presentation::graphql::mutation::project::ProjectMutation;
use crate::presentation::graphql::mutation::shared_trial::SharedTrialMutation;
use crate::presentation::graphql::mutation::trial::TrialMutation;

use super::query::{ProjectQuery, SharedTrialQuery, TrialQuery};

#[derive(MergedObject, Default)]
pub struct QueryRoot(ProjectQuery, TrialQuery, SharedTrialQuery);

#[derive(MergedObject, Default)]
pub struct MutationRoot(ProjectMutation, TrialMutation, SharedTrialMutation);

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn build_schema() -> AppSchema {
    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .finish()
}
