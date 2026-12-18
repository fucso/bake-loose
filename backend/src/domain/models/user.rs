//! User ドメインモデル

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(pub Uuid);

impl UserId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for UserId {
    fn default() -> Self {
        Self::new()
    }
}

/// ユーザー（Firebase Authentication のアカウントに対応する）
///
/// 保存するのは識別子だけで、メールアドレスや表示名は持たない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    id: UserId,
    firebase_uid: String,
}

impl User {
    /// 新しいユーザーを作成する（ID は自動生成）
    pub fn new(firebase_uid: String) -> Self {
        Self {
            id: UserId::new(),
            firebase_uid,
        }
    }

    pub fn from_raw(id: UserId, firebase_uid: String) -> Self {
        Self { id, firebase_uid }
    }

    pub fn id(&self) -> &UserId {
        &self.id
    }

    pub fn firebase_uid(&self) -> &str {
        &self.firebase_uid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_generates_unique_ids() {
        let a = User::new("uid".to_string());
        let b = User::new("uid".to_string());
        assert_ne!(a.id(), b.id());
        assert_eq!(a.firebase_uid(), "uid");
    }
}
