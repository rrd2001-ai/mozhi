-- 0010: The AI tutor runs on the learner's device (WebLLM in the browser,
-- on-device models in the mobile app). The server stores turns the client has
-- already evaluated, so a turn needs a client-generated id for idempotent
-- retries and offline replay.

ALTER TABLE conversation_messages ADD COLUMN client_turn_id UUID;
CREATE UNIQUE INDEX conversation_messages_client_turn_uq
    ON conversation_messages(session_id, client_turn_id, role)
    WHERE client_turn_id IS NOT NULL;

-- Which engine produced an evaluation: 'webllm', 'rules', later 'mediapipe', etc.
ALTER TABLE message_feedback ADD COLUMN engine_kind TEXT NOT NULL DEFAULT 'server'
    CHECK (engine_kind IN ('server', 'webllm', 'rules', 'on_device'));

-- ai_usage_events.capability already allows 'chat'; on-device usage is still
-- recorded (latency, model) for quality analytics, at zero cost.
