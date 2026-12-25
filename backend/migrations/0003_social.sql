-- Posts, comments, likes and community live chat.

CREATE TABLE posts (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    author_id      uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    community_id   uuid REFERENCES communities(id) ON DELETE CASCADE,   -- NULL = profile post
    body           text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 5000),
    visibility     text NOT NULL DEFAULT 'public' CHECK (visibility IN ('public', 'followers')),
    like_count     integer NOT NULL DEFAULT 0,
    comment_count  integer NOT NULL DEFAULT 0,
    deleted_at     timestamptz,
    deleted_by     uuid REFERENCES users(id),
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX posts_community_idx ON posts (community_id, created_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX posts_author_idx ON posts (author_id, created_at DESC) WHERE deleted_at IS NULL;

-- Pictures and videos (upload flow comes with Cloudflare R2).
CREATE TABLE post_media (
    id        uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    post_id   uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    kind      text NOT NULL CHECK (kind IN ('image', 'video')),
    url       text NOT NULL,
    position  smallint NOT NULL DEFAULT 0
);

CREATE TABLE comments (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    post_id     uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    author_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    parent_id   uuid REFERENCES comments(id) ON DELETE CASCADE,
    body        text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    deleted_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX comments_post_idx ON comments (post_id, created_at);

CREATE TABLE post_likes (
    post_id     uuid NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (post_id, user_id)
);

CREATE TABLE community_chat_messages (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    community_id  uuid NOT NULL REFERENCES communities(id) ON DELETE CASCADE,
    sender_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    body          text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000),
    deleted_by    uuid REFERENCES users(id),
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX chat_community_idx ON community_chat_messages (community_id, created_at DESC);
