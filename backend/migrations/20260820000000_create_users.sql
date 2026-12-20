-- users テーブルを作成する

CREATE TABLE users (
    id UUID PRIMARY KEY,
    firebase_uid VARCHAR(128) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

-- 名前は PostgreSQL のデフォルト名 users_firebase_uid_idx になる
CREATE UNIQUE INDEX ON users(firebase_uid);
