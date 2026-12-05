# Mozhi: module-by-module implementation plan

This plan turns the PRD into buildable work. It is organised by phase, then by
crate. Each item names the crate that owns it, the tables it touches, and what
"done" means. Status markers:

- **✅ Done**: implemented in this repository and covered by unit or integration tests.
- **🟡 Partial**: interface or core logic exists; integration work remains.
- **⬜ Todo**: not started.

Guiding rules (from PRD §19):

1. The learning engine works with no LLM. Grading, XP, progression and
   recommendations are deterministic Rust code.
2. Every progress record hangs off `learning_path_id`. Directions never share progress.
3. One course per **target** language; instructional text per **teaching**
   language; translations from the shared concept library. This is how 12
   directions work without 12 catalogs.
4. Crates depend inward: `core` ← domain crates ← `apps/*`. Domain crates never
   depend on `axum`. Pure-logic crates (`adaptation`, `assessment`,
   `gamification::{rules, streak}`) have no I/O at all.

---

## Crate dependency map

```
apps/api ──► auth, users, languages, learning, curriculum, conversations,
             ai_tutor, adaptation, gamification, database, config, core
apps/worker ─► database, config  (+ ai_tutor, conversations as jobs grow)

conversations ─► ai_tutor ─► core
learning ─────► adaptation ─► core
curriculum, users, languages, auth, gamification ─► core
speech, assessment, notifications, analytics ─► core   (consumed in later phases)
```

---

## Phase 1: Platform foundation

| # | Item | Crate / location | Tables | Status |
|---|------|------------------|--------|--------|
| 1.1 | Cargo workspace, 16 domain crates, 2 binaries | `/` | — | ✅ |
| 1.2 | Full schema as 9 ordered migrations, embedded and run at API startup | `migrations/`, `database` | all | ✅ |
| 1.3 | Typed config from env; secrets have no defaults; redacted `Debug` | `config` | — | ✅ |
| 1.4 | Domain primitives: `LanguageCode`, `Direction` (rejects src = tgt), `Skill`, `Band` → `TeachingMode` | `core` | — | ✅ |
| 1.5 | Error model with stable codes → HTTP mapping; internal detail never leaked | `core::error`, `api::error` | — | ✅ |
| 1.6 | Argon2id hashing (blocking pool), password policy | `auth::password` | `users` | ✅ |
| 1.7 | HS256 access JWT (15 min) + opaque refresh tokens, SHA-256 at rest, rotation, family revocation on reuse, audit row | `auth` | `refresh_tokens`, `audit_log` | ✅ |
| 1.8 | Register / login (timing-equalised) / refresh / logout | `api::routes::auth` | `users`, `user_preferences`, `streaks` | ✅ |
| 1.9 | Language registry + 12 directions with content availability | `languages` | `languages`, `learning_directions`, view `direction_content_coverage` | ✅ |
| 1.10 | Learning paths: create (seeds 7 skill rows, attaches published course, activates), list, get (ownership → 404), update, activate | `learning` | `learning_paths`, `skill_mastery`, `user_preferences` | ✅ |
| 1.11 | `GET /me`, `DELETE /me` (revoke sessions + `data_requests` row) | `users` | `users`, `data_requests` | ✅ |
| 1.12 | Request id, tracing (JSON in prod), CORS allow-list, 1 MiB body limit, 30 s timeout, graceful shutdown | `apps/api` | — | ✅ |
| 1.13 | `/health`, `/ready` (DB only; AI is not a readiness dependency) | `apps/api` | — | ✅ |
| 1.14 | PostgreSQL job queue worker (`SKIP LOCKED`, backoff, dead-letter) | `apps/worker` | `jobs` | ✅ |
| 1.15 | Rate limiting: in-memory fixed window per IP: `/auth/*` 10/min, writes 120/min; `TRUST_PROXY` for `X-Forwarded-For`. Move to Redis when running more than one API instance | `apps/api::rate_limit` | — | ✅ (in-memory) |
| 1.16 | Google / Apple sign-in (verify ID token against provider JWKS) | `auth`, `users` | `oauth_identities` | ⬜ |
| 1.17 | `PATCH /me` preferences; email verification flow | `users` | `user_preferences`, `users` | ⬜ |
| 1.18 | Serve `docs/api/openapi.yaml` at `/api/v1/openapi.yaml`; CI test asserting every implemented route appears in it. Later, optionally generate from `utoipa` annotations | `apps/api`, CI | — | ⬜ |
| 1.19 | Integration tests: `sqlx::test` per-test databases, full journeys in `apps/api/tests/journey.rs` (`--features db-tests`); replaced `scripts/smoke.sh` | `apps/api/tests` | — | ✅ |
| 1.20 | Flutter app: port of the web client following [client-architecture.md](client-architecture.md) (same VMs, ARB strings from the i18n table, native on-device tutor engine) | `mobile/` | — | ⬜ (after web) |
| 1.21 | Next.js client: static export; framework-free `core/` (API client, session, VMs, tutor) + React screens: welcome, onboarding, home, course, lesson player, practice, chat, progress, profile. Remaining: refresh token in an `HttpOnly` cookie (now localStorage), offline attempt queue, placement UI | `web/` | — | 🟡 |
| 1.22 | CI: `fmt`, `clippy -D warnings`, tests with Postgres service, `cargo audit`, build container | CI | — | ⬜ |

