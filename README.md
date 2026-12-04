# Mozhi

Learn English, Hindi, Tamil or Telugu through any other of the four: 12
learning directions, conversation-first, with adaptive bilingual teaching.

This repository holds the Rust backend (modular monolith), the PostgreSQL
schema, and the API contract shared by the Flutter and Next.js clients.

| Document | Contents |
|----------|----------|
| [docs/architecture.md](docs/architecture.md) | Crates, how 12 directions are modelled, schema overview, request lifecycle, security notes |
| [docs/api/openapi.yaml](docs/api/openapi.yaml) | REST + WebSocket contract (implemented and planned endpoints) |
| [docs/implementation-plan.md](docs/implementation-plan.md) | Phase-by-phase, crate-by-crate plan with status and Milestone 1 traceability |
| [migrations/](migrations/) | Schema (9 ordered migrations, 61 tables) |

## Layout

```
apps/api        Axum HTTP + WebSocket server (runs migrations on start)
apps/worker     PostgreSQL job-queue worker
crates/         core, config, database, auth, users, languages, learning,
                curriculum, conversations, ai_tutor, adaptation, speech,
                assessment, gamification, notifications, analytics
migrations/     SQL migrations (embedded into the API binary)
config/seed/    Development seed data (not reviewed content)
scripts/        smoke.sh: end-to-end API check
```

## Run locally

Requirements: Rust 1.80+, PostgreSQL 15+ (or Docker), `jq` for the smoke test.

```sh
cp .env.example .env            # then set JWT_SECRET
docker compose up -d postgres   # or use a local PostgreSQL
set -a; source .env; set +a
cargo run -p mozhi-api          # applies migrations, listens on :8080

# in another shell
psql "$DATABASE_URL" -f config/seed/dev_seed.sql
API=http://localhost:8080 scripts/smoke.sh
```

`AI_PROVIDER=mock` uses a deterministic offline tutor, so the full flow runs
with no API keys.

## Develop

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace          # unit tests; no database needed
```

Principles the code follows (PRD §19): the learning engine works without an
LLM; scoring, XP and progression are deterministic; all progress is scoped
to a learning path; AI providers sit behind traits.
