-- Artwork baskets, path attempts, and the lesson / practice / exam node kinds.
-- Old topic, painting, artist, and guide rows become lessons. test becomes exam.
-- A read row becomes credited and does not grant experience.

ALTER TABLE path_nodes DROP CONSTRAINT IF EXISTS path_nodes_kind_check;

ALTER TABLE path_nodes ADD COLUMN lesson_format TEXT;
ALTER TABLE path_nodes ADD COLUMN summary_ru TEXT NOT NULL DEFAULT '';
ALTER TABLE path_nodes ADD COLUMN outcomes_ru TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE path_nodes ADD COLUMN duration_min INT NOT NULL DEFAULT 8;
ALTER TABLE path_nodes ADD COLUMN energy_cost INT NOT NULL DEFAULT 0;
ALTER TABLE path_nodes ADD COLUMN pass_percent INT;
ALTER TABLE path_nodes ADD COLUMN tasks JSONB NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE path_nodes ADD COLUMN source_node_ids UUID[] NOT NULL DEFAULT '{}';

UPDATE path_nodes SET
    lesson_format = CASE kind
        WHEN 'painting' THEN 'painting'
        WHEN 'artist' THEN 'artist'
        WHEN 'guide' THEN 'guide'
        WHEN 'topic' THEN 'topic'
        ELSE lesson_format
    END,
    energy_cost = CASE WHEN kind = 'test' THEN 6 ELSE 0 END,
    pass_percent = CASE WHEN kind = 'test' THEN 80 ELSE NULL END,
    duration_min = CASE WHEN kind = 'test' THEN 12 ELSE 8 END,
    kind = CASE WHEN kind = 'test' THEN 'exam' ELSE 'lesson' END
WHERE kind IN ('topic', 'painting', 'artist', 'guide', 'test');

ALTER TABLE path_nodes ADD CONSTRAINT path_nodes_kind_check
    CHECK (kind IN ('lesson', 'practice', 'exam'));
ALTER TABLE path_nodes ADD CONSTRAINT path_nodes_lesson_format_check
    CHECK (lesson_format IS NULL OR lesson_format IN ('topic', 'painting', 'artist', 'guide'));
ALTER TABLE path_nodes ADD CONSTRAINT path_nodes_energy_cost_check
    CHECK (energy_cost >= 0);
ALTER TABLE path_nodes ADD CONSTRAINT path_nodes_pass_percent_check
    CHECK (pass_percent IS NULL OR (pass_percent >= 1 AND pass_percent <= 100));
ALTER TABLE path_nodes ADD CONSTRAINT path_nodes_duration_check
    CHECK (duration_min >= 1);

ALTER TABLE path_node_progress ADD COLUMN best_stars INT NOT NULL DEFAULT 0;
ALTER TABLE path_node_progress ADD CONSTRAINT path_node_progress_stars_check
    CHECK (best_stars >= 0 AND best_stars <= 3);
UPDATE path_node_progress SET state = 'credited' WHERE state = 'read';

CREATE TABLE unlock_grants (
    artwork_id UUID PRIMARY KEY REFERENCES artworks (id) ON DELETE CASCADE,
    source_kind TEXT NOT NULL,
    node_id UUID REFERENCES path_nodes (id) ON DELETE CASCADE,
    path_id UUID REFERENCES style_paths (id) ON DELETE CASCADE,
    milestone INT,
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    catalog_version BIGINT NOT NULL DEFAULT 1,
    CHECK (source_kind IN ('baseline', 'node', 'exam', 'path_final', 'milestone')),
    CHECK (milestone IS NULL OR milestone >= 1)
);

CREATE INDEX unlock_grants_node_idx ON unlock_grants (node_id);
CREATE INDEX unlock_grants_source_idx ON unlock_grants (source_kind);
CREATE INDEX unlock_grants_path_idx ON unlock_grants (path_id);

CREATE TABLE user_extra_unlocks (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    unlocked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, artwork_id)
);

CREATE TABLE path_attempts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    node_id UUID NOT NULL REFERENCES path_nodes (id) ON DELETE CASCADE,
    mode TEXT NOT NULL,
    energy_spent INT NOT NULL DEFAULT 0,
    payload JSONB NOT NULL,
    score INT,
    stars INT,
    passed BOOLEAN,
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ,
    idempotency_key TEXT,
    CHECK (mode IN ('ranked', 'training')),
    CHECK (energy_spent >= 0),
    CHECK (score IS NULL OR (score >= 0 AND score <= 100)),
    CHECK (stars IS NULL OR (stars >= 0 AND stars <= 3))
);

CREATE INDEX path_attempts_user_node_idx ON path_attempts (user_id, node_id, started_at DESC);
CREATE UNIQUE INDEX path_attempts_idem_idx ON path_attempts (user_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE OR REPLACE FUNCTION visible_artworks(uid UUID)
RETURNS TABLE (artwork_id UUID, source TEXT, unlocked_at TIMESTAMPTZ)
LANGUAGE sql
STABLE
AS $$
    SELECT g.artwork_id, g.source_kind, g.assigned_at
    FROM unlock_grants g
    WHERE g.source_kind = 'baseline'
    UNION ALL
    SELECT g.artwork_id, g.source_kind, g.assigned_at
    FROM unlock_grants g
    JOIN path_node_progress p ON p.node_id = g.node_id AND p.user_id = uid AND p.state = 'credited'
    WHERE g.source_kind IN ('node', 'exam')
    UNION ALL
    SELECT g.artwork_id, g.source_kind, g.assigned_at
    FROM unlock_grants g
    WHERE g.source_kind = 'path_final'
      AND g.path_id IS NOT NULL
      AND EXISTS (
          SELECT 1 FROM path_nodes n
          JOIN path_sections s ON s.id = n.section_id
          WHERE s.path_id = g.path_id AND n.kind = 'exam'
      )
      AND NOT EXISTS (
          SELECT 1 FROM path_nodes n
          JOIN path_sections s ON s.id = n.section_id
          WHERE s.path_id = g.path_id AND n.kind = 'exam'
            AND NOT EXISTS (
                SELECT 1 FROM path_node_progress p
                WHERE p.node_id = n.id AND p.user_id = uid AND p.state = 'credited'
            )
      )
    UNION ALL
    SELECT g.artwork_id, g.source_kind, g.assigned_at
    FROM unlock_grants g
    WHERE g.source_kind = 'milestone'
      AND COALESCE(g.milestone, 1) <= (
          SELECT COUNT(*) FROM path_node_progress p
          JOIN path_nodes n ON n.id = p.node_id
          WHERE p.user_id = uid AND p.state = 'credited' AND n.kind = 'exam'
      )
    UNION ALL
    SELECT c.artwork_id, 'card', c.acquired_at
    FROM cards c
    WHERE c.user_id = uid
    UNION ALL
    SELECT u.artwork_id, u.source, u.unlocked_at
    FROM user_extra_unlocks u
    WHERE u.user_id = uid;
$$;
