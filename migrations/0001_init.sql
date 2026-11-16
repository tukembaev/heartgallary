-- Heart Gallery schema v1. The API applies this file once.
-- Local development uses the database owner role `heart`.
-- Authorization lives in the service layer; clients never connect here.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TYPE user_role AS ENUM ('player', 'editor', 'moderator', 'admin');
CREATE TYPE museum_privacy AS ENUM ('public', 'friends', 'private');
CREATE TYPE mastery_level AS ENUM ('seen', 'recognized', 'known', 'master');
CREATE TYPE rarity AS ENUM ('common', 'rare', 'epic', 'legendary');
CREATE TYPE currency AS ENUM ('coins', 'shards');
CREATE TYPE swipe_dir AS ENUM ('like', 'hunt', 'dislike', 'skip');
CREATE TYPE pack_type AS ENUM ('genre', 'daily_gift', 'trail', 'onboarding');
CREATE TYPE friend_status AS ENUM ('pending', 'accepted');
CREATE TYPE bonus_type AS ENUM ('precise_eye', 'second_chance', 'coin_percent');
CREATE TYPE question_mode AS ENUM (
    'style',
    'older_younger',
    'odd_one_out',
    'daily_genre',
    'daily_era',
    'daily_region',
    'bonus_author',
    'bonus_title',
    'trail'
);

CREATE TABLE sources (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    museum_name TEXT NOT NULL,
    homepage TEXT,
    terms TEXT,
    license_policy TEXT
);

CREATE TABLE artists (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    wikidata_qid TEXT UNIQUE,
    name_ru TEXT NOT NULL,
    name_en TEXT,
    birth_year INT,
    death_year INT,
    bio_ru TEXT
);

CREATE TABLE genres (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    name_ru TEXT NOT NULL,
    description_ru TEXT,
    era_ru TEXT,
    visual_traits JSONB,
    bonus_type bonus_type,
    sort_order INT NOT NULL DEFAULT 0
);

CREATE TABLE artworks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_id UUID NOT NULL REFERENCES sources (id) ON DELETE RESTRICT,
    source_object_id TEXT NOT NULL,
    artist_id UUID REFERENCES artists (id) ON DELETE RESTRICT,
    genre_id UUID REFERENCES genres (id) ON DELETE RESTRICT,
    title_ru TEXT NOT NULL,
    title_en TEXT,
    year_start INT,
    year_end INT,
    medium_ru TEXT,
    dimensions TEXT,
    license TEXT,
    source_url TEXT,
    description_ru TEXT,
    fame_score INT NOT NULL DEFAULT 0,
    rarity rarity NOT NULL DEFAULT 'common',
    published BOOLEAN NOT NULL DEFAULT TRUE,
    hidden BOOLEAN NOT NULL DEFAULT FALSE,
    catalog_version INT NOT NULL DEFAULT 1,
    UNIQUE (source_id, source_object_id)
);

CREATE TABLE aliases (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    artwork_id UUID REFERENCES artworks (id) ON DELETE CASCADE,
    artist_id UUID REFERENCES artists (id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    normalized TEXT NOT NULL,
    CONSTRAINT aliases_one_parent CHECK (
        (artwork_id IS NOT NULL AND artist_id IS NULL)
        OR (artwork_id IS NULL AND artist_id IS NOT NULL)
    )
);

CREATE TABLE tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    name_ru TEXT NOT NULL
);

CREATE TABLE artwork_tags (
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    tag_id UUID NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (artwork_id, tag_id)
);

CREATE TABLE images (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('thumb', 'medium', 'large')),
    path TEXT NOT NULL,
    width INT NOT NULL,
    height INT NOT NULL
);

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    role user_role NOT NULL DEFAULT 'player',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);

CREATE TABLE profiles (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    nickname TEXT NOT NULL UNIQUE,
    avatar_card_id UUID,
    privacy museum_privacy NOT NULL DEFAULT 'friends',
    locale TEXT NOT NULL DEFAULT 'ru',
    reduce_motion BOOLEAN NOT NULL DEFAULT FALSE,
    notify_daily BOOLEAN NOT NULL DEFAULT TRUE,
    notify_review BOOLEAN NOT NULL DEFAULT TRUE,
    analytics_consent BOOLEAN NOT NULL DEFAULT FALSE,
    streak_count INT NOT NULL DEFAULT 0,
    streak_last_date DATE,
    is_guest BOOLEAN NOT NULL DEFAULT TRUE,
    accuracy_window JSONB NOT NULL DEFAULT '[]'::jsonb
);

