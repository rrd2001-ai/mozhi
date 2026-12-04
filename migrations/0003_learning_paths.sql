-- 0003: Learning paths (one per user per direction) and the learner model.
-- All progress hangs off learning_path_id so directions never share progress.

CREATE TABLE skills (
    code        TEXT PRIMARY KEY,
    sort_order  SMALLINT NOT NULL
);
INSERT INTO skills (code, sort_order) VALUES
    ('speaking', 1), ('listening', 2), ('reading', 3), ('writing', 4),
    ('vocabulary', 5), ('grammar', 6), ('pronunciation', 7);

CREATE TABLE learning_paths (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    source_language     TEXT NOT NULL,
    target_language     TEXT NOT NULL,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    -- Teaching band chosen by the adaptive engine from demonstrated ability.
    -- It controls familiar-language support; it is not a certificate.
    proficiency_band    TEXT NOT NULL DEFAULT 'A1'
                        CHECK (proficiency_band IN ('A1','A2','B1','B2','C1','C2')),
    learning_mode       TEXT NOT NULL DEFAULT 'adaptive_hybrid'
                        CHECK (learning_mode IN ('adaptive_hybrid', 'immersion', 'guided')),
    daily_goal_minutes  SMALLINT NOT NULL DEFAULT 10 CHECK (daily_goal_minutes BETWEEN 5 AND 120),
    goals               TEXT[] NOT NULL DEFAULT '{}',   -- e.g. {conversation, workplace, interview}
    placement_status    TEXT NOT NULL DEFAULT 'pending'
                        CHECK (placement_status IN ('pending', 'skipped', 'completed')),
    current_course_id   UUID,                           -- FK added in 0004
    status              TEXT NOT NULL DEFAULT 'active'
                        CHECK (status IN ('active', 'paused', 'archived')),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (source_language, target_language)
        REFERENCES learning_directions(source_language, target_language),
    UNIQUE (user_id, source_language, target_language)
);
CREATE INDEX learning_paths_user_idx ON learning_paths(user_id);
CREATE TRIGGER learning_paths_updated_at BEFORE UPDATE ON learning_paths
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

ALTER TABLE user_preferences
    ADD CONSTRAINT user_preferences_active_path_fk
    FOREIGN KEY (active_learning_path_id) REFERENCES learning_paths(id) ON DELETE SET NULL;

-- Per-skill estimate. mastery in [0,1]; confidence grows with evidence.
CREATE TABLE skill_mastery (
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    skill           TEXT NOT NULL REFERENCES skills(code),
    mastery         REAL NOT NULL DEFAULT 0 CHECK (mastery BETWEEN 0 AND 1),
    confidence      REAL NOT NULL DEFAULT 0 CHECK (confidence BETWEEN 0 AND 1),
    evidence_count  INTEGER NOT NULL DEFAULT 0,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (learning_path_id, skill)
);

-- Snapshot history of proficiency estimates (from assessments or engine).
CREATE TABLE proficiency_profiles (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    source          TEXT NOT NULL CHECK (source IN ('placement', 'periodic_assessment', 'engine')),
    assessment_id   UUID,                           -- FK added in 0007
    overall_band    TEXT CHECK (overall_band IN ('A1','A2','B1','B2','C1','C2')),
    skill_bands     JSONB NOT NULL DEFAULT '{}',    -- {"speaking":"A2","reading":"B1",...}
    rubric_version  TEXT NOT NULL,                  -- CEFR for en; language-specific rubrics for hi/ta/te
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX proficiency_profiles_path_idx ON proficiency_profiles(learning_path_id, created_at DESC);
