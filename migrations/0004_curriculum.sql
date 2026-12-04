-- 0004: Multilingual curriculum.
--
-- How 12 directions are served without 12 catalogs:
--   * concepts are language-independent communicative units;
--   * localized_expressions give each concept's form in each language;
--   * a course is authored once per TARGET language (4 courses), structured
--     as levels -> units -> lessons -> exercises;
--   * the instructional text a learner reads (explanations, prompts, hints)
--     is stored per TEACHING language in *_localizations tables;
--   * translation exercises resolve the source-language side from the concept
--     library at delivery time.
-- A direction (src -> tgt) is usable when the tgt course has published
-- localizations in the path's teaching language (see direction_content_coverage).

-- Every reviewable row moves through this lifecycle.
-- draft -> in_review -> approved -> published -> retired
CREATE TABLE concepts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug            TEXT NOT NULL UNIQUE,           -- 'greeting.general', 'food.order.request'
    kind            TEXT NOT NULL CHECK (kind IN ('word', 'phrase', 'sentence_pattern', 'grammar_point', 'function')),
    meaning         TEXT NOT NULL,                  -- semantic gloss, editor-facing (English)
    context_notes   TEXT,
    domain          TEXT,                           -- food, travel, workplace...
    difficulty      SMALLINT NOT NULL DEFAULT 1 CHECK (difficulty BETWEEN 1 AND 10),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER concepts_updated_at BEFORE UPDATE ON concepts
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE localized_expressions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    concept_id      UUID NOT NULL REFERENCES concepts(id) ON DELETE CASCADE,
    language_code   TEXT NOT NULL REFERENCES languages(code),
    text_native     TEXT NOT NULL,                  -- native script
    transliteration TEXT,                           -- Latin-script romanization
    ipa             TEXT,
    register        TEXT NOT NULL DEFAULT 'neutral'
                    CHECK (register IN ('formal', 'neutral', 'informal', 'colloquial')),
    is_primary      BOOLEAN NOT NULL DEFAULT FALSE, -- preferred form for this concept+language
    -- Contextual difference from the concept gloss: translations are related, not interchangeable.
    usage_notes     TEXT,
    grammar         JSONB NOT NULL DEFAULT '{}',    -- pos, gender, number, case, verb class...
    audio_asset_id  UUID,                           -- FK added in 0009
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','in_review','approved','published','retired')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX localized_expressions_concept_idx ON localized_expressions(concept_id, language_code);
CREATE UNIQUE INDEX localized_expressions_primary_uq
    ON localized_expressions(concept_id, language_code, register) WHERE is_primary;
