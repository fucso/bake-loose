-- テスト用ユーザー（tests/graphql/schema.rs の USER_A）とそのプロジェクト
INSERT INTO users (id, firebase_uid, created_at)
VALUES ('aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa', 'firebase-uid-a', NOW())
ON CONFLICT DO NOTHING;

INSERT INTO projects (id, owner_id, name, created_at, updated_at)
VALUES
    ('11111111-1111-1111-1111-111111111111', 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa', 'Test Project 1', NOW(), NOW()),
    ('22222222-2222-2222-2222-222222222222', 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa', 'Test Project 2', NOW(), NOW());
