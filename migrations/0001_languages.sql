-- 0001: Language registry and the 12 directed learning combinations.
-- Reference data lives in the schema so every environment agrees on it.

CREATE EXTENSION IF NOT EXISTS pgcrypto;   -- gen_random_uuid()
CREATE EXTENSION IF NOT EXISTS citext;     -- case-insensitive email

-- Shared trigger to maintain updated_at columns.
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at := now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TABLE languages (
    code            TEXT PRIMARY KEY CHECK (code ~ '^[a-z]{2,3}$'),  -- ISO 639-1/3
    english_name    TEXT NOT NULL,
    native_name     TEXT NOT NULL,
    script          TEXT NOT NULL,          -- ISO 15924: Latn, Deva, Taml, Telu
    text_direction  TEXT NOT NULL DEFAULT 'ltr' CHECK (text_direction IN ('ltr', 'rtl')),
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order      SMALLINT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO languages (code, english_name, native_name, script, sort_order) VALUES
    ('en', 'English', 'English',  'Latn', 1),
    ('hi', 'Hindi',   'हिन्दी',    'Deva', 2),
    ('ta', 'Tamil',   'தமிழ்',     'Taml', 3),
    ('te', 'Telugu',  'తెలుగు',    'Telu', 4);

-- A directed pair: learn `target` through `source`.
-- Every ordered pair of distinct enabled languages is a direction.
CREATE TABLE learning_directions (
    source_language TEXT NOT NULL REFERENCES languages(code),
    target_language TEXT NOT NULL REFERENCES languages(code),
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (source_language, target_language),
    CHECK (source_language <> target_language)
);

INSERT INTO learning_directions (source_language, target_language)
SELECT s.code, t.code
FROM languages s CROSS JOIN languages t
WHERE s.code <> t.code;
