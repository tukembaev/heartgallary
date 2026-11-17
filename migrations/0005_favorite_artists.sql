CREATE TABLE favorite_artists (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artist_id UUID NOT NULL REFERENCES artists (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, artist_id)
);

CREATE INDEX favorite_artists_user_created ON favorite_artists (user_id, created_at DESC);
