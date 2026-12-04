-- 0005: Attempts, lesson progress, spaced repetition.

CREATE TABLE lesson_sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    lesson_id       UUID NOT NULL REFERENCES lessons(id),
    started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at    TIMESTAMPTZ,
    score           REAL CHECK (score BETWEEN 0 AND 1),
    xp_awarded      INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX lesson_sessions_path_idx ON lesson_sessions(learning_path_id, started_at DESC);

-- Immutable answer log. client_attempt_id makes offline replays idempotent.
CREATE TABLE learning_attempts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    lesson_session_id UUID REFERENCES lesson_sessions(id) ON DELETE SET NULL,
    exercise_id     UUID NOT NULL REFERENCES exercises(id),
    client_attempt_id UUID NOT NULL,
    response        JSONB NOT NULL,
    is_correct      BOOLEAN NOT NULL,
    score           REAL NOT NULL CHECK (score BETWEEN 0 AND 1),
    grader          TEXT NOT NULL CHECK (grader IN ('deterministic', 'ai_assisted', 'speech')),
    duration_ms     INTEGER CHECK (duration_ms >= 0),
    answered_at     TIMESTAMPTZ NOT NULL,           -- client time (UTC), for offline sync
    received_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (learning_path_id, client_attempt_id)
);
CREATE INDEX learning_attempts_path_idx ON learning_attempts(learning_path_id, answered_at DESC);

CREATE TABLE lesson_progress (
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    lesson_id       UUID NOT NULL REFERENCES lessons(id),
    status          TEXT NOT NULL DEFAULT 'unlocked'
                    CHECK (status IN ('locked', 'unlocked', 'in_progress', 'completed')),
    best_score      REAL CHECK (best_score BETWEEN 0 AND 1),
    completions     INTEGER NOT NULL DEFAULT 0,
    last_completed_at TIMESTAMPTZ,
    PRIMARY KEY (learning_path_id, lesson_id)
);

-- Per-path, per-item review schedule (SM-2 family; see adaptation crate).
CREATE TABLE spaced_repetition (
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    item_type       TEXT NOT NULL CHECK (item_type IN ('vocabulary', 'concept', 'grammar')),
    item_id         UUID NOT NULL,
    ease_factor     REAL NOT NULL DEFAULT 2.5 CHECK (ease_factor >= 1.3),
    interval_days   REAL NOT NULL DEFAULT 0,
    repetitions     INTEGER NOT NULL DEFAULT 0,
    lapses          INTEGER NOT NULL DEFAULT 0,
    due_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_reviewed_at TIMESTAMPTZ,
    PRIMARY KEY (learning_path_id, item_type, item_id)
);
CREATE INDEX spaced_repetition_due_idx ON spaced_repetition(learning_path_id, due_at);
