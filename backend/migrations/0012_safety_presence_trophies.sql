-- Blocking rules in one place, monthly trophies, online status, video clips, shared posts.

-- Should `viewer` not see `author`'s content? True when the viewer blocked them, or they blocked the
-- viewer. The second case doesn't apply to the admin or to moderators of that community, so nobody
-- can hide rule-breaking by blocking the people who handle it.
CREATE OR REPLACE FUNCTION hidden_from(viewer uuid, author uuid, community uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = viewer AND blocked_id = author)
        OR (EXISTS (SELECT 1 FROM blocks WHERE blocker_id = author AND blocked_id = viewer)
            AND NOT COALESCE((SELECT is_admin FROM users WHERE id = viewer), false)
            AND NOT EXISTS (SELECT 1 FROM community_members WHERE community_id = community AND user_id = viewer
                              AND role IN ('moderator', 'admin')))
$$;

-- May `viewer` (nil for visitors) see this post at all? Used for liking, commenting, sharing and opening it.
CREATE OR REPLACE FUNCTION can_see_post(viewer uuid, post uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM posts p JOIN users u ON u.id = p.author_id
        WHERE p.id = post AND p.deleted_at IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
          AND NOT hidden_from(viewer, p.author_id, p.community_id)
          AND (p.visibility = 'public' OR p.author_id = viewer
               OR EXISTS (SELECT 1 FROM follows f WHERE f.follower_id = viewer AND f.followee_id = p.author_id)))
$$;
CREATE INDEX IF NOT EXISTS blocks_blocked_idx ON blocks (blocked_id);

-- Trophies earned between two syncs. Monthly trophy ladders add these up.
CREATE TABLE trophy_gains (
    id          bigserial PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id     uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform    text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    trophies    integer NOT NULL CHECK (trophies > 0),
    earned_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX trophy_gains_ladder_idx ON trophy_gains (game_id, platform, earned_at);

-- Who is online right now, per linked platform.
CREATE TABLE presence (
    platform_account_id  uuid PRIMARY KEY REFERENCES platform_accounts(id) ON DELETE CASCADE,
    online               boolean NOT NULL,
    game_name            text,
    checked_at           timestamptz NOT NULL DEFAULT now(),
    notified_at          timestamptz        -- last time friends were told
);
ALTER TABLE users ADD COLUMN notify_friend_online boolean NOT NULL DEFAULT true;

ALTER TABLE uploads DROP CONSTRAINT uploads_purpose_check;
ALTER TABLE uploads ADD CONSTRAINT uploads_purpose_check CHECK (purpose IN ('avatar', 'banner', 'post', 'poster', 'clip'));

-- A shared post can be sent without extra words.
ALTER TABLE messages DROP CONSTRAINT messages_body_check;
ALTER TABLE messages ADD CONSTRAINT messages_body_check CHECK (char_length(body) <= 2000);

ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'follow', 'post_like', 'comment', 'message', 'friend_online', 'daily_rank', 'badge_won',
    'mod_approved', 'mod_rejected', 'mod_removed', 'content_removed', 'community_ban', 'review_like'));

-- When a sync last worked. Impossible playtime is judged against this, so a platform outage
-- doesn't make honest playtime look suspicious.
ALTER TABLE platform_accounts ADD COLUMN last_success_at timestamptz;
UPDATE platform_accounts SET last_success_at = last_synced_at WHERE last_sync_error IS NULL;

-- Linking a different account on the same platform starts from zero. Without this, someone could link
-- a small account, then a big one, and have the difference count as playtime this month.
CREATE FUNCTION reset_stats_on_relink() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM platform_game_stats WHERE user_id = OLD.user_id AND platform = OLD.platform;
    DELETE FROM play_sessions WHERE user_id = OLD.user_id AND platform = OLD.platform;
    DELETE FROM trophy_gains WHERE user_id = OLD.user_id AND platform = OLD.platform;
    DELETE FROM presence WHERE platform_account_id = OLD.id;
    NEW.last_success_at := NULL;
    NEW.created_at := now();
    RETURN NEW;
END $$;
CREATE TRIGGER platform_accounts_relink BEFORE UPDATE OF external_id ON platform_accounts
    FOR EACH ROW WHEN (OLD.external_id IS DISTINCT FROM NEW.external_id) EXECUTE FUNCTION reset_stats_on_relink();

-- May `viewer` see `target`'s gaming activity (sessions, online status)? Under 18: friends only.
CREATE FUNCTION can_see_activity(viewer uuid, target uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM users u
        CROSS JOIN LATERAL (SELECT EXISTS (SELECT 1 FROM follows WHERE follower_id = viewer AND followee_id = u.id) AS follows_them,
                                   EXISTS (SELECT 1 FROM follows WHERE follower_id = u.id AND followee_id = viewer) AS follows_back) f
        WHERE u.id = target AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
          AND (u.id = viewer OR (
               NOT hidden_from(viewer, u.id, NULL) AND u.activity_visibility <> 'nobody'
               AND CASE WHEN u.birth_date > current_date - interval '18 years' OR u.activity_visibility = 'friends'
                            THEN f.follows_them AND f.follows_back
                        WHEN u.activity_visibility = 'followers' THEN f.follows_them
                        ELSE true END)))
$$;
