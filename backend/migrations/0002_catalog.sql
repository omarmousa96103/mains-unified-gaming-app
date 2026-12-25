-- Game catalog details imported from IGDB.

ALTER TABLE games
    ADD COLUMN summary             text,
    ADD COLUMN storyline           text,
    ADD COLUMN genres              text[] NOT NULL DEFAULT '{}',
    ADD COLUMN platform_names      text[] NOT NULL DEFAULT '{}',   -- every platform, e.g. "Nintendo Switch"
    ADD COLUMN user_rating         real,      -- IGDB players, 0–100
    ADD COLUMN user_rating_count   integer NOT NULL DEFAULT 0,
    ADD COLUMN critic_rating       real,      -- critics, 0–100
    ADD COLUMN critic_rating_count integer NOT NULL DEFAULT 0,
    ADD COLUMN total_rating        real,      -- blend of both
    ADD COLUMN total_rating_count  integer NOT NULL DEFAULT 0,   -- also used to rank search results
    ADD COLUMN igdb_updated_at     timestamptz;

CREATE INDEX games_popularity_idx ON games (total_rating_count DESC);

-- Maps our game to each store's own id (Steam app id, PlayStation Store id, Xbox id),
-- so imported playtime and trophies land on the right game.
CREATE TABLE game_platform_ids (
    game_id           uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform          text NOT NULL CHECK (platform IN ('psn', 'xbox', 'steam')),
    external_game_id  text NOT NULL,
    PRIMARY KEY (platform, external_game_id)
);
CREATE INDEX game_platform_ids_game_idx ON game_platform_ids (game_id);

-- Remembers how far the importer got, so it can continue where it stopped.
CREATE TABLE sync_state (
    key        text PRIMARY KEY,
    value      text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
