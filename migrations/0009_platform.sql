-- 0009: Media, subscriptions, job queue, privacy requests, notifications, audit.

CREATE TABLE media_assets (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_user_id   UUID REFERENCES users(id) ON DELETE CASCADE,  -- NULL = curriculum asset
    kind            TEXT NOT NULL CHECK (kind IN ('pronunciation_audio', 'learner_recording', 'tts_cache', 'image')),
    storage_backend TEXT NOT NULL,                  -- 'local', 's3'
    storage_key     TEXT NOT NULL,
    content_type    TEXT NOT NULL,
    byte_size       BIGINT NOT NULL CHECK (byte_size >= 0),
    duration_ms     INTEGER,
    sha256          BYTEA,
    language_code   TEXT REFERENCES languages(code),
    expires_at      TIMESTAMPTZ,                    -- retention for learner recordings
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (storage_backend, storage_key)
);
CREATE INDEX media_assets_owner_idx ON media_assets(owner_user_id) WHERE owner_user_id IS NOT NULL;
CREATE INDEX media_assets_expiry_idx ON media_assets(expires_at) WHERE expires_at IS NOT NULL;

ALTER TABLE localized_expressions
    ADD CONSTRAINT localized_expressions_audio_fk
    FOREIGN KEY (audio_asset_id) REFERENCES media_assets(id) ON DELETE SET NULL;
ALTER TABLE example_sentences
    ADD CONSTRAINT example_sentences_audio_fk
    FOREIGN KEY (audio_asset_id) REFERENCES media_assets(id) ON DELETE SET NULL;
ALTER TABLE conversation_messages
    ADD CONSTRAINT conversation_messages_audio_fk
    FOREIGN KEY (audio_asset_id) REFERENCES media_assets(id) ON DELETE SET NULL;

CREATE TABLE subscriptions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plan            TEXT NOT NULL CHECK (plan IN ('free', 'premium_monthly', 'premium_annual', 'family', 'student')),
    status          TEXT NOT NULL CHECK (status IN ('trialing', 'active', 'past_due', 'cancelled', 'expired')),
    provider        TEXT NOT NULL CHECK (provider IN ('razorpay', 'google_play', 'app_store', 'manual')),
    provider_ref    TEXT,
    current_period_start TIMESTAMPTZ,
    current_period_end   TIMESTAMPTZ,
    cancel_at_period_end BOOLEAN NOT NULL DEFAULT FALSE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (provider, provider_ref)
);
CREATE INDEX subscriptions_user_idx ON subscriptions(user_id);
CREATE TRIGGER subscriptions_updated_at BEFORE UPDATE ON subscriptions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Plan entitlements, data-driven so limits can change without deploys.
CREATE TABLE plan_entitlements (
    plan            TEXT NOT NULL,
    entitlement     TEXT NOT NULL,                  -- 'ai_turns_per_day', 'voice_minutes_per_day'
    limit_value     INTEGER,                        -- NULL = unlimited
    PRIMARY KEY (plan, entitlement)
);
INSERT INTO plan_entitlements (plan, entitlement, limit_value) VALUES
    ('free', 'ai_turns_per_day', 30),
    ('free', 'voice_minutes_per_day', 5),
    ('free', 'premium_scenarios', 0),
    ('premium_monthly', 'ai_turns_per_day', 400),
    ('premium_monthly', 'voice_minutes_per_day', 60),
    ('premium_monthly', 'premium_scenarios', NULL),
    ('premium_annual', 'ai_turns_per_day', 400),
    ('premium_annual', 'voice_minutes_per_day', 60),
    ('premium_annual', 'premium_scenarios', NULL);

-- Durable PostgreSQL job queue (consumed with FOR UPDATE SKIP LOCKED).
CREATE TABLE jobs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    queue           TEXT NOT NULL DEFAULT 'default',
    kind            TEXT NOT NULL,                  -- 'session_summary', 'recompute_mastery', 'user_export'...
    payload         JSONB NOT NULL DEFAULT '{}',
    status          TEXT NOT NULL DEFAULT 'pending'
                    CHECK (status IN ('pending', 'running', 'succeeded', 'failed', 'dead')),
    attempts        INTEGER NOT NULL DEFAULT 0,
    max_attempts    INTEGER NOT NULL DEFAULT 5,
    run_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at       TIMESTAMPTZ,
    locked_by       TEXT,
    last_error      TEXT,
    dedupe_key      TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at     TIMESTAMPTZ
);
CREATE INDEX jobs_ready_idx ON jobs(queue, run_at) WHERE status = 'pending';
CREATE UNIQUE INDEX jobs_dedupe_uq ON jobs(dedupe_key) WHERE dedupe_key IS NOT NULL AND status IN ('pending', 'running');

CREATE TABLE data_requests (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind            TEXT NOT NULL CHECK (kind IN ('export', 'delete_account', 'delete_conversations', 'delete_recordings')),
    status          TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'completed', 'failed')),
    result_asset_id UUID REFERENCES media_assets(id) ON DELETE SET NULL,
    requested_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at    TIMESTAMPTZ
);

CREATE TABLE device_tokens (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform        TEXT NOT NULL CHECK (platform IN ('android', 'ios', 'web')),
    token           TEXT NOT NULL UNIQUE,
    last_seen_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Security-relevant events; no message content.
CREATE TABLE audit_log (
    id              BIGSERIAL PRIMARY KEY,
    actor_user_id   UUID,
    action          TEXT NOT NULL,                  -- 'auth.login', 'auth.token_reuse', 'content.publish'
    target_type     TEXT,
    target_id       TEXT,
    ip              INET,
    metadata        JSONB NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_actor_idx ON audit_log(actor_user_id, created_at DESC);

-- Staff roles for the content portal.
CREATE TABLE staff_roles (
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            TEXT NOT NULL CHECK (role IN ('admin', 'content_editor', 'language_reviewer')),
    language_code   TEXT REFERENCES languages(code),  -- reviewers are scoped to a language
    granted_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE NULLS NOT DISTINCT (user_id, role, language_code)
);
