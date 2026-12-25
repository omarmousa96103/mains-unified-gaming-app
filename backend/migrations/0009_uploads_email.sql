-- Uploaded pictures, banners and posters; email confirmation and password reset tokens.

ALTER TABLE users ADD COLUMN banner_url text;
ALTER TABLE top_games ADD COLUMN poster_url text;   -- Premium: custom poster for a Top 4 game

CREATE TABLE uploads (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose     text NOT NULL CHECK (purpose IN ('avatar', 'banner', 'post', 'poster')),
    storage_key text NOT NULL,
    url         text NOT NULL,
    content_type text NOT NULL,
    bytes       integer NOT NULL,
    width       integer NOT NULL,
    height      integer NOT NULL,
    used_at     timestamptz,          -- set when attached to a profile, post or poster
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX uploads_unused_idx ON uploads (created_at) WHERE used_at IS NULL;

CREATE TABLE email_tokens (
    token_hash  text PRIMARY KEY,                  -- SHA-256 of the token in the link
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose     text NOT NULL CHECK (purpose IN ('verify', 'reset')),
    expires_at  timestamptz NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX email_tokens_user_idx ON email_tokens (user_id, purpose, created_at DESC);
