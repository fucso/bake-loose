-- users テーブルを作成する
-- User は Firebase Authentication のアカウントに対応する。bake-loose は識別子だけを保存し、メール・表示名は保存しない

CREATE TABLE users (
    id UUID PRIMARY KEY,
    firebase_uid VARCHAR(128) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

-- Firebase のユーザー ID は 1 ユーザーに 1 件（名前は明示せず PostgreSQL のデフォルト名 users_firebase_uid_idx を使う）
CREATE UNIQUE INDEX ON users(firebase_uid);
