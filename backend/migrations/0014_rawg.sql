-- Game library from RAWG (rawg.io).
ALTER TABLE games
    ADD COLUMN rawg_id         bigint UNIQUE,
    ADD COLUMN rawg_slug       text,          -- for the link back to RAWG that their terms ask for
    ADD COLUMN rawg_details_at timestamptz;   -- when the description was fetched (one request per game)

-- Finds a game by its bare name ("marvelsspiderman2"), used to match games from linked accounts.
CREATE INDEX games_bare_title_idx ON games (regexp_replace(lower(title), '[^a-z0-9]', '', 'g'));
