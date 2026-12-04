#!/usr/bin/env bash
# End-to-end smoke test of the Milestone 1 journey (ta -> en) against a running
# API loaded with config/seed/dev_seed.sql. Requires curl and jq.
#
#   API=http://localhost:8080 scripts/smoke.sh
set -euo pipefail

API="${API:-http://localhost:8080}"
V1="$API/api/v1"
EMAIL="smoke-$(date +%s)-$RANDOM@example.test"
LESSON=00000000-0000-4000-8000-000000000103
EX_MC=00000000-0000-4000-8000-000000000201
EX_TR=00000000-0000-4000-8000-000000000202
SCENARIO=00000000-0000-4000-8000-000000000301

step() { printf '\n== %s\n' "$*"; }
post() { curl -fsS -X POST "$V1$1" -H 'content-type: application/json' ${TOKEN:+-H "authorization: Bearer $TOKEN"} -d "$2"; }
get()  { curl -fsS "$V1$1" ${TOKEN:+-H "authorization: Bearer $TOKEN"}; }
uuid() { python3 -c 'import uuid; print(uuid.uuid4())'; }

step "health"
curl -fsS "$API/ready" | jq -c .

step "1. languages and the 12 directions"
get /languages | jq -c '{languages: [.languages[].code], directions: (.directions | length), available: [.directions[] | select(.content_available) | "\(.source)->\(.target)"]}'

step "2. register (familiar language: Tamil)"
AUTH=$(post /auth/register "{\"email\":\"$EMAIL\",\"password\":\"smoke-test-password\",\"display_name\":\"Smoke\",\"familiar_language\":\"ta\"}")
TOKEN=$(jq -r .tokens.access_token <<<"$AUTH")
REFRESH=$(jq -r .tokens.refresh_token <<<"$AUTH")
jq -c '.user | {id, display_name}' <<<"$AUTH"

step "3. create learning path ta -> en"
PATH_ID=$(post /learning-paths '{"direction":{"source":"ta","target":"en"},"daily_goal_minutes":10}' | tee /dev/stderr | jq -r .id)

step "   duplicate direction is rejected (409)"
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$V1/learning-paths" -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" -d '{"direction":{"source":"ta","target":"en"}}')
echo "HTTP $code"; [ "$code" = 409 ]

step "   same-language direction is rejected (422)"
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$V1/learning-paths" -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" -d '{"direction":{"source":"ta","target":"ta"}}')
echo "HTTP $code"; [ "$code" = 422 ]

step "4. lesson rendered for ta -> en (Tamil instructions, answers stripped)"
get "/lessons/$LESSON?learning_path_id=$PATH_ID" | jq -c '{title, teaching_language, exercises: [.exercises[] | {kind, instruction, prompt, source_expression}]}'

step "5. answer exercises (server-side grading, XP)"
A1=$(uuid)
post /attempts "{\"learning_path_id\":\"$PATH_ID\",\"exercise_id\":\"$EX_MC\",\"client_attempt_id\":\"$A1\",\"response\":{\"choice_index\":0}}" | jq -c .
post /attempts "{\"learning_path_id\":\"$PATH_ID\",\"exercise_id\":\"$EX_TR\",\"client_attempt_id\":\"$(uuid)\",\"response\":{\"text\":\"I want coffee\"}}" | jq -c .

step "   offline replay of the same attempt is idempotent (no extra XP)"
post /attempts "{\"learning_path_id\":\"$PATH_ID\",\"exercise_id\":\"$EX_MC\",\"client_attempt_id\":\"$A1\",\"response\":{\"choice_index\":0}}" | jq -c '{replayed, xp_awarded}'

step "6. AI role-play conversation (mock provider)"
CONV=$(post /conversations "{\"learning_path_id\":\"$PATH_ID\",\"mode\":\"role_play\",\"scenario_id\":\"$SCENARIO\"}" | jq -r .id)
post "/conversations/$CONV/messages" '{"text":"I want one dosa and coffee."}' | jq -c '{reply: .turn.reply, natural: .turn.natural_alternative, corrections: [.turn.corrections[] | {category, error_code, explanation}], xp_awarded}'
curl -fsS -X POST "$V1/conversations/$CONV/end" -H "authorization: Bearer $TOKEN" -o /dev/null -w 'end: HTTP %{http_code}\n'

step "7. progress: skills, recommendation, XP"
get "/progress?learning_path_id=$PATH_ID" | jq -c '{skills: [.skills[] | select(.evidence_count > 0) | {skill, mastery: (.mastery * 100 | round)}], recommendation, xp}'

step "8. token rotation: old refresh token reuse revokes the family"
NEW=$(post /auth/refresh "{\"refresh_token\":\"$REFRESH\"}" | jq -r .refresh_token)
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$V1/auth/refresh" -H 'content-type: application/json' -d "{\"refresh_token\":\"$REFRESH\"}")
echo "reuse old: HTTP $code"; [ "$code" = 401 ]
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$V1/auth/refresh" -H 'content-type: application/json' -d "{\"refresh_token\":\"$NEW\"}")
echo "new token after reuse: HTTP $code (family revoked)"; [ "$code" = 401 ]

step "9. other users cannot see this path (404)"
OTHER=$(TOKEN= post /auth/register "{\"email\":\"other-$EMAIL\",\"password\":\"smoke-test-password\",\"display_name\":\"Other\"}" | jq -r .tokens.access_token)
code=$(curl -s -o /dev/null -w '%{http_code}' "$V1/progress?learning_path_id=$PATH_ID" -H "authorization: Bearer $OTHER")
echo "HTTP $code"; [ "$code" = 404 ]

printf '\nSMOKE TEST PASSED\n'
