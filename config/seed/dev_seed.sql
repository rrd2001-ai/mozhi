-- Development seed: a minimal English course with one lesson, localized for
-- Tamil and English, plus a restaurant role-play scenario. Enough to walk
-- through the Milestone 1 journey for ta -> en. NOT reviewed content:
-- do not load in production.
--
--   psql "$DATABASE_URL" -f config/seed/dev_seed.sql

BEGIN;

INSERT INTO concepts (id, slug, kind, meaning, domain, difficulty) VALUES
  ('00000000-0000-4000-8000-000000000001', 'greeting.general', 'phrase', 'General greeting', 'social', 1),
  ('00000000-0000-4000-8000-000000000002', 'food.order.polite_request', 'sentence_pattern', 'Politely ask for food or drink', 'food', 2);

INSERT INTO localized_expressions (concept_id, language_code, text_native, transliteration, register, is_primary, status) VALUES
  ('00000000-0000-4000-8000-000000000001', 'en', 'Hello', NULL, 'neutral', TRUE, 'published'),
  ('00000000-0000-4000-8000-000000000001', 'hi', 'नमस्ते', 'namaste', 'neutral', TRUE, 'published'),
  ('00000000-0000-4000-8000-000000000001', 'ta', 'வணக்கம்', 'vaṇakkam', 'neutral', TRUE, 'published'),
  ('00000000-0000-4000-8000-000000000001', 'te', 'నమస్కారం', 'namaskāram', 'neutral', TRUE, 'published'),
  ('00000000-0000-4000-8000-000000000002', 'en', 'I''d like a coffee, please.', NULL, 'neutral', TRUE, 'published'),
  ('00000000-0000-4000-8000-000000000002', 'ta', 'எனக்கு ஒரு காபி வேண்டும்.', 'eṉakku oru kāpi vēṇṭum', 'neutral', TRUE, 'published');

INSERT INTO courses (id, target_language, slug, status, published_at) VALUES
  ('00000000-0000-4000-8000-000000000100', 'en', 'english-core', 'published', now());
INSERT INTO course_levels (id, course_id, band, position) VALUES
  ('00000000-0000-4000-8000-000000000101', '00000000-0000-4000-8000-000000000100', 'A1', 1);
INSERT INTO units (id, level_id, slug, position, communicative_goal) VALUES
  ('00000000-0000-4000-8000-000000000102', '00000000-0000-4000-8000-000000000101', 'first-words', 1, 'Greet people and order a drink');
INSERT INTO lessons (id, unit_id, slug, position, kind, primary_skill, estimated_minutes) VALUES
  ('00000000-0000-4000-8000-000000000103', '00000000-0000-4000-8000-000000000102', 'hello-and-coffee', 1, 'core', 'vocabulary', 6);

INSERT INTO lesson_localizations (lesson_id, teaching_language, title, explanation_md, status) VALUES
  ('00000000-0000-4000-8000-000000000103', 'ta', 'வணக்கமும் காபியும்', 'ஆங்கிலத்தில் மரியாதையாகக் கேட்க "I''d like ..., please" என்று சொல்லுங்கள்.', 'published'),
  ('00000000-0000-4000-8000-000000000103', 'en', 'Hello and coffee', 'Use "I''d like ..., please" to ask politely.', 'published');

INSERT INTO exercises (id, lesson_id, position, kind, skill, concept_id, content) VALUES
  ('00000000-0000-4000-8000-000000000201', '00000000-0000-4000-8000-000000000103', 1, 'multiple_choice', 'vocabulary',
   '00000000-0000-4000-8000-000000000001', '{"options": ["Hello", "Thank you", "Goodbye"], "answer_index": 0}'),
  ('00000000-0000-4000-8000-000000000202', '00000000-0000-4000-8000-000000000103', 2, 'translate_to_target', 'writing',
   '00000000-0000-4000-8000-000000000002', '{"accepted": ["I''d like a coffee, please.", "I would like a coffee, please.", "A coffee, please."]}');

INSERT INTO exercise_localizations (exercise_id, teaching_language, instruction, hints, status) VALUES
  ('00000000-0000-4000-8000-000000000201', 'ta', '"வணக்கம்" என்பதற்கு ஆங்கிலச் சொல்லைத் தேர்ந்தெடுக்கவும்', '[]', 'published'),
  ('00000000-0000-4000-8000-000000000202', 'ta', 'இந்த வாக்கியத்தை ஆங்கிலத்தில் மொழிபெயர்க்கவும்', '["I''d like ..."]', 'published'),
  ('00000000-0000-4000-8000-000000000201', 'en', 'Choose the English word', '[]', 'published'),
  ('00000000-0000-4000-8000-000000000202', 'en', 'Translate into English', '[]', 'published');

INSERT INTO conversation_scenarios (id, slug, mode, domain, min_band, max_band, brief, status) VALUES
  ('00000000-0000-4000-8000-000000000301', 'restaurant.order_food', 'role_play', 'food', 'A1', 'B1',
   '{"tutor_role": "waiter at a South Indian restaurant", "learner_role": "customer",
     "goal": "order a main dish and a drink, then ask for the bill",
     "required_concepts": ["food.order.polite_request"]}', 'published');

INSERT INTO conversation_scenario_localizations (scenario_id, teaching_language, title, description) VALUES
  ('00000000-0000-4000-8000-000000000301', 'ta', 'உணவகத்தில் ஆர்டர் செய்தல்', 'உணவும் பானமும் ஆர்டர் செய்யுங்கள்.'),
  ('00000000-0000-4000-8000-000000000301', 'en', 'Ordering at a restaurant', 'Order a dish and a drink.');

COMMIT;
