-- 0002: Accounts, preferences, sessions.

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email           CITEXT NOT NULL UNIQUE,
    password_hash   TEXT,                       -- NULL for OAuth-only accounts (Argon2id PHC string)
    display_name    TEXT NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 80),
    email_verified_at TIMESTAMPTZ,
    birth_year      SMALLINT CHECK (birth_year BETWEEN 1900 AND 2100), -- age gating for minors
    status          TEXT NOT NULL DEFAULT 'active'
                    CHECK (status IN ('active', 'suspended', 'pending_deletion', 'deleted')),
    deletion_requested_at TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER users_updated_at BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE oauth_identities (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider        TEXT NOT NULL CHECK (provider IN ('google', 'apple')),
    provider_subject TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (provider, provider_subject)
);
CREATE INDEX oauth_identities_user_idx ON oauth_identities(user_id);

-- Account-level settings. The familiar language here is only a default for
-- new learning paths; each path carries its own source/teaching language.
CREATE TABLE user_preferences (
    user_id                 UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    interface_language      TEXT NOT NULL DEFAULT 'en' REFERENCES languages(code),
    familiar_language       TEXT REFERENCES languages(code),
    active_learning_path_id UUID,               -- FK added in 0003
    timezone                TEXT NOT NULL DEFAULT 'Asia/Kolkata',  -- IANA; streak days are computed here
    daily_reminder_time     TIME,
    show_transliteration    BOOLEAN NOT NULL DEFAULT TRUE,
    sound_effects_enabled   BOOLEAN NOT NULL DEFAULT TRUE,
    store_voice_recordings  BOOLEAN NOT NULL DEFAULT FALSE,  -- opt-in
    allow_training_use      BOOLEAN NOT NULL DEFAULT FALSE,  -- consent for model improvement
    conversation_retention_days INTEGER CHECK (conversation_retention_days IS NULL OR conversation_retention_days > 0),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER user_preferences_updated_at BEFORE UPDATE ON user_preferences
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Opaque refresh tokens, stored hashed. Rotation: each use revokes the token
-- and issues a new one in the same family. Presenting a revoked token
-- revokes the whole family (theft detection).
CREATE TABLE refresh_tokens (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    family_id       UUID NOT NULL,
    token_hash      BYTEA NOT NULL UNIQUE,      -- SHA-256 of the token
    device_label    TEXT,
    expires_at      TIMESTAMPTZ NOT NULL,
    revoked_at      TIMESTAMPTZ,
    replaced_by     UUID REFERENCES refresh_tokens(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refresh_tokens_user_idx ON refresh_tokens(user_id);
CREATE INDEX refresh_tokens_family_idx ON refresh_tokens(family_id);
