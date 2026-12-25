-- Monthly ladder badges (gold/silver/bronze per game and platform) and daily rank snapshots.

CREATE TABLE ladder_badges (
    id          bigserial PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id     uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform    text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    season      date NOT NULL,                 -- first day of the month the badge is for
    place       smallint NOT NULL CHECK (place BETWEEN 1 AND 3),
    minutes     integer NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, game_id, platform, season)
);
CREATE INDEX ladder_badges_user_idx ON ladder_badges (user_id, season DESC);

-- Which months have been handed out, so the job never awards a month twice.
CREATE TABLE awarded_seasons (
    season      date PRIMARY KEY,
    awarded_at  timestamptz NOT NULL DEFAULT now()
);

-- Yesterday's monthly rank, to tell players "you moved up 3 places".
CREATE TABLE ladder_rank_snapshots (
    user_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id   uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform  text NOT NULL,
    day       date NOT NULL,
    rank      integer NOT NULL,
    PRIMARY KEY (user_id, game_id, platform, day)
);

-- Daily rank updates can be turned off per player.
ALTER TABLE users ADD COLUMN notify_daily_rank boolean NOT NULL DEFAULT true;
