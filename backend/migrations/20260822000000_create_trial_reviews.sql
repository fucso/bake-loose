-- trial_reviews テーブルを作成する
-- 完成した Trial への星評価。user_id が NULL のものは未ログインの人のレビューで、browser_id で後から紐づけ・重複防止に使う
-- 制約・インデックスの名前は明示せず、PostgreSQL のデフォルト名に任せる

CREATE TABLE trial_reviews (
    id UUID PRIMARY KEY,
    trial_id UUID NOT NULL REFERENCES trials(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE RESTRICT,
    browser_id UUID NOT NULL,
    rating SMALLINT NOT NULL CHECK (rating BETWEEN 0 AND 5),
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

-- 1ユーザー1Trialに1件。同時に投稿されても1件にしかならないことをここで保証する（未ログインの行は対象外）
CREATE UNIQUE INDEX ON trial_reviews(trial_id, user_id) WHERE user_id IS NOT NULL;
