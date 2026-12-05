# Mozhi

Learn English, Hindi, Tamil or Telugu through any other of the four: 12
learning directions, conversation-first, with adaptive bilingual teaching.

This repository holds the Rust backend (modular monolith), the PostgreSQL
schema, the API contract, and the Next.js web client. The AI tutor runs on
the learner's device (WebLLM in the browser, with a rule-based fallback); no
AI provider or API key is used. A Flutter app will follow, ported from the
web client's framework-free core.

| Document | Contents |
|----------|----------|
| [docs/architecture.md](docs/architecture.md) | Crates, how 12 directions are modelled, schema overview, request lifecycle, security notes |
| [docs/api/openapi.yaml](docs/api/openapi.yaml) | REST contract (implemented and planned endpoints) |
| [docs/client-architecture.md](docs/client-architecture.md) | Web client layers, on-device tutor, Flutter porting map |
| [docs/implementation-plan.md](docs/implementation-plan.md) | Phase-by-phase, crate-by-crate plan with status and Milestone 1 traceability |
| [migrations/](migrations/) | Schema (10 ordered migrations) |

## Layout

```
apps/api        Axum HTTP server (runs migrations on start)
apps/worker     PostgreSQL job-queue worker
crates/         core, config, database, auth, users, languages, learning,
                curriculum, conversations, ai_tutor, adaptation, speech,
                assessment, gamification, notifications, analytics
migrations/     SQL migrations (embedded into the API binary)
config/seed/    Development seed data (not reviewed content)
web/            Next.js client (static export) with the in-browser tutor
```

## Run locally

Requirements: Rust 1.80+, PostgreSQL 15+ (or Docker), Node 20+ for the web client.

```sh
cp .env.example .env            # then set JWT_SECRET
docker compose up -d postgres   # or use a local PostgreSQL
set -a; source .env; set +a
cargo run -p mozhi-api          # applies migrations, listens on :8080

# in another shell
psql "$DATABASE_URL" -f config/seed/dev_seed.sql
cd web && npm install && npm run dev   # http://localhost:3000
```

The seed contains one ta → en lesson and one restaurant scenario (not
reviewed content). Sign up with Tamil as your language and pick English.

## Develop

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace          # unit tests; no database needed
DATABASE_URL=postgres://… cargo test -p mozhi-api --features db-tests   # journeys on real PostgreSQL
cd web && npm test && npm run typecheck
```

Principles the code follows (PRD §19): the learning engine works without an
LLM; scoring, XP and progression are deterministic; all progress is scoped
to a learning path; AI evaluations from devices are advisory evidence only.
