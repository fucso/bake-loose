CREATE UNIQUE INDEX ON trial_reviews(trial_id, browser_id) WHERE user_id IS NULL;