**Exit criteria:** a user can register on mobile or web, choose any of the 12
directions, switch between paths, and see the same state on both clients.

---

## Phase 2: Learning engine

| # | Item | Crate | Tables | Status |
|---|------|-------|--------|--------|
| 2.1 | Deterministic grading for MC, translate, fill-blank, listen-type, reorder, match-pairs (partial credit); Indic-aware normalisation (danda) | `curriculum::grading` | — | ✅ |
| 2.2 | Lesson delivery per direction: teaching-language text with target-language fallback, source-language expression from concept library, answer keys stripped | `curriculum::lessons` | `lessons`, `*_localizations`, `localized_expressions` | ✅ |
| 2.3 | Attempts: idempotent on `client_attempt_id`, client clock clamped, server-side grading authoritative, exercise must belong to path's target course | `learning::attempts`, `api` | `learning_attempts` | ✅ |
| 2.4 | XP ledger (idempotency key, daily roll-up in user's timezone) | `gamification::ledger` | `xp_transactions`, `daily_activity` | ✅ |
| 2.5 | Skill mastery update per attempt (evidence-weighted EWMA) | `adaptation::mastery`, `learning` | `skill_mastery` | ✅ |
| 2.6 | Lesson sessions: start / complete → `lesson_progress` (best score kept), lesson XP, activity minutes, next lesson unlocks | `learning::sessions` | `lesson_sessions`, `lesson_progress` | ✅ |
| 2.7 | Course map endpoint with lock state (first lesson open; each next unlocks on completion; only lessons published in the teaching language) | `curriculum::course_map` | `courses` … `lessons`, `lesson_progress` | ✅ |
| 2.8 | Exercise content schema validation per kind (serde enums), enforced on publish | `curriculum` | `exercises` | ⬜ |
| 2.9 | Write mistakes from wrong attempts to `learner_errors` with taxonomy codes from exercise metadata | `learning` | `learner_errors`, `learner_error_patterns` | ⬜ |
| 2.10 | Placement test: staircase item selection + per-skill scoring → `proficiency_profiles`, sets path band | `assessment` (logic ✅), `api` | `assessments`, `assessment_items`, `assessment_responses`, `assessment_skill_results` | 🟡 |
| 2.11 | Content portal API (staff roles): CRUD concepts/expressions/lessons, review workflow, publish = new course version | `curriculum`, new `apps/admin` routes | `content_reviews`, `staff_roles` | ⬜ |
| 2.12 | Offline: lesson bundle endpoint (lesson + audio URLs + ETag); clients queue attempts and replay | `curriculum`, clients | — | ⬜ |
| 2.13 | Author A1 beginner content: 4 target courses × 3 teaching languages, reviewed by native speakers | content team | — | ⬜ |

**Exit criteria:** every direction has a usable, reviewed beginner path;
progress persists and syncs; placement sets a starting band.

---

## Phase 3: AI tutor (text)

| # | Item | Crate | Tables | Status |
|---|------|-------|--------|--------|
| 3.1 | Tutor contract: structured `TutorTurn` with categories, severity, taxonomy codes; `validate` + `sanitize` (corrections capped by band). No `LanguageModel` trait: the server never calls a model | `ai_tutor` | — | ✅ |
| 3.2 | Versioned prompt (`tutor-web-v1`): band-based immersion ratio, explanations in teaching language, learner text delimited, injection guard. Lives in the client | `web/src/core/tutor/prompt.ts` | — | ✅ |
| 3.3 | Deterministic rules tutor (no model) as the always-available fallback | `web/src/core/tutor/rules_engine.ts` | — | ✅ |
| 3.4 | Turn recording: client posts a generated turn with `client_turn_id`; server validates, sanitizes, stores both messages, feedback, errors, patterns, usage (engine kind/model) in one transaction; replay-safe | `conversations` | `conversation_*`, `message_feedback`, `learner_errors`, `learner_error_patterns`, `ai_usage_events` | ✅ |
| 3.5 | REST transport: `GET /conversations/{id}` (context for the prompt), `POST /conversations/{id}/turns`. WebSocket removed: streaming is local | `api::routes::conversations` | — | ✅ |
| 3.6 | Conversation XP (≥ 2 words, daily cap; mistakes never cost XP), activity seconds, advisory skill updates (weight 0.25 for client evaluations) | `gamification`, `api` | `xp_transactions`, `skill_mastery`, `daily_activity` | ✅ |
| 3.7 | On-device engine (web): WebLLM on WebGPU in a worker, JSON-schema constrained output, streamed reply, model choice (Qwen3 1.7B default, Gemma 4 E2B, Qwen3 0.6B), cached download, rules fallback. Not yet tested on real GPUs | `web/src/core/tutor/web` | — | 🟡 |
| 3.8 | On-device engine (Flutter): native runtime (MediaPipe LLM Inference or llama.cpp binding) implementing the same `TutorEngine` | `mobile/` | — | ⬜ |
| 3.9 | Streaming: local token streaming with the reply extracted from partial JSON (`partialReply`) | `web/src/core/tutor` | — | ✅ |
| 3.10 | Session summary: generate on the client at session end and post it (server stores, never generates) | client, `conversations` | `conversation_sessions.summary` | ⬜ |
| 3.11 | "Explain in my language": local model call over a stored correction; no endpoint needed | client | — | ⬜ |
| 3.12 | Scenario catalogue endpoint filtered by band (premium gating still to do) | `conversations` | `conversation_scenarios*` | ✅ (no gating) |
| 3.13 | Error-taxonomy registry per target language (seeded table + validation) | `curriculum` | new `error_taxonomy` table | ⬜ |
| 3.14 | Evaluation harness: golden learner utterances per direction with expected categories; run each on-device model in a headless WebGPU browser on every prompt or model change; track correction precision per language | `web/evals` | — | ⬜ |
| 3.15 | Atomic quota (Redis `INCR` with TTL) instead of count query. Less urgent now that inference costs the server nothing | `conversations` | — | ⬜ |
| 3.16 | Conversation retention job (honour `conversation_retention_days`) | `apps/worker` | `conversation_*` | ⬜ |

**Exit criteria:** contextual conversations in all four target languages, with
corrections that separate grammar, vocabulary and natural expression,
explained in the teaching language; lessons unaffected by provider outages.

---

## Phase 4: Voice

| # | Item | Crate | Status |
|---|------|-------|--------|
| 4.1 | `SpeechRecognizer`, `SpeechSynthesizer`, `PronunciationAssessor` traits; intelligibility-based scoring model | `speech` | ✅ (interfaces) |
| 4.2 | Storage abstraction (`local` / S3-compatible), signed URLs, `media_assets` metadata, retention via `expires_at` | new `storage` module in `database` or own crate | ⬜ |
| 4.3 | STT/TTS adapters chosen by evaluation on Indian-English, Hindi, Tamil, Telugu accents and code-switching | `speech::providers` | ⬜ |
| 4.4 | TTS cache keyed by (text, language, voice, rate) | `speech` | ⬜ |
| 4.5 | `speak_phrase` / `listen_*` grading via speech service; transcripts stored with confidence, never treated as ground truth | `curriculum`, `speech` | ⬜ |
| 4.6 | Voice turns over WebSocket (binary audio frames → STT → tutor → TTS) with text fallback | `api`, `conversations` | ⬜ |
| 4.7 | Recording storage only with `store_voice_recordings` opt-in | `users`, `speech` | ⬜ |

## Phase 5: Adaptive intelligence

| # | Item | Crate | Status |
|---|------|-------|--------|
| 5.1 | Rules-based recommender with reasons (PRD §14.2), evidence thresholds, band advancement on demonstrated mastery | `adaptation::recommend` | ✅ |
| 5.2 | SM-2 spaced repetition | `adaptation::srs` | ✅ (logic) |
| 5.3 | Review queue endpoint + schedule updates from attempts | `learning`, `api` | ⬜ |
| 5.4 | Error-pattern decay job; mark patterns resolved after N clean uses | `apps/worker` | 🟡 (decay job) |
| 5.5 | Apply `AdvanceBand` (with periodic assessment confirmation) → path band, teaching mode | `learning`, `assessment` | ⬜ |
| 5.6 | Periodic assessments with per-skill reports; CEFR rubric for English, language-specific rubrics for hi/ta/te | `assessment` | ⬜ |
| 5.7 | Personalised lesson ordering from recommendation | `curriculum`, `adaptation` | ⬜ |
| 5.8 | Later: Bayesian knowledge tracing behind the same `recommend` signature, A/B compared against the rules | `adaptation` | ⬜ |

## Phase 6: Engagement and launch

| # | Item | Crate | Status |
|---|------|-------|--------|
| 6.1 | XP rules, streak maths with freezes (pure, tested) | `gamification` | ✅ |
| 6.2 | Daily goal tracking (active seconds: lesson minutes, 45 s per turn) → `goal_met` → streak update, in the user's timezone | `gamification::activity` | ✅ |
| 6.3 | Achievements engine (criteria JSON evaluated on events) | `gamification` | ⬜ |
| 6.4 | Weekly leagues: cohort assignment (Monday IST), promotion/demotion job | `gamification`, worker | ⬜ |
| 6.5 | Daily quests | `gamification` | ⬜ |
| 6.6 | Subscriptions: Razorpay (web), Play Billing, App Store; server-side receipt validation and webhooks | new `billing` crate | ⬜ |
| 6.7 | Notifications: reminders in user timezone, streak-at-risk, reviews due | `notifications`, worker | 🟡 (interfaces) |
| 6.8 | Analytics events (ids/enums only) → warehouse | `analytics` | 🟡 (event types) |
| 6.9 | Data export job; hard-delete job after grace period | worker | ⬜ |
| 6.10 | Observability: OpenTelemetry traces, Prometheus metrics (AI latency separate from API latency), error tracking, encrypted backups with restore drills | ops | ⬜ |
| 6.11 | Load test to 1,000 concurrent users; verify p95 targets from PRD §16 | ops | ⬜ |

---

## Milestone 1 (PRD §21) traceability

| Step | Backend status | Where |
|------|----------------|-------|
| 1. Register | ✅ | `POST /auth/register` |
| 2. Select familiar language | ✅ | `familiar_language` on register; `source` of path |
| 3. Select target language | ✅ | `POST /learning-paths` |
| 4. Proficiency assessment | 🟡 scoring logic only; no endpoint or UI | 2.10 |
| 5. Personalised learning path | ✅ path, recommendation, course map (web) | 2.7, 5.1 |
| 6. Start a lesson | ✅ sessions, attempts, completion (web lesson player) | 2.2, 2.3, 2.6 |
| 7. Practise with AI tutor | ✅ on-device (WebLLM) or rules tutor; GPU path untested | 3.4, 3.7 |
| 8. Explanations & corrections | ✅ structured, teaching language | 3.1, 3.2 |
| 9. Earn XP | ✅ | 2.4, 3.6 |
| 10. Progress on mobile + web | ✅ API + web; Flutter pending | `GET /progress`, 1.20, 1.21 |

The backend half of steps 1–3 and 5–10 is verified by `apps/api/tests/journey.rs`
against real PostgreSQL databases.

## Recommended next sprint

Done in the previous sprint: 1.19, 1.15, 2.6, 2.7, 6.2, the on-device tutor
redesign (3.x) and most of the web client (1.21).

1. Try the WebLLM path on real hardware (desktop Chrome, a mid-range Android
   phone in Chrome) and record load time, tokens/s and JSON validity.
2. 3.14 evaluation set per direction, starting with ta → en and en → ta.
3. 2.10 placement endpoint + web UI.
4. 1.21 hardening: refresh token in an `HttpOnly` cookie, offline attempt queue.
5. 1.20 Flutter app, ported from `web/src/core` per docs/client-architecture.md.
