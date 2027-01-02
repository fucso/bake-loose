use async_graphql::{Object, ID};
use chrono::{DateTime, FixedOffset};

use crate::use_case::shared_trial::SharedTrialView;

pub struct SharedTrial(pub SharedTrialView);

#[Object]
impl SharedTrial {
    async fn id(&self) -> ID {
        ID(self.0.trial.id().0.to_string())
    }

    async fn name(&self) -> Option<&str> {
        self.0.trial.name()
    }

    /// 完了日時（JST）
    async fn completed_at(&self) -> Option<DateTime<FixedOffset>> {
        self.0
            .trial
            .completed_at()
            .copied()
            .map(|d| d.into_fixed_offset())
    }

    /// 自分がつけた星（0〜5）。未レビューなら null で、星0とは区別する。
    /// 未ログインで、同じブラウザからログイン中につけた星があるときは、その値を返す
    /// （複数のユーザーの分があれば、最後に更新されたもの）
    async fn my_rating(&self) -> Option<i32> {
        self.0.standing.my_rating.map(i32::from)
    }

    /// false のとき、星をつけたり変更したりするにはログインが必要
    async fn can_review(&self) -> bool {
        !self.0.standing.requires_login
    }
}
