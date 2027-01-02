use std::collections::HashMap;

use async_trait::async_trait;

use crate::domain::models::accessor::{Accessor, BrowserId};
use crate::domain::models::trial::review_summary::ReviewTally;
use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::TrialReview;
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::trial_review_repository::{
    GuestSaveOutcome, ReviewerStanding, TrialReviewRepository,
};

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::TrialTallyRow;

const ENTITY: &str = "trial_review";

#[derive(Clone)]
pub struct PgTrialReviewRepository {
    executor: PgExecutor,
}

impl PgTrialReviewRepository {
    pub fn new(executor: PgExecutor) -> Self {
        Self { executor }
    }
}

impl PgTrialReviewRepository {
    async fn lock_browser(&self, browser_id: uuid::Uuid) -> Result<(), RepositoryError> {
        self.advisory_lock(format!("trial_reviews:browser:{browser_id}"))
            .await
    }

    /// ブラウザのロックを取った後で取る。取る順が一定なので、ロック同士が待ち合わない。
    async fn lock_user(&self, user_id: uuid::Uuid) -> Result<(), RepositoryError> {
        self.advisory_lock(format!("trial_reviews:user:{user_id}"))
            .await
    }

    /// 同じキーの書き込みを、トランザクションの終わりまで直列化する。
    /// READ COMMITTED では、文の実行中にコミットされた行は同じ文から見えない。
    /// ロックを取った後の文は新しいスナップショットで始まるので、先に書き込んだ側の行が見える。
    async fn advisory_lock(&self, key: String) -> Result<(), RepositoryError> {
        let query = sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))").bind(key);
        self.executor
            .execute(query)
            .await
            .map(|_| ())
            .map_err(|e| map_sqlx_error(e, ENTITY))
    }
}

#[async_trait]
impl TrialReviewRepository for PgTrialReviewRepository {
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError> {
        // 未ログインの行は部分ユニークインデックスの対象外なので、user_id がある行だけが ON CONFLICT に当たる
        self.lock_browser(review.browser_id().0).await?;
        if let Some(user_id) = review.user_id() {
            self.lock_user(user_id.0).await?;
        }
        let query = sqlx::query(
            r#"
            INSERT INTO trial_reviews (id, trial_id, user_id, browser_id, rating)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (trial_id, user_id) WHERE user_id IS NOT NULL
            DO UPDATE SET rating = EXCLUDED.rating,
                          updated_at = NOW()
            "#,
        )
        .bind(review.id().0)
        .bind(review.trial_id().0)
        .bind(review.user_id().map(|id| id.0))
        .bind(review.browser_id().0)
        .bind(i16::from(review.rating()));

        self.executor
            .execute(query)
            .await
            .map(|_| ())
            .map_err(|e| map_sqlx_error(e, ENTITY))
    }

    async fn save_guest(&self, review: &TrialReview) -> Result<GuestSaveOutcome, RepositoryError> {
        self.lock_browser(review.browser_id().0).await?;
        let query = sqlx::query(
            r#"
            INSERT INTO trial_reviews (id, trial_id, user_id, browser_id, rating)
            SELECT $1, $2, NULL, $3, $4
            WHERE NOT EXISTS (
                SELECT 1 FROM trial_reviews
                WHERE trial_id = $2 AND browser_id = $3 AND user_id IS NOT NULL
            )
            ON CONFLICT (trial_id, browser_id) WHERE user_id IS NULL
            DO UPDATE SET rating = EXCLUDED.rating, updated_at = NOW()
            "#,
        )
        .bind(review.id().0)
        .bind(review.trial_id().0)
        .bind(review.browser_id().0)
        .bind(i16::from(review.rating()));

        let result = self
            .executor
            .execute(query)
            .await
            .map_err(|e| map_sqlx_error(e, ENTITY))?;

        Ok(if result.rows_affected() == 0 {
            GuestSaveOutcome::BlockedByLoggedInReview
        } else {
            GuestSaveOutcome::Saved
        })
    }

