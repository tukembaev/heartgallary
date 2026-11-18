-- Opened styles, per-style knowledge, computed unlock prices, path completion
-- claims, and personal artwork notes. The question pool is opened styles plus
-- owned cards. Hunts, swipes, beacons, and extra unlocks go away.
-- The migrator runs this file inside one transaction.

CREATE TABLE user_styles (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    genre_id UUID NOT NULL REFERENCES genres (id) ON DELETE RESTRICT,
    opened_via TEXT NOT NULL CHECK (opened_via IN ('starter', 'coins', 'points', 'migration')),
    opened_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, genre_id)
);

CREATE TABLE style_knowledge (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    genre_id UUID NOT NULL REFERENCES genres (id) ON DELETE RESTRICT,
    xp INT NOT NULL CHECK (xp >= 0),
    PRIMARY KEY (user_id, genre_id)
);

CREATE TABLE style_unlock_rules (
    genre_id UUID PRIMARY KEY REFERENCES genres (id) ON DELETE RESTRICT,
    computed_threshold INT NOT NULL,
    pass_chance REAL NOT NULL,
    mean_points REAL NOT NULL,
    pool_size INT NOT NULL,
    pool_points INT NOT NULL,
    budget_coins INT NOT NULL,
    economy_version INT NOT NULL,
    catalog_stamp TEXT NOT NULL,
    gamble_viable BOOLEAN NOT NULL,
    computed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    threshold_override INT,
    coin_price_override INT,
    CHECK (threshold_override IS NULL OR threshold_override > 0),
    CHECK (coin_price_override IS NULL OR coin_price_override > 0)
);

CREATE TABLE path_completion_claims (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    path_id UUID NOT NULL REFERENCES style_paths (id) ON DELETE CASCADE,
    coins INT NOT NULL,
    shards INT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    claimed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, path_id)
);

-- The API caps a user at 100 notes per artwork. Migrations do not use triggers.
CREATE TABLE artwork_notes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('marker', 'comment')),
    x DOUBLE PRECISION,
    y DOUBLE PRECISION,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT artwork_notes_shape_check CHECK (
        (kind = 'marker' AND x IS NOT NULL AND y IS NOT NULL AND x >= 0 AND x <= 1 AND y >= 0 AND y <= 1 AND char_length(body) BETWEEN 1 AND 240)
        OR
        (kind = 'comment' AND x IS NULL AND y IS NULL AND char_length(body) BETWEEN 1 AND 1000)
    )
);

CREATE INDEX artwork_notes_user_artwork_idx ON artwork_notes (user_id, artwork_id);

ALTER TABLE style_paths ADD COLUMN published BOOLEAN NOT NULL DEFAULT FALSE;

-- body_md lives on path_nodes. The seed stub is exactly 'Материал готовится'.
-- Publish a path when its genre is set and at least one node is real text.
-- genre_id is a nullable UUID (ON DELETE SET NULL). Null cannot be stored as
-- an empty string; the cubism stub has a null genre_id and stays unpublished.
UPDATE style_paths AS sp
SET published = TRUE
WHERE sp.genre_id IS NOT NULL
  AND EXISTS (
      SELECT 1
      FROM path_nodes n
      JOIN path_sections s ON s.id = n.section_id
      WHERE s.path_id = sp.id
        AND n.body_md <> 'Материал готовится'
  );

CREATE UNIQUE INDEX style_paths_published_genre_idx ON style_paths (genre_id)
    WHERE published AND genre_id IS NOT NULL;

ALTER TABLE style_paths ADD COLUMN completion_coins_override INT NULL;
ALTER TABLE style_paths ADD CONSTRAINT style_paths_completion_coins_override_check
    CHECK (completion_coins_override IS NULL OR completion_coins_override > 0);

ALTER TABLE artworks ADD COLUMN depth_level INT NULL;
ALTER TABLE artworks ADD CONSTRAINT artworks_depth_level_check
    CHECK (depth_level IS NULL OR depth_level BETWEEN 1 AND 10);

