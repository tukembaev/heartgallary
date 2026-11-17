CREATE TABLE style_paths (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    genre_id UUID REFERENCES genres (id) ON DELETE SET NULL,
    title_ru TEXT NOT NULL,
    blurb_ru TEXT NOT NULL DEFAULT '',
    map_theme TEXT NOT NULL DEFAULT 'curve',
    sort_order INT NOT NULL DEFAULT 0,
    CHECK (map_theme IN ('curve', 'drift', 'grid'))
);

CREATE TABLE path_sections (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    path_id UUID NOT NULL REFERENCES style_paths (id) ON DELETE CASCADE,
    position INT NOT NULL CHECK (position >= 1),
    title_ru TEXT NOT NULL,
    UNIQUE (path_id, position)
);

CREATE TABLE path_nodes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    section_id UUID NOT NULL REFERENCES path_sections (id) ON DELETE CASCADE,
    position INT NOT NULL CHECK (position >= 1),
    kind TEXT NOT NULL,
    title_ru TEXT NOT NULL,
    body_md TEXT NOT NULL DEFAULT '',
    artwork_ids UUID[] NOT NULL DEFAULT '{}',
    artist_ids UUID[] NOT NULL DEFAULT '{}',
    questions JSONB NOT NULL DEFAULT '[]'::jsonb,
    UNIQUE (section_id, position),
    CHECK (kind IN ('topic', 'painting', 'artist', 'guide', 'test'))
);

CREATE TABLE path_node_progress (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    node_id UUID NOT NULL REFERENCES path_nodes (id) ON DELETE CASCADE,
    state TEXT NOT NULL,
    idempotency_key TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, node_id),
    CHECK (state IN ('read', 'credited'))
);

CREATE TABLE path_xp (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    path_id UUID NOT NULL REFERENCES style_paths (id) ON DELETE CASCADE,
    xp INT NOT NULL DEFAULT 0 CHECK (xp >= 0),
    PRIMARY KEY (user_id, path_id)
);

CREATE TABLE path_reward_tiers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    path_id UUID NOT NULL REFERENCES style_paths (id) ON DELETE CASCADE,
    position INT NOT NULL CHECK (position >= 1),
    xp_required INT NOT NULL CHECK (xp_required >= 0),
    kind TEXT NOT NULL,
    coins INT NOT NULL DEFAULT 0 CHECK (coins >= 0),
    shards INT NOT NULL DEFAULT 0 CHECK (shards >= 0),
    frame TEXT,
    title_ru TEXT,
    UNIQUE (path_id, position),
    CHECK (kind IN ('coins', 'shards', 'frame', 'title', 'trail_pack'))
);

CREATE TABLE path_reward_claims (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    tier_id UUID NOT NULL REFERENCES path_reward_tiers (id) ON DELETE CASCADE,
    idempotency_key TEXT NOT NULL,
    claimed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, tier_id)
);

CREATE TABLE daily_quests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    key TEXT NOT NULL UNIQUE,
    goal INT NOT NULL CHECK (goal >= 1),
    coins INT NOT NULL DEFAULT 0 CHECK (coins >= 0),
    shards INT NOT NULL DEFAULT 0 CHECK (shards >= 0),
    sort_order INT NOT NULL DEFAULT 0,
    chest BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE daily_quest_progress (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    quest_id UUID NOT NULL REFERENCES daily_quests (id) ON DELETE CASCADE,
    day DATE NOT NULL,
    progress INT NOT NULL DEFAULT 0 CHECK (progress >= 0),
    claimed BOOLEAN NOT NULL DEFAULT FALSE,
    idempotency_key TEXT,
    PRIMARY KEY (user_id, quest_id, day)
);

CREATE TABLE profile_titles (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    PRIMARY KEY (user_id, title)
);

CREATE TABLE profile_frames (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    frame TEXT NOT NULL,
    PRIMARY KEY (user_id, frame)
);

CREATE TABLE mutation_receipts (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    idempotency_key TEXT NOT NULL,
    result JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, idempotency_key)
);

ALTER TABLE trail_progress ADD COLUMN idempotency_key TEXT;

CREATE INDEX path_sections_path_idx ON path_sections (path_id, position);
CREATE INDEX path_nodes_section_idx ON path_nodes (section_id, position);
CREATE INDEX path_node_progress_user_idx ON path_node_progress (user_id, updated_at);
CREATE INDEX path_reward_tiers_path_idx ON path_reward_tiers (path_id, position);
CREATE INDEX daily_quest_progress_day_idx ON daily_quest_progress (user_id, day);
