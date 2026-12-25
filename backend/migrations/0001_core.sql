-- Mains: core tables for the first slice (accounts, games, Top 4, communities, follows).
-- Later migrations add posts, chat, DMs, platform links, stats, ladders and the rest of the data model.

CREATE TABLE users (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    username              text NOT NULL UNIQUE CHECK (username ~ '^[a-z0-9_]{3,20}$'),
    display_name          text NOT NULL,
    email                 text NOT NULL UNIQUE,
    password_hash         text,                       -- NULL for Google/Apple-only accounts
    avatar_url            text,
    bio                   text NOT NULL DEFAULT '' CHECK (char_length(bio) <= 300),
    birth_date            date NOT NULL,              -- private: never returned to other users
    pronouns              text,
    gender                text,
    show_gender           boolean NOT NULL DEFAULT false,
    dm_privacy            text NOT NULL DEFAULT 'people_i_follow'
                          CHECK (dm_privacy IN ('everyone', 'people_i_follow', 'friends')),
    activity_visibility   text NOT NULL DEFAULT 'followers'
                          CHECK (activity_visibility IN ('everyone', 'followers', 'friends', 'nobody')),
    theme                 text NOT NULL DEFAULT 'system'
                          CHECK (theme IN ('system', 'dark', 'light', 'custom')),
    is_admin              boolean NOT NULL DEFAULT false,
    email_verified_at     timestamptz,
    onboarding_completed_at timestamptz,
    deletion_requested_at timestamptz,
    banned_at             timestamptz,
    created_at            timestamptz NOT NULL DEFAULT now()
);

-- Website sessions. We store only a SHA-256 hash of the cookie value.
CREATE TABLE sessions (
    token_hash  text PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    user_agent  text
);
CREATE INDEX sessions_user_idx ON sessions (user_id);

CREATE TABLE games (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    igdb_id       bigint UNIQUE,
    title         text NOT NULL,
    slug          text NOT NULL UNIQUE,
    cover_url     text,
    release_date  date,
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX games_title_search_idx ON games (lower(title) text_pattern_ops);

-- Which platforms a game is on. Decides which ladders exist.
CREATE TABLE game_platforms (
    game_id   uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform  text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    PRIMARY KEY (game_id, platform)
);

CREATE TABLE communities (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    game_id       uuid NOT NULL UNIQUE REFERENCES games(id) ON DELETE CASCADE,
    about         text NOT NULL DEFAULT '',
    member_count  integer NOT NULL DEFAULT 0,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE community_members (
    community_id  uuid NOT NULL REFERENCES communities(id) ON DELETE CASCADE,
    user_id       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role          text NOT NULL DEFAULT 'member' CHECK (role IN ('member', 'moderator', 'admin')),
    source        text NOT NULL CHECK (source IN ('top4', 'manual')),
    joined_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (community_id, user_id)
);
CREATE INDEX community_members_user_idx ON community_members (user_id);

CREATE TABLE top_games (
    user_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    position  smallint NOT NULL CHECK (position BETWEEN 1 AND 4),
    game_id   uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, position),
    UNIQUE (user_id, game_id)
);

CREATE TABLE follows (
    follower_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    followee_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (follower_id, followee_id),
    CHECK (follower_id <> followee_id)
);
CREATE INDEX follows_followee_idx ON follows (followee_id);

CREATE TABLE blocks (
    blocker_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id)
);
