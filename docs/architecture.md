# Mozhi: architecture and data model

Companion to the PRD. Covers how the code is organised, how the 12 learning
directions are modelled, and why the schema looks the way it does.

## 1. Runtime shape

```
Flutter (Android/iOS) ─┐                    ┌─► PostgreSQL (source of truth, job queue)
  on-device tutor      ├─► mozhi-api (Axum) ┼─► Redis (shared rate limits/quotas; later)
Next.js (web)  ────────┘        REST        └─► Object storage (audio; Phase 4)
  WebLLM tutor (WebGPU)
                          mozhi-worker ─────► PostgreSQL jobs (decay, exports, deletion)
```

The AI tutor runs **on the learner's device** (WebLLM in the browser, a
native runtime in Flutter, a rule-based fallback everywhere). The server
never calls a model and holds no AI provider keys. Clients send the
structured result of each turn; the server validates it, sanitizes it and
treats it as advisory evidence. See [client-architecture.md](client-architecture.md).

A **modular monolith**: one deployable API, one worker, sharing domain crates.
Each crate owns its tables and exposes plain async functions taking a `PgPool`.
A crate can be extracted into a service later by putting its public functions
behind HTTP; no other crate reads its tables directly.

## 2. Workspace

| Crate | Owns | Notes |
|-------|------|-------|
| `core` | `LanguageCode`, `Direction`, `Skill`, `Band`/`TeachingMode`, `Error` | No I/O. `Direction::new` rejects src = tgt. |
| `config` | env → `Config` | Secrets have no defaults. |
| `database` | pool, embedded migrations, helpers | Runtime-checked queries; switch to `query!` + offline mode later. |
| `auth` | Argon2id, JWT, refresh rotation | `refresh_tokens`, `audit_log`. |
| `users` | accounts, preferences, deletion request | `users`, `user_preferences`, `data_requests`. |
| `languages` | registry, directions, coverage | `languages`, `learning_directions`. |
| `learning` | learning paths, attempts, skill mastery writes | `learning_paths`, `skill_mastery`, `learning_attempts`, `lesson_*`. |
| `curriculum` | concept library, courses, lesson delivery, grading | `concepts` … `exercise_localizations`, `content_reviews`. |
| `conversations` | sessions, turn orchestration, error recording | `conversation_*`, `message_feedback`, `learner_error*`, `ai_usage_events`. |
| `ai_tutor` | tutor contract: `TutorTurn`, `EngineInfo`, validation and sanitizing of client-generated turns | No DB, no model calls. |
| `adaptation` | recommender, mastery maths, SRS | Pure functions. |
| `speech` | STT/TTS/pronunciation traits | Phase 4. |
| `assessment` | placement staircase, per-skill scoring | Pure functions. |
| `gamification` | XP rules, streaks, XP ledger | `xp_transactions`, `daily_activity`, `streaks`, leagues. |
| `notifications` | push interface | Phase 6. |
| `analytics` | event types (no private content) | Phase 6. |

The PRD names both `learning` and `curriculum`. The split used here is that
`curriculum` is *what can be learned* (shared, versioned, reviewed content)
and `learning` is *what this learner did* (per-path state).

## 3. Modelling 12 directions

Three separate language roles exist on every learning path:

| Role | Column | Meaning |
|------|--------|---------|
| Source / familiar | `learning_paths.source_language` | What the learner already knows. Part of the direction. |
| Target | `learning_paths.target_language` | What they are learning. Selects the course. |
| Teaching | `learning_paths.teaching_language` | Language of explanations. Defaults to source; can change (e.g. a Tamil speaker learning Telugu through English explanations). |

Content is factored so no direction needs its own catalogue:

```
concepts (language-independent: "greeting.general", "food.order.polite_request")
  └─ localized_expressions (en "Hello", hi "नमस्ते", ta "வணக்கம்", te "నమస్కారం")
        register, transliteration, usage_notes, grammar metadata, audio

courses (one per TARGET language, versioned, one published version at a time)
  └─ course_levels (band) └─ units └─ lessons └─ exercises (language-neutral content + concept_id)

lesson_localizations / unit_localizations / exercise_localizations
  keyed by (entity, TEACHING language)
```

Rendering lesson L for a path (src = ta, tgt = en, teach = ta):

1. L belongs to the English course, so it is valid for this target.
2. Titles, explanations and instructions come from the `ta` localization. If
   none is published, they fall back to the `en` (immersion) localization, and the
   response says which language was used.
3. For translation exercises, the Tamil side is resolved from the exercise's
   concept: `localized_expressions(concept, 'ta')`.

Authoring cost: 4 courses + 4 × 3 sets of instructional localizations, plus
expressions per concept, instead of 12 courses. `direction_content_coverage`
reports which directions have published content, so all 12 are always
selectable and clients can show "content coming soon" honestly.

Translations are **related, not interchangeable**: each expression carries
`register` and `usage_notes`, and a concept may have several expressions per
language (formal/informal), with one `is_primary` per register.

## 4. Schema overview (61 tables)

