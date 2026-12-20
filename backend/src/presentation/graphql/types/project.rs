use async_graphql::{InputObject, Object, ID};

use crate::domain::models::project::Project as DomainProject;

pub struct Project(pub DomainProject);

#[Object]
impl Project {
    async fn id(&self) -> ID {
        ID(self.0.id().0.to_string())
    }

    async fn name(&self) -> &str {
        self.0.name()
    }
}

impl From<DomainProject> for Project {
    fn from(project: DomainProject) -> Self {
        Self(project)
    }
}

#[derive(InputObject)]
pub struct CreateProjectInput {
    pub name: String,
}
