use crate::domain::models::image::{Image, ImageId, ImageTarget};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait ImageRepository: Send + Sync {
    /// 対象の画像の枚数を返す。対象が無い、または他人のものなら `None`。
    ///
    /// トランザクションの中で呼ぶ。終了するまで同じ対象への呼び出しは待たされるので、
    /// 返した枚数は `insert` して commit するまで変わらない
    async fn count_locking_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Option<usize>, RepositoryError>;

    async fn insert(&self, image: &Image) -> Result<(), RepositoryError>;

    /// 追加した順に返す
    async fn find_by_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Vec<Image>, RepositoryError>;

    async fn find_by_id(
        &self,
        id: &ImageId,
        owner_id: &UserId,
    ) -> Result<Option<Image>, RepositoryError>;

    /// 対象が無ければ `NotFound`
    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError>;

    /// 画像の実体を保存する。`*_content` はトランザクションに含まれず、`rollback` で戻らない
    async fn put_content(&self, id: &ImageId, bytes: Vec<u8>) -> Result<(), RepositoryError>;

    async fn content_url(&self, id: &ImageId) -> Result<String, RepositoryError>;

    /// 実体が無くても成功する
    async fn delete_content(&self, id: &ImageId) -> Result<(), RepositoryError>;
}