CREATE TRIGGER localized_expressions_updated_at BEFORE UPDATE ON localized_expressions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE example_sentences (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    expression_id   UUID NOT NULL REFERENCES localized_expressions(id) ON DELETE CASCADE,
    text_native     TEXT NOT NULL,
    transliteration TEXT,
    -- Parallel sentences in other languages share a group id.
    parallel_group_id UUID,
    audio_asset_id  UUID,
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','in_review','approved','published','retired')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX example_sentences_expression_idx ON example_sentences(expression_id);
CREATE INDEX example_sentences_group_idx ON example_sentences(parallel_group_id);

-- Vocabulary items are the trackable unit for spaced repetition in a target language.
CREATE TABLE vocabulary_items (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    expression_id   UUID NOT NULL UNIQUE REFERENCES localized_expressions(id) ON DELETE CASCADE,
    frequency_rank  INTEGER,
    band            TEXT NOT NULL DEFAULT 'A1' CHECK (band IN ('A1','A2','B1','B2','C1','C2')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Course structure (authored per target language, versioned)

CREATE TABLE courses (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    target_language TEXT NOT NULL REFERENCES languages(code),
    slug            TEXT NOT NULL,
    version         INTEGER NOT NULL DEFAULT 1,
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','in_review','approved','published','retired')),
    published_at    TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (target_language, slug, version)
);
-- At most one published version per course slug.
CREATE UNIQUE INDEX courses_one_published_uq
    ON courses(target_language, slug) WHERE status = 'published';
CREATE TRIGGER courses_updated_at BEFORE UPDATE ON courses
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

ALTER TABLE learning_paths
    ADD CONSTRAINT learning_paths_current_course_fk
    FOREIGN KEY (current_course_id) REFERENCES courses(id) ON DELETE SET NULL;

CREATE TABLE course_levels (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    course_id   UUID NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    band        TEXT NOT NULL CHECK (band IN ('A1','A2','B1','B2','C1','C2')),
    position    SMALLINT NOT NULL,
    UNIQUE (course_id, position)
);

CREATE TABLE units (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    level_id    UUID NOT NULL REFERENCES course_levels(id) ON DELETE CASCADE,
    slug        TEXT NOT NULL,
    position    SMALLINT NOT NULL,
    communicative_goal TEXT NOT NULL,       -- 'Order food and drinks politely'
    UNIQUE (level_id, position)
);

CREATE TABLE lessons (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    unit_id         UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    slug            TEXT NOT NULL,
    position        SMALLINT NOT NULL,
    kind            TEXT NOT NULL DEFAULT 'core'
                    CHECK (kind IN ('core', 'conversation', 'review', 'checkpoint')),
    primary_skill   TEXT REFERENCES skills(code),
    estimated_minutes SMALLINT NOT NULL DEFAULT 7 CHECK (estimated_minutes BETWEEN 1 AND 60),
    scenario_id     UUID,                   -- FK added in 0006 (AI practice step)
    UNIQUE (unit_id, position)
);

CREATE TABLE lesson_concepts (
    lesson_id   UUID NOT NULL REFERENCES lessons(id) ON DELETE CASCADE,
    concept_id  UUID NOT NULL REFERENCES concepts(id),
    role        TEXT NOT NULL DEFAULT 'introduce' CHECK (role IN ('introduce', 'practice', 'review')),
    PRIMARY KEY (lesson_id, concept_id)
);

CREATE TABLE exercises (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    lesson_id       UUID NOT NULL REFERENCES lessons(id) ON DELETE CASCADE,
    position        SMALLINT NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN (
                        'introduce_word', 'multiple_choice', 'translate_to_target',
                        'translate_to_source', 'match_pairs', 'reorder_words',
                        'fill_blank', 'listen_select', 'listen_type',
                        'speak_phrase', 'free_write', 'ai_dialogue')),
    skill           TEXT NOT NULL REFERENCES skills(code),
    concept_id      UUID REFERENCES concepts(id),
    -- Language-neutral definition: target-language strings, concept refs,
    -- answer keys. Shape is per-kind and validated by the curriculum crate.
    content         JSONB NOT NULL,
    difficulty      SMALLINT NOT NULL DEFAULT 1 CHECK (difficulty BETWEEN 1 AND 10),
    UNIQUE (lesson_id, position)
);
CREATE INDEX exercises_concept_idx ON exercises(concept_id);

-- Instructional text per teaching language.
CREATE TABLE lesson_localizations (
    lesson_id           UUID NOT NULL REFERENCES lessons(id) ON DELETE CASCADE,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    title               TEXT NOT NULL,
    explanation_md      TEXT,               -- grammar/usage explanation
    status              TEXT NOT NULL DEFAULT 'draft'
                        CHECK (status IN ('draft','in_review','approved','published','retired')),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (lesson_id, teaching_language)
);

CREATE TABLE unit_localizations (
    unit_id             UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    title               TEXT NOT NULL,
    description         TEXT,
    status              TEXT NOT NULL DEFAULT 'draft'
                        CHECK (status IN ('draft','in_review','approved','published','retired')),
    PRIMARY KEY (unit_id, teaching_language)
);

CREATE TABLE exercise_localizations (
    exercise_id         UUID NOT NULL REFERENCES exercises(id) ON DELETE CASCADE,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    instruction         TEXT NOT NULL,      -- 'Translate this sentence'
    hints               JSONB NOT NULL DEFAULT '[]',
    feedback            JSONB NOT NULL DEFAULT '{}', -- per-distractor explanations
    status              TEXT NOT NULL DEFAULT 'draft'
                        CHECK (status IN ('draft','in_review','approved','published','retired')),
    PRIMARY KEY (exercise_id, teaching_language)
);

-- Grammar reference articles, explained per teaching language.
CREATE TABLE grammar_topics (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    target_language TEXT NOT NULL REFERENCES languages(code),
    concept_id      UUID REFERENCES concepts(id),
    slug            TEXT NOT NULL,
    band            TEXT NOT NULL CHECK (band IN ('A1','A2','B1','B2','C1','C2')),
    UNIQUE (target_language, slug)
);

CREATE TABLE grammar_topic_localizations (
    grammar_topic_id    UUID NOT NULL REFERENCES grammar_topics(id) ON DELETE CASCADE,
    teaching_language   TEXT NOT NULL REFERENCES languages(code),
    title               TEXT NOT NULL,
    body_md             TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'draft'
                        CHECK (status IN ('draft','in_review','approved','published','retired')),
    PRIMARY KEY (grammar_topic_id, teaching_language)
);

-- Human review trail. AI-generated content must pass review before publishing.
CREATE TABLE content_reviews (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    entity_type     TEXT NOT NULL,          -- 'localized_expression', 'exercise_localization', ...
    entity_key      TEXT NOT NULL,          -- primary key rendered as text
    language_code   TEXT NOT NULL REFERENCES languages(code),
    origin          TEXT NOT NULL CHECK (origin IN ('human', 'ai_generated', 'ai_assisted')),
    reviewer_id     UUID REFERENCES users(id),
    decision        TEXT NOT NULL CHECK (decision IN ('approved', 'changes_requested', 'rejected')),
    checks          JSONB NOT NULL DEFAULT '{}', -- {grammar:true, colloquial:true, pronunciation:false}
    comments        TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX content_reviews_entity_idx ON content_reviews(entity_type, entity_key);

-- Which directions have publishable beginner content right now.
CREATE VIEW direction_content_coverage AS
SELECT d.source_language,
       d.target_language,
       c.id AS course_id,
       count(DISTINCT l.id) AS lessons_total,
       count(DISTINCT ll.lesson_id) FILTER (WHERE ll.status = 'published') AS lessons_localized
FROM learning_directions d
LEFT JOIN courses c ON c.target_language = d.target_language AND c.status = 'published'
LEFT JOIN course_levels cl ON cl.course_id = c.id
LEFT JOIN units u ON u.level_id = cl.id
LEFT JOIN lessons l ON l.unit_id = u.id
LEFT JOIN lesson_localizations ll
       ON ll.lesson_id = l.id AND ll.teaching_language = d.source_language
GROUP BY d.source_language, d.target_language, c.id;
