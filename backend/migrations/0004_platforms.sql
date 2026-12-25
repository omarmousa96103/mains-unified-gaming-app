-- Linked accounts (Steam first; PSN and Xbox next), verified stats and play sessions.

CREATE TABLE platform_accounts (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform          text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    external_id       text NOT NULL,           -- SteamID64, PSN account id, XUID
    gamertag          text,
    avatar_url        text,
    show_publicly     boolean NOT NULL DEFAULT false,
    link_method       text NOT NULL CHECK (link_method IN ('oauth', 'openid', 'psn_signin', 'about_me_code')),
    access_token      bytea,                   -- encrypted; never stored in plain text
    refresh_token     bytea,
    token_expires_at  timestamptz,
    last_synced_at    timestamptz,
    last_sync_error   text,
    created_at        timestamptz NOT NULL DEFAULT now(),
    UNIQUE (platform, external_id),
    UNIQUE (user_id, platform)
);

-- One row per player per game: the library, log and review, plus verified totals.
CREATE TABLE user_games (
    user_id          uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id          uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    status           text CHECK (status IN ('playing', 'finished', 'dropped', 'backlog')),
    rating           smallint CHECK (rating BETWEEN 1 AND 10),
    review           text CHECK (char_length(review) <= 5000),
    manual_hours     numeric(8, 1),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, game_id)
);

-- Verified stats per platform (a player can own a game on Steam and PS5).
CREATE TABLE platform_game_stats (
    user_id          uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id          uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform         text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    minutes_played   integer NOT NULL DEFAULT 0,
    trophies_earned  integer NOT NULL DEFAULT 0,
    trophies_total   integer NOT NULL DEFAULT 0,
    last_played_at   timestamptz,
    updated_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, game_id, platform)
);
CREATE INDEX pgs_ladder_idx ON platform_game_stats (game_id, platform, minutes_played DESC);

-- Each sync's numbers: history, and a way to spot impossible jumps.
CREATE TABLE stat_snapshots (
    id                   bigserial PRIMARY KEY,
    platform_account_id  uuid NOT NULL REFERENCES platform_accounts(id) ON DELETE CASCADE,
    game_id              uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    minutes_played       integer NOT NULL,
    trophies_earned      integer NOT NULL,
    synced_at            timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX stat_snapshots_idx ON stat_snapshots (platform_account_id, game_id, synced_at DESC);

-- Playtime between two syncs. Monthly ladders and "played 2h, 40 min ago" come from here.
CREATE TABLE play_sessions (
    id          bigserial PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id     uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform    text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    minutes     integer NOT NULL CHECK (minutes > 0),
    ended_at    timestamptz NOT NULL DEFAULT now(),
    suspicious  boolean NOT NULL DEFAULT false   -- e.g. more minutes than time passed
);
CREATE INDEX play_sessions_ladder_idx ON play_sessions (game_id, platform, ended_at);
CREATE INDEX play_sessions_user_idx ON play_sessions (user_id, ended_at DESC);
