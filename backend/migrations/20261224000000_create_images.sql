-- images テーブルを作成する
-- Image は Trial か Step に付けた画像を表す。step_id が NULL の行は Trial の画像
-- 画像の中身はオブジェクトストレージに置き、キーは id から導く

CREATE TABLE images (
    id UUID PRIMARY KEY,
    trial_id UUID NOT NULL REFERENCES trials(id) ON DELETE CASCADE,
    step_id UUID REFERENCES steps(id) ON DELETE CASCADE,
    -- 追加した順。created_at は同時刻になり得るため、並び順には使わない
    seq BIGINT GENERATED ALWAYS AS IDENTITY,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE INDEX ON images(trial_id, step_id, seq);
