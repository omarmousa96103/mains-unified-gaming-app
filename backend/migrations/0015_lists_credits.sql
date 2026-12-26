-- Lists of games people make ("Games that made me cry"), like Letterboxd's lists.
CREATE TABLE game_lists (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title       text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 100),
    description text NOT NULL DEFAULT '' CHECK (char_length(description) <= 1000),
    ranked      boolean NOT NULL DEFAULT false,   -- show 1, 2, 3...
    private     boolean NOT NULL DEFAULT false,   -- only the owner sees it
    like_count  integer NOT NULL DEFAULT 0,
    deleted_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX game_lists_user_idx ON game_lists (user_id, updated_at DESC) WHERE deleted_at IS NULL;

CREATE TABLE game_list_items (
    list_id   uuid NOT NULL REFERENCES game_lists(id) ON DELETE CASCADE,
    game_id   uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    position  integer NOT NULL,
    PRIMARY KEY (list_id, game_id)
);
CREATE INDEX game_list_items_game_idx ON game_list_items (game_id);

CREATE TABLE game_list_likes (
    list_id  uuid NOT NULL REFERENCES game_lists(id) ON DELETE CASCADE,
    user_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (list_id, user_id)
);

ALTER TABLE reports DROP CONSTRAINT reports_target_type_check;
ALTER TABLE reports ADD CONSTRAINT reports_target_type_check CHECK (target_type IN ('post', 'comment', 'chat_message', 'user', 'review', 'list'));
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'follow', 'post_like', 'comment', 'message', 'friend_online', 'daily_rank', 'badge_won',
    'mod_approved', 'mod_rejected', 'mod_removed', 'content_removed', 'community_ban', 'review_like', 'list_like'));

-- May this person see the list? Private lists are the owner's alone; blocks work both ways.
CREATE FUNCTION can_see_list(viewer uuid, list uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM game_lists l JOIN users u ON u.id = l.user_id
        WHERE l.id = list AND l.deleted_at IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
          AND (l.user_id = viewer OR (NOT l.private AND NOT hidden_from(viewer, l.user_id, NULL))))
$$;

-- People who made a game: voice cast and crew.
CREATE TABLE game_people (
    game_id   uuid NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source    text NOT NULL CHECK (source IN ('rawg', 'wikidata')),
    kind      text NOT NULL CHECK (kind IN ('cast', 'crew')),
    name      text NOT NULL,
    role      text NOT NULL DEFAULT '',   -- the character, or the job
    position  integer NOT NULL,
    PRIMARY KEY (game_id, source, kind, name, role)
);

ALTER TABLE games
    ADD COLUMN developers     text[] NOT NULL DEFAULT '{}',
    ADD COLUMN publishers     text[] NOT NULL DEFAULT '{}',
    ADD COLUMN tags           text[] NOT NULL DEFAULT '{}',
    ADD COLUMN website        text,
    ADD COLUMN age_rating     text,
    ADD COLUMN playtime_hours integer,
    ADD COLUMN cast_at        timestamptz;   -- when Wikidata was last asked
-- Ask RAWG again: we now also keep the developer, publisher, website, tags and crew.
UPDATE games SET rawg_details_at = NULL;
CREATE INDEX games_genres_idx ON games USING gin (genres);