| Migration | Tables |
|-----------|--------|
| 0001 languages | `languages`, `learning_directions` (12 seeded) |
| 0002 identity | `users`, `oauth_identities`, `user_preferences`, `refresh_tokens` |
| 0003 learning paths | `skills` (7 seeded), `learning_paths`, `skill_mastery`, `proficiency_profiles` |
| 0004 curriculum | `concepts`, `localized_expressions`, `example_sentences`, `vocabulary_items`, `courses`, `course_levels`, `units`, `lessons`, `lesson_concepts`, `exercises`, `lesson_localizations`, `unit_localizations`, `exercise_localizations`, `grammar_topics`, `grammar_topic_localizations`, `content_reviews`, view `direction_content_coverage` |
| 0005 activity | `lesson_sessions`, `learning_attempts`, `lesson_progress`, `spaced_repetition` |
| 0006 conversations | `conversation_scenarios`, `conversation_scenario_localizations`, `conversation_sessions`, `conversation_messages`, `message_feedback`, `learner_errors`, `learner_error_patterns`, `ai_usage_events` |
| 0007 assessment | `assessments`, `assessment_items`, `assessment_responses`, `assessment_skill_results` |
| 0008 gamification | `xp_transactions`, `daily_activity`, `streaks`, `achievements`, `achievement_localizations`, `user_achievements`, `league_tiers`, `league_cohorts`, `league_memberships`, `quest_definitions`, `user_daily_quests` |
| 0009 platform | `media_assets`, `subscriptions`, `plan_entitlements`, `jobs`, `data_requests`, `device_tokens`, `audit_log`, `staff_roles` |

All PRD §12 core tables are present. `user_achievements`, `streaks` and
`xp_transactions` are per user; everything learning-related is per path.

### Conventions

- UUID primary keys (`gen_random_uuid()`), except reference tables keyed by code
  and the append-only `audit_log` (`BIGSERIAL`).
- `TIMESTAMPTZ` everywhere (stored UTC). Calendar days for streaks are computed
  in the user's IANA timezone (`user_preferences.timezone`).
- Enumerations are `TEXT` + `CHECK`, not PG enum types, so adding a value is a
  one-line migration with no type rewrite.
- Every reviewable content row has `status` (`draft → in_review → approved →
  published → retired`); delivery queries read only `published`.
- `ON DELETE CASCADE` from `users` and `learning_paths`, so account deletion
  removes all learner data in one statement. Curriculum is never cascaded from
  learner data.
- Audio lives in object storage; tables hold `media_assets` references.

### Correctness guarantees in the schema

| Guarantee | Mechanism |
|-----------|-----------|
| No same-language direction | `CHECK (source <> target)` on `learning_directions`; FK from `learning_paths` |
| One path per user per direction | `UNIQUE (user_id, source_language, target_language)` |
| No duplicate attempts from offline replay | `UNIQUE (learning_path_id, client_attempt_id)` |
| No double XP | `xp_transactions.idempotency_key UNIQUE` |
| One published course version | partial unique index `WHERE status = 'published'` |
| Ordered conversation history | `UNIQUE (session_id, seq)` |
| One pending job per dedupe key | partial unique index on `jobs(dedupe_key)` |
| Refresh token theft detection | `family_id` + `revoked_at` + `replaced_by` |

## 5. Request lifecycle: a conversation turn

```
client: GET /conversations/{id}  → persona, learner context, scenario, last 20 messages
client: local engine builds the prompt, generates a TutorTurn (reply streams locally)
POST /conversations/{id}/turns  {client_turn_id, learner_text, turn, engine}
  │ AuthUser extractor verifies JWT; write rate limit
  ├─ conversations::load_owned      session ⨝ path, scoped to user → 404 otherwise
  ├─ conversations::record_turn
  │    ├─ validate                  lengths, engine info, session active (409 otherwise)
  │    ├─ replay check              same client_turn_id → stored result, replayed: true
  │    ├─ sanitize                  clamp scores, cap corrections by band, normalise error codes
  │    └─ tx: learner + tutor messages, message_feedback (engine kind), learner_errors,
  │           error patterns, ai_usage_events (model, latency)
  ├─ gamification::ledger::award    idempotency key "turn:<message id>", daily cap
  ├─ gamification::activity::record 45 s per turn → goal met → streak
  └─ learning::observe_skill × 3    weight 0.25: client evaluations are weak evidence
```

The model never decides XP, mastery or band directly. It supplies evidence
that deterministic server code weighs, and because it runs on a device the
server does not control, that evidence counts for less than server-graded
lesson answers.

## 6. Security notes

- Passwords: Argon2id, hashed on the blocking pool; login equalises timing for unknown emails.
- Tokens: 15-minute access JWT; refresh tokens are 256-bit random, stored hashed, rotated, family-revoked on reuse.
- Ownership: every path-scoped query joins on `user_id`; foreign ids return 404, not 403.
- Answer keys are stripped server-side; grading happens on the server only.
- Client-generated tutor turns are validated against a strict schema and sanitized; error codes are normalised to `<lang>.<segment>…`. A modified client can inflate its own conversation feedback (capped XP, low mastery weight) but cannot affect lesson grading.
- Analytics events carry ids and enums only.
- Rate limiting: in-memory, per IP: 10/min on `/auth/*`, 120/min on writes. Set `TRUST_PROXY=true` only behind a proxy that sets `X-Forwarded-For`. Use Redis once there is more than one API instance.
- Web client: the refresh token is in `localStorage` for now (XSS-readable); moving it to an `HttpOnly` cookie is plan item 1.21.
