-- projects に所有者（users）を持たせ、名前の重複禁止を所有者ごとにする
-- 既存データは開発データだけのため捨てる（所有者を決められないので NOT NULL で追加するために先に空にする）
-- trials 以下は projects への外部キーで連なるため、CASCADE でまとめて空になる
-- 外部キー・インデックスの名前は明示せず、PostgreSQL のデフォルト名（projects_owner_id_fkey / projects_owner_id_name_idx）に任せる

TRUNCATE TABLE projects CASCADE;

ALTER TABLE projects
    ADD COLUMN owner_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT;

DROP INDEX projects_name_idx;

-- 所有者ごとの一覧取得の検索にも使う（owner_id が先頭）
CREATE UNIQUE INDEX ON projects(owner_id, name);
