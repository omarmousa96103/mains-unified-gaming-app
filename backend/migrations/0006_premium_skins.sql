-- Premium status and Premium skins.
-- Premium = a paid (or gifted) period that hasn't ended, or being a moderator or admin
-- (moderators get Premium free while they moderate).

ALTER TABLE users
    ADD COLUMN premium_until timestamptz,
    -- 'default' = the Mains violet look. 'cobalt' = PlayStation-style blue, 'jade' = Xbox-style green.
    -- Each skin has a dark and a light version; the dark/light/system choice stays in `theme`.
    ADD COLUMN skin text NOT NULL DEFAULT 'default' CHECK (skin IN ('default', 'cobalt', 'jade'));

CREATE OR REPLACE FUNCTION is_premium(uid uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM users u
        WHERE u.id = uid
          AND (u.premium_until > now()
               OR u.is_admin
               OR EXISTS (SELECT 1 FROM community_members m WHERE m.user_id = uid AND m.role IN ('moderator', 'admin')))
    )
$$;
