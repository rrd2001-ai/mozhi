// Shared test fixtures (not shipped: imported only by *.test.ts).
import type { ConversationContext, LearnerContext } from "../api/types";
import type { TutorRequest } from "../tutor/engine";

export const learner = (over: Partial<LearnerContext> = {}): LearnerContext => ({
  source_language: "ta",
  target_language: "en",
  teaching_language: "ta",
  band: "A1",
  recurring_errors: [],
  focus_vocabulary: [],
  ...over,
});

export const request = (learnerMessage: string, over: Partial<TutorRequest> = {}): TutorRequest => ({
  learner: learner(),
  mode: "free",
  correctionStyle: "end_of_turn",
  persona: "friendly tutor",
  scenario: null,
  history: [],
  learnerMessage,
  ...over,
});

export const context = (): ConversationContext => ({
  session: {
    id: "c1",
    learning_path_id: "p1",
    mode: "free",
    correction_style: "end_of_turn",
    status: "active",
    teaching_language: "ta",
    task_completed: false,
    started_at: "2026-12-05T00:00:00Z",
  },
  persona: "friendly tutor",
  learner: learner(),
  scenario: null,
  messages: [],
});
