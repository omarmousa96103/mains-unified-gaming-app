-- Moderation: applications to moderate a community, reports, and community bans.

CREATE TABLE mod_applications (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    community_id  uuid NOT NULL REFERENCES communities(id) ON DELETE CASCADE,
    user_id       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    cover_letter  text NOT NULL CHECK (char_length(cover_letter) BETWEEN 50 AND 3000),
    status        text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected', 'withdrawn')),
    reviewed_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    review_note   text,
    reviewed_at   timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now()
);
-- One open application per player per community.
CREATE UNIQUE INDEX mod_applications_one_pending ON mod_applications (community_id, user_id) WHERE status = 'pending';
CREATE INDEX mod_applications_status_idx ON mod_applications (status, created_at);

CREATE TABLE reports (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_type   text NOT NULL CHECK (target_type IN ('post', 'comment', 'chat_message', 'user')),
    target_id     uuid NOT NULL,
    -- The community it happened in (NULL for profile posts and player reports): decides which mods see it.
    community_id  uuid REFERENCES communities(id) ON DELETE CASCADE,
    reported_user uuid REFERENCES users(id) ON DELETE CASCADE,
    reason        text NOT NULL CHECK (reason IN ('spam', 'harassment', 'hate', 'sexual', 'violence', 'cheating', 'impersonation', 'underage', 'other')),
    details       text CHECK (char_length(details) <= 1000),
    status        text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'dismissed')),
    action        text,
    resolved_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    resolved_at   timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now()
);
-- The same player can't report the same thing twice while it's open.
CREATE UNIQUE INDEX reports_once ON reports (reporter_id, target_type, target_id) WHERE status = 'open';
CREATE INDEX reports_open_idx ON reports (status, community_id, created_at);

CREATE TABLE community_bans (
    community_id  uuid NOT NULL REFERENCES communities(id) ON DELETE CASCADE,
    user_id       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    banned_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    reason        text,
    until         timestamptz,            -- NULL = permanent
    created_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (community_id, user_id)
);

ALTER TABLE users ADD COLUMN ban_reason text;

-- Log of every moderation action, so decisions can be reviewed later.
CREATE TABLE mod_actions (
    id            bigserial PRIMARY KEY,
    actor_id      uuid REFERENCES users(id) ON DELETE SET NULL,
    action        text NOT NULL,
    community_id  uuid REFERENCES communities(id) ON DELETE SET NULL,
    target_user   uuid REFERENCES users(id) ON DELETE SET NULL,
    target_id     uuid,
    note          text,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE OR REPLACE FUNCTION is_community_banned(cid uuid, uid uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT 1 FROM community_bans WHERE community_id = cid AND user_id = uid AND (until IS NULL OR until > now()))
$$;

ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'follow', 'post_like', 'comment', 'message', 'friend_online', 'daily_rank', 'badge_won',
    'mod_approved', 'mod_rejected', 'content_removed', 'community_ban'));