-- Genres reached through a path. Paths with a null genre_id are skipped.
-- A user who already has a style row is left alone.
INSERT INTO user_styles (user_id, genre_id, opened_via)
SELECT DISTINCT progress.user_id, sp.genre_id, 'migration'
FROM (
    SELECT p.user_id, s.path_id
    FROM path_node_progress p
    JOIN path_nodes n ON n.id = p.node_id
    JOIN path_sections s ON s.id = n.section_id
    UNION
    SELECT x.user_id, x.path_id
    FROM path_xp x
) AS progress
JOIN style_paths sp ON sp.id = progress.path_id
WHERE sp.genre_id IS NOT NULL
  AND NOT EXISTS (
      SELECT 1 FROM user_styles existing
      WHERE existing.user_id = progress.user_id
  );

-- No path genre: the genre where the user owns the most distinct artworks.
-- Tie-break is genre_id ascending. Users with neither progress nor cards get nothing.
INSERT INTO user_styles (user_id, genre_id, opened_via)
SELECT picked.user_id, picked.genre_id, 'migration'
FROM (
    SELECT DISTINCT ON (owned.user_id)
        owned.user_id,
        owned.genre_id
    FROM (
        SELECT c.user_id, a.genre_id, COUNT(DISTINCT c.artwork_id) AS artworks
        FROM cards c
        JOIN artworks a ON a.id = c.artwork_id
        WHERE a.genre_id IS NOT NULL
          AND c.count >= 1
          AND NOT EXISTS (
              SELECT 1 FROM user_styles existing
              WHERE existing.user_id = c.user_id
          )
        GROUP BY c.user_id, a.genre_id
    ) AS owned
    ORDER BY owned.user_id, owned.artworks DESC, owned.genre_id ASC
) AS picked;

-- Same signature and volatility as 0004. CREATE OR REPLACE keeps existing grants.
-- source is 'style' or 'card'. Callers that only read artwork_id are unchanged.
CREATE OR REPLACE FUNCTION visible_artworks(uid UUID)
RETURNS TABLE (artwork_id UUID, source TEXT, unlocked_at TIMESTAMPTZ)
LANGUAGE sql
STABLE
AS $$
    SELECT a.id, 'style', s.opened_at
    FROM artworks a
    JOIN user_styles s ON s.genre_id = a.genre_id AND s.user_id = uid
    UNION
    SELECT a.id, 'card', c.acquired_at
    FROM artworks a
    JOIN cards c ON c.artwork_id = a.id AND c.user_id = uid AND c.count >= 1;
$$;

DROP TABLE IF EXISTS hunts;
DROP TABLE IF EXISTS swipes;
DROP TYPE IF EXISTS swipe_dir;
DROP TABLE IF EXISTS artwork_beacons;
DROP TABLE IF EXISTS user_extra_unlocks;

-- Drop hunt and every coins.swipe_* key. Leave every other key and active alone.
UPDATE config_releases
SET document = CASE
    WHEN jsonb_typeof(document -> 'coins') = 'object'
     AND EXISTS (
         SELECT 1
         FROM jsonb_object_keys(document -> 'coins') AS key
         WHERE left(key, 6) = 'swipe_'
     )
    THEN jsonb_set(
        document - 'hunt',
        '{coins}',
        (
            SELECT COALESCE(jsonb_object_agg(entry.key, entry.value), '{}'::jsonb)
            FROM jsonb_each(document -> 'coins') AS entry(key, value)
            WHERE left(entry.key, 6) <> 'swipe_'
        )
    )
    ELSE document - 'hunt'
END
WHERE jsonb_typeof(document) = 'object'
  AND (
      document ? 'hunt'
      OR (
          jsonb_typeof(document -> 'coins') = 'object'
          AND EXISTS (
              SELECT 1
              FROM jsonb_object_keys(document -> 'coins') AS key
              WHERE left(key, 6) = 'swipe_'
          )
      )
  );

UPDATE pack_openings
SET result = result - 'hunts'
WHERE jsonb_typeof(result) = 'object'
  AND result ? 'hunts';
