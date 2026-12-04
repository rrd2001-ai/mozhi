-- 0007: Placement and periodic assessments. Results are per skill.

CREATE TABLE assessments (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    learning_path_id UUID NOT NULL REFERENCES learning_paths(id) ON DELETE CASCADE,
    kind            TEXT NOT NULL CHECK (kind IN ('placement', 'checkpoint', 'periodic')),
    rubric_version  TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'in_progress'
                    CHECK (status IN ('in_progress', 'completed', 'abandoned')),
    started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at    TIMESTAMPTZ
);
CREATE INDEX assessments_path_idx ON assessments(learning_path_id, started_at DESC);

-- Item bank (per target language), calibrated difficulty for adaptive placement.
CREATE TABLE assessment_items (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    target_language TEXT NOT NULL REFERENCES languages(code),
    skill           TEXT NOT NULL REFERENCES skills(code),
    band            TEXT NOT NULL CHECK (band IN ('A1','A2','B1','B2','C1','C2')),
    kind            TEXT NOT NULL,                  -- same vocabulary as exercises.kind
    content         JSONB NOT NULL,
    difficulty      REAL NOT NULL DEFAULT 0,        -- logit scale for later IRT
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','in_review','approved','published','retired'))
);
CREATE INDEX assessment_items_lookup_idx ON assessment_items(target_language, skill, band) WHERE status = 'published';

CREATE TABLE assessment_responses (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    assessment_id   UUID NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    item_id         UUID NOT NULL REFERENCES assessment_items(id),
    response        JSONB NOT NULL,
    score           REAL NOT NULL CHECK (score BETWEEN 0 AND 1),
    grader          TEXT NOT NULL CHECK (grader IN ('deterministic', 'ai_assisted', 'speech', 'human')),
    answered_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (assessment_id, item_id)
);

CREATE TABLE assessment_skill_results (
    assessment_id   UUID NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    skill           TEXT NOT NULL REFERENCES skills(code),
    band            TEXT NOT NULL CHECK (band IN ('A1','A2','B1','B2','C1','C2')),
    score           REAL NOT NULL CHECK (score BETWEEN 0 AND 1),
    items_answered  INTEGER NOT NULL,
    PRIMARY KEY (assessment_id, skill)
);

ALTER TABLE proficiency_profiles
    ADD CONSTRAINT proficiency_profiles_assessment_fk
    FOREIGN KEY (assessment_id) REFERENCES assessments(id) ON DELETE SET NULL;
