use async_trait::async_trait;
use sqlx::{PgPool, Postgres, Transaction};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::infrastructure::object_storage::S3ObjectStorage;
use crate::ports::error::RepositoryError;
use crate::ports::UnitOfWork;

use super::executor::PgExecutor;
use super::image_repo::PgImageRepository;
use super::project_repo::PgProjectRepository;
use super::trial_repo::PgTrialRepository;
use super::user_repo::PgUserRepository;

/// `begin()` を呼ばない場合は pool を直接使用する（読み取り専用向け）
pub struct PgUnitOfWork {
    pool: PgPool,
    object_storage: Arc<S3ObjectStorage>,
    tx: Option<Arc<Mutex<Transaction<'static, Postgres>>>>,
}

impl PgUnitOfWork {
    pub fn new(pool: PgPool, object_storage: Arc<S3ObjectStorage>) -> Self {
        Self {
            pool,
            object_storage,
            tx: None,
        }
    }

    fn executor(&self) -> PgExecutor {
        match &self.tx {
            Some(tx) => PgExecutor::from_transaction(tx.clone()),
            None => PgExecutor::from_pool(self.pool.clone()),
        }
    }
}

#[async_trait]
impl UnitOfWork for PgUnitOfWork {
    type ProjectRepo = PgProjectRepository;
    type TrialRepo = PgTrialRepository;
    type UserRepo = PgUserRepository;
    type ImageRepo = PgImageRepository;

    fn project_repository(&mut self) -> Self::ProjectRepo {
        PgProjectRepository::new(self.executor())
    }

    fn trial_repository(&mut self) -> Self::TrialRepo {
        PgTrialRepository::new(self.executor())
    }

    fn user_repository(&mut self) -> Self::UserRepo {
        PgUserRepository::new(self.executor())
    }

    fn image_repository(&mut self) -> Self::ImageRepo {
        PgImageRepository::new(self.executor(), self.object_storage.clone())
    }

    async fn begin(&mut self) -> Result<(), RepositoryError> {
        if self.tx.is_some() {
            return Err(RepositoryError::Internal {
                message: "Transaction already started".to_string(),
            });
        }

        let tx = self
            .pool
            .begin()
            .await
            .map_err(|e| RepositoryError::Internal {
                message: e.to_string(),
            })?;

        self.tx = Some(Arc::new(Mutex::new(tx)));
        Ok(())
    }

    async fn commit(&mut self) -> Result<(), RepositoryError> {
        let tx_arc = self.tx.take().ok_or_else(|| RepositoryError::Internal {
            message: "No transaction to commit".to_string(),
        })?;

        // この時点で他にこの Arc を参照しているリポジトリはないはず
        let tx = Arc::try_unwrap(tx_arc)
            .map_err(|_| RepositoryError::Internal {
                message: "Transaction is still in use".to_string(),
            })?
            .into_inner();

        tx.commit().await.map_err(|e| RepositoryError::Internal {
            message: e.to_string(),
        })
    }

    async fn rollback(&mut self) -> Result<(), RepositoryError> {
        let tx_arc = self.tx.take().ok_or_else(|| RepositoryError::Internal {
            message: "No transaction to rollback".to_string(),
        })?;

        let tx = Arc::try_unwrap(tx_arc)
            .map_err(|_| RepositoryError::Internal {
                message: "Transaction is still in use".to_string(),
            })?
            .into_inner();

        tx.rollback().await.map_err(|e| RepositoryError::Internal {
            message: e.to_string(),
        })
    }
}