    async fn has_guest_reviews_from_browser(
        &self,
        browser_id: &BrowserId,
    ) -> Result<bool, RepositoryError> {
        let query = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM trial_reviews WHERE browser_id = $1 AND user_id IS NULL)",
        )
        .bind(browser_id.0);
        self.executor
            .fetch_one_scalar(query)
            .await
            .map_err(|e| map_sqlx_error(e, ENTITY))
    }

    async fn claim_guest_reviews(
        &self,
        browser_id: &BrowserId,
        user_id: &UserId,
    ) -> Result<(), RepositoryError> {
        self.lock_browser(browser_id.0).await?;
        self.lock_user(user_id.0).await?;

        let drop_duplicates = sqlx::query(
            r#"
            DELETE FROM trial_reviews guest
            WHERE guest.browser_id = $1 AND guest.user_id IS NULL
              AND EXISTS (
                  SELECT 1 FROM trial_reviews owned
                  WHERE owned.trial_id = guest.trial_id AND owned.user_id = $2
              )
            "#,
        )
        .bind(browser_id.0)
        .bind(user_id.0);
        self.executor
            .execute(drop_duplicates)
            .await
            .map_err(|e| map_sqlx_error(e, ENTITY))?;

        let claim = sqlx::query(
            r#"
            UPDATE trial_reviews
            SET user_id = $2, updated_at = NOW()
            WHERE browser_id = $1 AND user_id IS NULL
            "#,
        )
        .bind(browser_id.0)
        .bind(user_id.0);
        self.executor
            .execute(claim)
            .await
            .map(|_| ())
            .map_err(|e| map_sqlx_error(e, ENTITY))
    }

    async fn standing(
        &self,
        trial_id: &TrialId,
        accessor: &Accessor,
    ) -> Result<ReviewerStanding, RepositoryError> {
        match accessor.user_id() {
            Some(user_id) => {
                let query = sqlx::query_as::<_, (i16,)>(
                    "SELECT rating FROM trial_reviews WHERE trial_id = $1 AND user_id = $2",
                )
                .bind(trial_id.0)
                .bind(user_id.0);
                let row = self
                    .executor
                    .fetch_optional(query)
                    .await
                    .map_err(|e| map_sqlx_error(e, ENTITY))?;
                Ok(ReviewerStanding {
                    my_rating: row.map(|(rating,)| rating as u8),
                    requires_login: false,
                })
            }
            // ブラウザIDが無いと `browser_id = NULL` はどの行にも一致せず、レビューなしになる
            None => {
                // ログイン中のレビューがあればそれを、複数のユーザーの分があれば最後に更新されたものを選ぶ
                let query = sqlx::query_as::<_, (bool, i16)>(
                    r#"
                    SELECT user_id IS NOT NULL, rating
                    FROM trial_reviews
                    WHERE trial_id = $1 AND browser_id = $2
                    ORDER BY user_id IS NOT NULL DESC, updated_at DESC
                    LIMIT 1
                    "#,
                )
                .bind(trial_id.0)
                .bind(accessor.browser_id().map(|id| id.0));
                let row = self
                    .executor
                    .fetch_optional(query)
                    .await
                    .map_err(|e| map_sqlx_error(e, ENTITY))?;
                Ok(ReviewerStanding {
                    my_rating: row.map(|(_, rating)| rating as u8),
                    requires_login: row.is_some_and(|(logged_in, _)| logged_in),
                })
            }
        }
    }

    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<HashMap<TrialId, ReviewTally>, RepositoryError> {
        let ids: Vec<uuid::Uuid> = trial_ids.iter().map(|id| id.0).collect();
        let query = sqlx::query_as::<_, TrialTallyRow>(
            r#"
            SELECT trial_reviews.trial_id,
                   MAX(trial_reviews.rating) FILTER (WHERE trial_reviews.user_id = $2) AS my_rating,
                   COUNT(*) FILTER (WHERE trial_reviews.user_id IS DISTINCT FROM $2) AS others_count,
                   COALESCE(SUM(trial_reviews.rating) FILTER (WHERE trial_reviews.user_id IS DISTINCT FROM $2), 0)::BIGINT AS others_rating_sum
            FROM trial_reviews
            JOIN trials ON trials.id = trial_reviews.trial_id
            JOIN projects ON projects.id = trials.project_id
            WHERE trial_reviews.trial_id = ANY($1) AND projects.owner_id = $2
            GROUP BY trial_reviews.trial_id
            "#,
        )
        .bind(ids)
        .bind(owner_id.0);

        let rows = self
            .executor
            .fetch_all(query)
            .await
            .map_err(|e| map_sqlx_error(e, ENTITY))?;

        Ok(rows
            .iter()
            .map(|row| (TrialId(row.trial_id), ReviewTally::from(row)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::accessor::BrowserId;
    use crate::repository::test_support::{insert_project_owned_by, insert_user, test_owner};
    use sqlx::PgPool;
    use uuid::Uuid;

    async fn insert_trial(pool: &PgPool, owner: &UserId) -> TrialId {
        let project_id = Uuid::new_v4();
        insert_project_owned_by(pool, project_id, owner).await;
        let trial_id = Uuid::new_v4();
        sqlx::query("INSERT INTO trials (id, project_id, status) VALUES ($1, $2, 'completed')")
            .bind(trial_id)
            .bind(project_id)
            .execute(pool)
            .await
            .unwrap();
        TrialId(trial_id)
    }

    fn repo(pool: &PgPool) -> PgTrialReviewRepository {
        PgTrialReviewRepository::new(PgExecutor::from_pool(pool.clone()))
    }

    fn review(trial_id: &TrialId, user: Option<&UserId>, rating: u8) -> TrialReview {
        TrialReview::new(
            trial_id.clone(),
            user.cloned(),
            BrowserId(Uuid::new_v4()),
            rating,
        )
    }

    async fn count(pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM trial_reviews")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_overwrites_rating_for_same_user_and_trial(pool: PgPool) {
        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;
        let repo = repo(&pool);

        repo.save(&review(&trial_id, Some(&owner), 2))
            .await
            .unwrap();
        repo.save(&review(&trial_id, Some(&owner), 5))
            .await
            .unwrap();

        assert_eq!(count(&pool).await, 1);
        let tally = repo
            .tally_by_trials(std::slice::from_ref(&trial_id), &owner)
            .await
            .unwrap();
        assert_eq!(tally[&trial_id].my_rating, Some(5));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_allows_multiple_anonymous_reviews(pool: PgPool) {
        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;
        let repo = repo(&pool);

        repo.save(&review(&trial_id, None, 3)).await.unwrap();
        repo.save(&review(&trial_id, None, 4)).await.unwrap();

        assert_eq!(count(&pool).await, 2);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_concurrent_saves_leave_one_review(pool: PgPool) {
        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;

        let handles: Vec<_> = (0..8)
            .map(|i| {
                let repo = repo(&pool);
                let review = review(&trial_id, Some(&owner), (i % 6) as u8);
                tokio::spawn(async move { repo.save(&review).await })
            })
            .collect();
        for handle in handles {
            handle.await.unwrap().unwrap();
        }

        assert_eq!(count(&pool).await, 1);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_logged_in_overwrite_keeps_the_first_browser(pool: PgPool) {
        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;
        let first = BrowserId(Uuid::new_v4());
        let repo = repo(&pool);

        for browser in [first, BrowserId(Uuid::new_v4())] {
            let review = TrialReview::new(trial_id.clone(), Some(owner.clone()), browser, 4);
            repo.save(&review).await.unwrap();
        }

        let guest = TrialReview::new(trial_id.clone(), None, first, 1);
        assert_eq!(
            repo.save_guest(&guest).await.unwrap(),
            GuestSaveOutcome::BlockedByLoggedInReview
        );
    }

    /// ログイン中の保存がコミットされる前に始まった未ログインの保存は、コミットを待って拒否される
    #[sqlx::test(migrations = "./migrations")]
    async fn test_guest_save_waits_for_concurrent_logged_in_save(pool: PgPool) {
        use std::sync::Arc;
        use tokio::sync::Mutex;

        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;
        let browser = BrowserId(Uuid::new_v4());
        let logged_in = TrialReview::new(trial_id.clone(), Some(owner.clone()), browser, 4);
        let guest = TrialReview::new(trial_id.clone(), None, browser, 1);

        let tx = Arc::new(Mutex::new(pool.begin().await.unwrap()));
        PgTrialReviewRepository::new(PgExecutor::from_transaction(tx.clone()))
            .save(&logged_in)
            .await
            .unwrap();

        let guest_repo = repo(&pool);
        let guest_save = tokio::spawn(async move { guest_repo.save_guest(&guest).await });
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert!(!guest_save.is_finished(), "ロックを待たずに保存が進んだ");

        Arc::try_unwrap(tx)
            .ok()
            .unwrap()
            .into_inner()
            .commit()
            .await
            .unwrap();

        assert_eq!(
            guest_save.await.unwrap().unwrap(),
            GuestSaveOutcome::BlockedByLoggedInReview
        );
        assert_eq!(count(&pool).await, 1);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_guest_standing_shows_the_latest_logged_in_rating_of_the_browser(pool: PgPool) {
        let owner = test_owner();
        let other_user = UserId::new();
        insert_user(&pool, &other_user).await;
        let trial_id = insert_trial(&pool, &owner).await;
        let browser = BrowserId(Uuid::new_v4());
        let repo = repo(&pool);

        for (user, rating) in [(&owner, 2), (&other_user, 3), (&owner, 4)] {
            let review = TrialReview::new(trial_id.clone(), Some(user.clone()), browser, rating);
            repo.save(&review).await.unwrap();
        }

        let standing = repo
            .standing(&trial_id, &Accessor::guest(Some(browser)))
            .await
            .unwrap();
        assert_eq!(
            standing,
            ReviewerStanding {
                my_rating: Some(4),
                requires_login: true
            }
        );
    }

    /// 紐づけるレビューの数に比例してロックを取ると、PostgreSQL の共有メモリのロック表が尽きる
    #[sqlx::test(migrations = "./migrations")]
    async fn test_claim_links_thousands_of_guest_reviews(pool: PgPool) {
        let owner = test_owner();
        let project_id = Uuid::new_v4();
        insert_project_owned_by(&pool, project_id, &owner).await;
        let browser = BrowserId(Uuid::new_v4());
        sqlx::query(
            "INSERT INTO trials (id, project_id, status) SELECT gen_random_uuid(), $1, 'completed' FROM generate_series(1, 4000)",
        )
        .bind(project_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO trial_reviews (id, trial_id, user_id, browser_id, rating) SELECT gen_random_uuid(), id, NULL, $1, 3 FROM trials",
        )
        .bind(browser.0)
        .execute(&pool)
        .await
        .unwrap();

        repo(&pool)
            .claim_guest_reviews(&browser, &owner)
            .await
            .unwrap();

        let linked: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM trial_reviews WHERE user_id = $1")
                .bind(owner.0)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(linked, 4000);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_returns_not_found_for_missing_trial(pool: PgPool) {
        let owner = test_owner();
        insert_user(&pool, &owner).await;

        let result = repo(&pool)
            .save(&review(&TrialId(Uuid::new_v4()), Some(&owner), 3))
            .await;

        assert!(matches!(result, Err(RepositoryError::NotFound { .. })));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_deleting_trial_deletes_reviews(pool: PgPool) {
        let owner = test_owner();
        let trial_id = insert_trial(&pool, &owner).await;
        repo(&pool)
            .save(&review(&trial_id, Some(&owner), 3))
            .await
            .unwrap();

        sqlx::query("DELETE FROM trials WHERE id = $1")
            .bind(trial_id.0)
            .execute(&pool)
            .await
            .unwrap();

        assert_eq!(count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_tally_separates_own_and_others_and_scopes_to_owner(pool: PgPool) {
        let owner = test_owner();
        let other_user = UserId::new();
        insert_user(&pool, &other_user).await;
        let trial_id = insert_trial(&pool, &owner).await;
        let repo = repo(&pool);
        repo.save(&review(&trial_id, Some(&owner), 5))
            .await
            .unwrap();
        repo.save(&review(&trial_id, Some(&other_user), 3))
            .await
            .unwrap();
        repo.save(&review(&trial_id, None, 1)).await.unwrap();

        let tally = repo
            .tally_by_trials(std::slice::from_ref(&trial_id), &owner)
            .await
            .unwrap();
        assert_eq!(
            tally[&trial_id],
            ReviewTally {
                my_rating: Some(5),
                others_count: 2,
                others_rating_sum: 4
            }
        );

        let hidden = repo
            .tally_by_trials(&[trial_id], &UserId::new())
            .await
            .unwrap();
        assert!(hidden.is_empty());
    }
}
