-- ログインしたときの紐づけが、ブラウザの未ログインのレビューを引くための索引（user_id が NULL の行だけ）

CREATE INDEX ON trial_reviews(browser_id) WHERE user_id IS NULL;
