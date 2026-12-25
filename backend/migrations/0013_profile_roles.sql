-- Roles players pick for themselves (the list of allowed ones lives in src/routes/roles.rs).
CREATE TABLE user_roles (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role    text NOT NULL,
    PRIMARY KEY (user_id, role)
);
-- When the current game started, as far as we saw it. Empty when we didn't see the start.
ALTER TABLE presence ADD COLUMN game_since timestamptz;