CREATE TABLE auth_identities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    email TEXT,
    UNIQUE (provider, email)
);

CREATE TABLE magic_links (
    token_hash TEXT PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ
);

CREATE TABLE friendships (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    friend_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    status friend_status NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, friend_id),
    CHECK (user_id <> friend_id)
);

CREATE TABLE invites (
    code TEXT PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE cards (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE RESTRICT,
    count INT NOT NULL DEFAULT 1,
    rarity rarity NOT NULL,
    mastery mastery_level NOT NULL DEFAULT 'seen',
    correct_days INT NOT NULL DEFAULT 0,
    formats_mask INT NOT NULL DEFAULT 0,
    last_correct_on DATE,
    next_review_on DATE,
    interval_days INT NOT NULL DEFAULT 0,
    read_encyclopedia BOOLEAN NOT NULL DEFAULT FALSE,
    frame TEXT,
    acquired_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, artwork_id)
);

CREATE TABLE museum_slots (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    slot INT NOT NULL CHECK (slot BETWEEN 1 AND 5),
    card_id UUID REFERENCES cards (id) ON DELETE SET NULL,
    PRIMARY KEY (user_id, slot)
);

CREATE TABLE ledger (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    currency currency NOT NULL,
    amount BIGINT NOT NULL,
    reason TEXT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    ref_type TEXT,
    ref_id UUID,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE energy (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    amount INT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE pack_openings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    pack_type pack_type NOT NULL,
    genre_id UUID REFERENCES genres (id) ON DELETE SET NULL,
    cost INT NOT NULL DEFAULT 0,
    odds_version INT NOT NULL,
    pity_before JSONB NOT NULL DEFAULT '{}'::jsonb,
    result JSONB NOT NULL DEFAULT '{}'::jsonb,
    idempotency_key TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE pity_counters (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    packs_since_epic INT NOT NULL DEFAULT 0,
    packs_since_legend INT NOT NULL DEFAULT 0
);

CREATE TABLE hunts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    progress INT NOT NULL DEFAULT 0,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE daily_challenges (
    day DATE PRIMARY KEY,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE RESTRICT
);

CREATE TABLE question_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    mode question_mode NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    shown_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    answered_at TIMESTAMPTZ,
    correct BOOLEAN,
    reward JSONB,
    energy_spent INT NOT NULL DEFAULT 0,
    idempotency_key TEXT NOT NULL UNIQUE,
    fast BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE review_schedule (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    card_id UUID NOT NULL REFERENCES cards (id) ON DELETE CASCADE,
    interval_days INT NOT NULL,
    due_on DATE NOT NULL,
    last_result BOOLEAN,
    PRIMARY KEY (user_id, card_id)
);

CREATE TABLE trails (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    title_ru TEXT NOT NULL,
    summary_ru TEXT NOT NULL
);

CREATE TABLE trail_days (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trail_id UUID NOT NULL REFERENCES trails (id) ON DELETE CASCADE,
    day_index INT NOT NULL,
    lesson_ru TEXT NOT NULL,
    artwork_ids UUID[] NOT NULL DEFAULT '{}',
    questions JSONB NOT NULL DEFAULT '[]'::jsonb,
    UNIQUE (trail_id, day_index)
);

CREATE TABLE trail_progress (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    trail_id UUID NOT NULL REFERENCES trails (id) ON DELETE CASCADE,
    day_index INT NOT NULL DEFAULT 0,
    quiz_passed BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, trail_id)
);

CREATE TABLE swipes (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    direction swipe_dir NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, artwork_id)
);

CREATE TABLE config_releases (
    version INT PRIMARY KEY,
    document JSONB NOT NULL,
    active BOOLEAN NOT NULL
);

