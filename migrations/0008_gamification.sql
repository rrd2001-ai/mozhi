-- 0008: XP, streaks, goals, achievements, leagues, quests.
-- XP is an append-only ledger; balances are derived. idempotency_key prevents
-- double awards on retries and offline replays.

CREATE TABLE xp_transactions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    learning_path_id UUID REFERENCES learning_paths(id) ON DELETE SET NULL,
    amount          INTEGER NOT NULL CHECK (amount <> 0),
    reason          TEXT NOT NULL CHECK (reason IN ('lesson_complete', 'exercise', 'conversation_turn',
                        'conversation_complete', 'review', 'assessment', 'quest', 'achievement',
                        'streak_bonus', 'adjustment')),
    source_type     TEXT,
    source_id       UUID,
    idempotency_key TEXT NOT NULL UNIQUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX xp_transactions_user_idx ON xp_transactions(user_id, created_at DESC);

-- One row per user per local calendar day with any learning activity.
CREATE TABLE daily_activity (
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    activity_date   DATE NOT NULL,                  -- in the user's timezone
    xp_earned       INTEGER NOT NULL DEFAULT 0,
    active_seconds  INTEGER NOT NULL DEFAULT 0,
    lessons_completed INTEGER NOT NULL DEFAULT 0,
    conversation_turns INTEGER NOT NULL DEFAULT 0,
    goal_met        BOOLEAN NOT NULL DEFAULT FALSE,
    freeze_used     BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (user_id, activity_date)
);

CREATE TABLE streaks (
    user_id         UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    current_length  INTEGER NOT NULL DEFAULT 0,
    longest_length  INTEGER NOT NULL DEFAULT 0,
    last_goal_date  DATE,
    freezes_available SMALLINT NOT NULL DEFAULT 0,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE achievements (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code            TEXT NOT NULL UNIQUE,           -- 'first_conversation', 'streak_30'
    category        TEXT NOT NULL CHECK (category IN ('speaking', 'learning', 'streak', 'social', 'milestone')),
    criteria        JSONB NOT NULL,                 -- evaluated by gamification crate
    xp_reward       INTEGER NOT NULL DEFAULT 0,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE achievement_localizations (
    achievement_id  UUID NOT NULL REFERENCES achievements(id) ON DELETE CASCADE,
    language_code   TEXT NOT NULL REFERENCES languages(code),
    title           TEXT NOT NULL,
    description     TEXT NOT NULL,
    PRIMARY KEY (achievement_id, language_code)
);

CREATE TABLE user_achievements (
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    achievement_id  UUID NOT NULL REFERENCES achievements(id),
    learning_path_id UUID REFERENCES learning_paths(id) ON DELETE SET NULL,
    earned_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, achievement_id)
);

CREATE TABLE league_tiers (
    code            TEXT PRIMARY KEY,
    position        SMALLINT NOT NULL UNIQUE,
    promote_top     SMALLINT NOT NULL,
    demote_bottom   SMALLINT NOT NULL
);
INSERT INTO league_tiers (code, position, promote_top, demote_bottom) VALUES
    ('bronze', 1, 10, 0), ('silver', 2, 10, 5), ('gold', 3, 10, 5),
    ('sapphire', 4, 7, 5), ('ruby', 5, 5, 5), ('diamond', 6, 0, 5);

CREATE TABLE league_cohorts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tier            TEXT NOT NULL REFERENCES league_tiers(code),
    week_start      DATE NOT NULL,                  -- Monday, IST
    finalized_at    TIMESTAMPTZ
);
CREATE INDEX league_cohorts_week_idx ON league_cohorts(week_start, tier);

CREATE TABLE league_memberships (
    cohort_id       UUID NOT NULL REFERENCES league_cohorts(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    weekly_xp       INTEGER NOT NULL DEFAULT 0,
    final_rank      SMALLINT,
    outcome         TEXT CHECK (outcome IN ('promoted', 'stayed', 'demoted')),
    PRIMARY KEY (cohort_id, user_id)
);
CREATE INDEX league_memberships_rank_idx ON league_memberships(cohort_id, weekly_xp DESC);

CREATE TABLE quest_definitions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code            TEXT NOT NULL UNIQUE,           -- 'speak_5_turns', 'review_10_words'
    metric          TEXT NOT NULL,
    target_value    INTEGER NOT NULL CHECK (target_value > 0),
    xp_reward       INTEGER NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE user_daily_quests (
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    quest_date      DATE NOT NULL,
    quest_id        UUID NOT NULL REFERENCES quest_definitions(id),
    progress        INTEGER NOT NULL DEFAULT 0,
    completed_at    TIMESTAMPTZ,
    PRIMARY KEY (user_id, quest_date, quest_id)
);
