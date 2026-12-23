use async_graphql::dataloader::{DataLoader, NoCache};
use async_graphql::{EmptySubscription, MergedObject, Schema};
use sqlx::PgPool;

use crate::presentation::graphql::mutation::project::ProjectMutation;
use crate::presentation::graphql::mutation::trial::TrialMutation;

use super::loader::ReviewSummaryLoader;
use super::query::{ProjectQuery, TrialQuery};

#[derive(MergedObject, Default)]
pub struct QueryRoot(ProjectQuery, TrialQuery);

#[derive(MergedObject, Default)]
pub struct MutationRoot(ProjectMutation, TrialMutation);

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn build_schema(pool: PgPool) -> AppSchema {
    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .data(
        DataLoader::with_cache(
            ReviewSummaryLoader::new(pool.clone()),
            tokio::spawn,
            NoCache,
        )
        .max_batch_size(usize::MAX),
    )
    .data(pool)
    .finish()
}
