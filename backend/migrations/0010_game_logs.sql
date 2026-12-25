-- Game logs and reviews (like Letterboxd): log a game when you finish it, as a first
-- playthrough or a replay, with an optional rating and review. Reviews can be marked as
-- containing spoilers; those are hidden until the reader chooses to see them.

CREATE TABLE game_logs (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id       uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    playthrough   text NOT NULL CHECK (playthrough IN ('first', 'replay')),
    status        text NOT NULL DEFAULT 'completed' CHECK (status IN ('completed', 'dropped')),
    platform      text CHECK (platform IN ('psn', 'xbox', 'steam', 'switch', 'mobile', 'other')),
    rating        smallint CHECK (rating BETWEEN 1 AND 10),   -- half stars: 7 = 3.5 stars
    review        text CHECK (char_length(review) <= 5000),
    spoilers      boolean NOT NULL DEFAULT false,
    finished_on   date NOT NULL DEFAULT current_date,
    like_count    integer NOT NULL DEFAULT 0,
    deleted_at    timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX game_logs_game_idx ON game_logs (game_id, created_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX game_logs_user_idx ON game_logs (user_id, finished_on DESC) WHERE deleted_at IS NULL;

CREATE TABLE game_log_likes (
    log_id      uuid NOT NULL REFERENCES game_logs(id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (log_id, user_id)
);

-- Reviews can be reported, and likes on reviews send a notification.
ALTER TABLE reports DROP CONSTRAINT reports_target_type_check;
ALTER TABLE reports ADD CONSTRAINT reports_target_type_check CHECK (target_type IN ('post', 'comment', 'chat_message', 'user', 'review'));
ALTER TABLE notifications ADD COLUMN log_id uuid REFERENCES game_logs(id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'follow', 'post_like', 'comment', 'message', 'friend_online', 'daily_rank', 'badge_won',
    'mod_approved', 'mod_rejected', 'content_removed', 'community_ban', 'review_like'));
