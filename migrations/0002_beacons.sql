CREATE TABLE artwork_beacons (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    artwork_id UUID NOT NULL REFERENCES artworks (id) ON DELETE CASCADE,
    x DOUBLE PRECISION NOT NULL,
    y DOUBLE PRECISION NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT artwork_beacons_xy CHECK (x >= 0 AND x <= 1 AND y <= 1 AND y >= 0),
    CONSTRAINT artwork_beacons_body CHECK (char_length(btrim(body)) BETWEEN 1 AND 240)
);

CREATE INDEX artwork_beacons_artwork_idx ON artwork_beacons (artwork_id);