CREATE TABLE analytics_events (
    id BIGSERIAL PRIMARY KEY,
    user_id UUID REFERENCES users (id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    props JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID REFERENCES artworks (id) ON DELETE SET NULL,
    message TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE answer_cache (
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    normalized TEXT NOT NULL,
    decision TEXT NOT NULL,
    PRIMARY KEY (artwork_id, normalized)
);

CREATE TABLE answer_appeals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    raw_answer TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX artworks_genre_id_idx ON artworks (genre_id);
CREATE INDEX artworks_published_idx ON artworks (published);
CREATE INDEX artworks_artist_id_idx ON artworks (artist_id);
CREATE INDEX artworks_source_id_idx ON artworks (source_id);
CREATE INDEX aliases_artwork_id_idx ON aliases (artwork_id);
CREATE INDEX aliases_artist_id_idx ON aliases (artist_id);
CREATE INDEX aliases_normalized_idx ON aliases (normalized);
CREATE INDEX artwork_tags_tag_id_idx ON artwork_tags (tag_id);
CREATE INDEX images_artwork_id_idx ON images (artwork_id);
CREATE INDEX auth_identities_user_id_idx ON auth_identities (user_id);
CREATE INDEX magic_links_user_id_idx ON magic_links (user_id);
CREATE INDEX invites_user_id_idx ON invites (user_id);
CREATE INDEX friendships_friend_id_idx ON friendships (friend_id);
CREATE INDEX cards_artwork_id_idx ON cards (artwork_id);
CREATE INDEX ledger_user_id_idx ON ledger (user_id);
CREATE INDEX pack_openings_user_id_idx ON pack_openings (user_id);
CREATE INDEX pack_openings_genre_id_idx ON pack_openings (genre_id);
CREATE INDEX hunts_user_id_idx ON hunts (user_id);
CREATE INDEX hunts_artwork_id_idx ON hunts (artwork_id);
CREATE INDEX daily_challenges_artwork_id_idx ON daily_challenges (artwork_id);
CREATE INDEX question_log_user_id_idx ON question_log (user_id);
CREATE INDEX review_schedule_card_id_idx ON review_schedule (card_id);
CREATE INDEX trail_days_trail_id_idx ON trail_days (trail_id);
CREATE INDEX swipes_artwork_id_idx ON swipes (artwork_id);
CREATE INDEX analytics_events_user_id_idx ON analytics_events (user_id);
CREATE INDEX reports_user_id_idx ON reports (user_id);
CREATE INDEX reports_artwork_id_idx ON reports (artwork_id);
CREATE INDEX answer_appeals_user_id_idx ON answer_appeals (user_id);
CREATE INDEX answer_appeals_artwork_id_idx ON answer_appeals (artwork_id);
CREATE INDEX museum_slots_card_id_idx ON museum_slots (card_id);

INSERT INTO config_releases (version, document, active)
VALUES (
    1,
    $econ$
    {
      "version": 1,
      "energy": {
        "max": 20,
        "regen_seconds": 1800
      },
      "coins": {
        "quiz_min": 6,
        "quiz_max": 10,
        "daily_painting": 30,
        "daily_shards": 10,
        "streak_step": 0.1,
        "streak_cap": 0.5,
        "author_bonus": 3,
        "title_bonus": 5,
        "famous_bonus_factor": 0.5,
        "onboarding_total": 100,
        "swipe_views_per_shard": 10,
        "swipe_shard_reward": 1,
        "swipe_shards_daily_cap": 10
      },
      "packs": {
        "genre_size": 5,
        "genre_cost": 100,
        "daily_gift_size": 2,
        "trail_extra_cards": 2
      },
      "odds": {
        "common": 62,
        "rare": 27,
        "epic": 9,
        "legendary": 2
      },
      "pity": {
        "epic_every": 6,
        "legend_every": 25
      },
      "shards": {
        "common": 5,
        "rare": 15,
        "epic": 50,
        "legendary": 150
      },
      "craft": {
        "common": 30,
        "rare": 100,
        "epic": 300,
        "legendary": 900,
        "legend_known_required": 10
      },
      "hunt": {
        "weight": 5,
        "pity": {
          "common": 6,
          "rare": 10,
          "epic": 18,
          "legendary": 40
        }
      },
      "mastery": {
        "intervals_days": [1, 3, 7, 21]
      },
      "bonus": {
        "coin_cap": 0.25,
        "rarity_percent": {
          "common": 0.01,
          "rare": 0.02,
          "epic": 0.04,
          "legendary": 0.06
        },
        "mastery_multiplier": {
          "seen": 1,
          "recognized": 1.25,
          "known": 1.5,
          "master": 2
        }
      },
      "accuracy_target": {
        "low": 0.55,
        "high": 0.75
      },
      "fast_answer_ms": 1500,
      "famous_sitelinks": 20
    }
    $econ$::jsonb,
    TRUE
);
