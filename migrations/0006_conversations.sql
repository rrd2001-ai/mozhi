-- 0006: AI conversation practice, feedback and learner errors.

CREATE TABLE conversation_scenarios (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug            TEXT NOT NULL UNIQUE,           -- 'restaurant.order_food'
    mode            TEXT NOT NULL CHECK (mode IN ('free', 'guided', 'role_play',
                        'grammar_focus', 'pronunciation', 'vocabulary_challenge')),
    domain          TEXT,                           -- food, travel, interview, workplace
    min_band        TEXT NOT NULL DEFAULT 'A1' CHECK (min_band IN ('A1','A2','B1','B2','C1','C2')),
    max_band        TEXT NOT NULL DEFAULT 'C2' CHECK (max_band IN ('A1','A2','B1','B2','C1','C2')),
    -- Language-neutral brief: roles, goals, required concepts, success criteria.
    brief           JSONB NOT NULL,
    is_premium      BOOLEAN NOT NULL DEFAULT FALSE,
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','in_review','approved','published','retired')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE conversation_scenario_localizations (
    scenario_id         UUID NOT NULL REFERENCES conversation_scenarios(id) ON DELETE CASCADE,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    title               TEXT NOT NULL,
    description         TEXT NOT NULL,
    PRIMARY KEY (scenario_id, teaching_language)
);

ALTER TABLE lessons
    ADD CONSTRAINT lessons_scenario_fk
    FOREIGN KEY (scenario_id) REFERENCES conversation_scenarios(id) ON DELETE SET NULL;

CREATE TABLE conversation_sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    scenario_id     UUID REFERENCES conversation_scenarios(id),
    mode            TEXT NOT NULL CHECK (mode IN ('free', 'guided', 'role_play',
                        'grammar_focus', 'pronunciation', 'vocabulary_challenge')),
    input_mode      TEXT NOT NULL DEFAULT 'text' CHECK (input_mode IN ('text', 'voice')),
    correction_style TEXT NOT NULL DEFAULT 'end_of_turn'
                    CHECK (correction_style IN ('inline', 'end_of_turn', 'end_of_session')),
    tutor_persona   TEXT NOT NULL DEFAULT 'friendly',
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'abandoned')),
    -- Snapshot of the band/teaching language used, so history stays interpretable.
    band_at_start   TEXT NOT NULL,
    teaching_language TEXT NOT NULL REFERENCES languages(code),
    summary         JSONB,                          -- end-of-session summary (structured)
    task_completed  BOOLEAN,
    started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at        TIMESTAMPTZ
);
CREATE INDEX conversation_sessions_path_idx ON conversation_sessions(learning_path_id, started_at DESC);

CREATE TABLE conversation_messages (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id      UUID NOT NULL REFERENCES conversation_sessions(id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('learner', 'tutor', 'system')),
    content         TEXT NOT NULL,
    language_code   TEXT REFERENCES languages(code),  -- detected language
    audio_asset_id  UUID,                              -- FK added in 0009
    transcript_confidence REAL,                        -- STT is evidence, not ground truth
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (session_id, seq)
);

-- Structured evaluation of one learner turn.
CREATE TABLE message_feedback (
    message_id      UUID PRIMARY KEY REFERENCES conversation_messages(id) ON DELETE CASCADE,
    understandable  BOOLEAN NOT NULL,
    natural_alternative TEXT,
    explanation     TEXT,                           -- in the teaching language
    scores          JSONB NOT NULL DEFAULT '{}',     -- {grammar:0.7, vocabulary:0.9, fluency:0.6, task:1}
    model_provider  TEXT NOT NULL,
    model_name      TEXT NOT NULL,
    prompt_version  TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Every observed mistake, from exercises or conversations.
CREATE TABLE learner_errors (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    source          TEXT NOT NULL CHECK (source IN ('exercise', 'conversation', 'assessment')),
    attempt_id      UUID REFERENCES learning_attempts(id) ON DELETE SET NULL,
    message_id      UUID REFERENCES conversation_messages(id) ON DELETE SET NULL,
    category        TEXT NOT NULL CHECK (category IN ('grammar', 'vocabulary', 'natural_expression',
                        'pronunciation', 'spelling', 'word_order', 'register', 'comprehension')),
    error_code      TEXT NOT NULL,                  -- taxonomy key, e.g. 'en.article.missing'
    severity        TEXT NOT NULL CHECK (severity IN ('minor', 'moderate', 'major')),
    excerpt         TEXT,
    correction      TEXT,
    concept_id      UUID REFERENCES concepts(id),
    occurred_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX learner_errors_path_idx ON learner_errors(learning_path_id, occurred_at DESC);
CREATE INDEX learner_errors_code_idx ON learner_errors(learning_path_id, error_code);

-- Rolling aggregate used to detect recurring mistakes cheaply.
CREATE TABLE learner_error_patterns (
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    error_code      TEXT NOT NULL,
    category        TEXT NOT NULL,
    occurrences     INTEGER NOT NULL DEFAULT 0,
    recent_occurrences INTEGER NOT NULL DEFAULT 0,  -- decayed count, recomputed by worker
    first_seen_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at     TIMESTAMPTZ,
    PRIMARY KEY (learning_path_id, error_code)
);

-- AI metering for usage limits and cost tracking.
CREATE TABLE ai_usage_events (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    capability      TEXT NOT NULL CHECK (capability IN ('chat', 'evaluate', 'translate', 'stt', 'tts', 'pronunciation', 'generate')),
    provider        TEXT NOT NULL,
    model           TEXT NOT NULL,
    input_units     INTEGER NOT NULL DEFAULT 0,     -- tokens or audio seconds
    output_units    INTEGER NOT NULL DEFAULT 0,
    latency_ms      INTEGER,
    succeeded       BOOLEAN NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ai_usage_events_user_day_idx ON ai_usage_events(user_id, created_at);
