-- PlayStation token expiry (for the re-link reminder), pending verification codes for
-- "About Me" (PSN) and bio (Xbox) linking, and competitive stats.

ALTER TABLE platform_accounts ADD COLUMN refresh_expires_at timestamptz;
ALTER TABLE platform_accounts DROP CONSTRAINT platform_accounts_link_method_check;
ALTER TABLE platform_accounts ADD CONSTRAINT platform_accounts_link_method_check
    CHECK (link_method IN ('oauth', 'openid', 'psn_signin', 'about_me_code', 'bio_code'));

-- "Put MAINS-7K2QX in your About Me / bio, then press Verify." One open code per player per platform.
CREATE TABLE link_codes (
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform    text NOT NULL CHECK (platform IN ('psn', 'xbox')),
    handle      text NOT NULL,        -- the online ID / gamertag they say is theirs
    code        text NOT NULL,
    expires_at  timestamptz NOT NULL,
    PRIMARY KEY (user_id, platform)
);

-- Competitive stats for Fortnite, Apex Legends and CS2 (FACEIT). Valorant later (Riot approval).
CREATE TABLE competitive_accounts (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game            text NOT NULL CHECK (game IN ('fortnite', 'apex', 'cs2')),
    handle          text NOT NULL,
    external_id     text,
    -- true when we could prove it's theirs (FACEIT account tied to their linked Steam account).
    verified        boolean NOT NULL DEFAULT false,
    stats           jsonb NOT NULL DEFAULT '{}',
    last_synced_at  timestamptz,
    last_sync_error text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, game)
);
