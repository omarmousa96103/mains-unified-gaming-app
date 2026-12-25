-- Failed logins (for rate limiting), notifications, and one-to-one direct messages.

CREATE TABLE login_failures (
    id          bigserial PRIMARY KEY,
    email       text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX login_failures_email_idx ON login_failures (email, created_at DESC);

CREATE TABLE notifications (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,   -- who receives it
    kind        text NOT NULL CHECK (kind IN ('follow', 'post_like', 'comment', 'message', 'friend_online', 'daily_rank', 'badge_won')),
    actor_id    uuid REFERENCES users(id) ON DELETE CASCADE,            -- who caused it
    post_id     uuid REFERENCES posts(id) ON DELETE CASCADE,
    data        jsonb NOT NULL DEFAULT '{}',
    read_at     timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notifications_user_idx ON notifications (user_id, created_at DESC);
CREATE INDEX notifications_unread_idx ON notifications (user_id) WHERE read_at IS NULL;

-- One-to-one conversations only (group conversation happens in community live chat).
CREATE TABLE conversations (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- The two members, smaller id first, so each pair has exactly one conversation.
    user_a           uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_b           uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    last_message_at  timestamptz NOT NULL DEFAULT now(),
    created_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (user_a < user_b),
    UNIQUE (user_a, user_b)
);

CREATE TABLE conversation_reads (
    conversation_id  uuid NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    user_id          uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    last_read_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (conversation_id, user_id)
);

CREATE TABLE messages (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    conversation_id  uuid NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    sender_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    body             text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    shared_post_id   uuid REFERENCES posts(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX messages_conversation_idx ON messages (conversation_id, created_at DESC);
