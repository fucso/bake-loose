use crate::domain::models::user::UserId;
use crate::ports::user_repository::UserRepository;
use crate::ports::UnitOfWork;
use crate::use_case::user::save_user_if_absent;

#[derive(Debug)]
pub enum Error {
    Infrastructure(String),
}

fn infrastructure(e: impl std::fmt::Debug) -> Error {
    Error::Infrastructure(format!("{:?}", e))
}

pub async fn execute<U: UnitOfWork>(uow: &mut U, firebase_uid: &str) -> Result<UserId, Error> {
    if let Some(user_id) = uow
        .user_repository()
        .find_by_firebase_uid(firebase_uid)
        .await
        .map_err(infrastructure)?
    {
        return Ok(user_id);
    }

    uow.begin().await.map_err(infrastructure)?;
    save_user_if_absent(uow, &UserId::new(), firebase_uid)
        .await
        .map_err(infrastructure)?;
    uow.commit().await.map_err(infrastructure)?;

    // 同時に作られた場合は、先に保存された方が残る。作成後に引き直して、残った方を返す
    uow.user_repository()
        .find_by_firebase_uid(firebase_uid)
        .await
        .map_err(infrastructure)?
        .ok_or_else(|| Error::Infrastructure("user not found after save".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_case::test::MockUnitOfWork;

    #[tokio::test]
    async fn test_creates_user_when_absent() {
        let mut uow = MockUnitOfWork::default();

        let user_id = execute(&mut uow, "firebase-uid-1").await.unwrap();

        assert!(uow
            .user_repository()
            .find_by_firebase_uid("firebase-uid-1")
            .await
            .unwrap()
            .is_some_and(|stored| stored == user_id));
        assert_eq!(uow.commit_count(), 1);
    }

    #[tokio::test]
    async fn test_returns_same_user_on_second_call() {
        let mut uow = MockUnitOfWork::default();

        let first = execute(&mut uow, "firebase-uid-1").await.unwrap();
        let second = execute(&mut uow, "firebase-uid-1").await.unwrap();

        assert_eq!(first, second);
        assert_eq!(uow.commit_count(), 1);
    }

    #[tokio::test]
    async fn test_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        uow.fail_save();

        let result = execute(&mut uow, "firebase-uid-1").await;

        assert!(result.is_err());
        assert_eq!(uow.rollback_success_count(), 1);
    }
}
