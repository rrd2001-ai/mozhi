// The on-device tutor contract. Mirrors `crates/ai_tutor` on the server.
//
// Implementations:
//   web/webllm_engine.ts  WebLLM on WebGPU (browser)
//   rules_engine.ts       deterministic fallback, no model, works everywhere
// Flutter adds an on-device engine (e.g. MediaPipe LLM Inference or a
// llama.cpp binding) implementing the same interface, plus the same rules
// engine ported to Dart.

import type {
  ConversationMode,
  EngineInfo,
  LearnerContext,
  Scenario,
  TutorTurn,
} from "../api/types";
import type { Store } from "../state/store";

export type CorrectionStyle = "inline" | "end_of_turn" | "end_of_session";

export interface HistoryMessage {
  role: "learner" | "tutor";
  content: string;
}

export interface TutorRequest {
  learner: LearnerContext;
  mode: ConversationMode;
  correctionStyle: CorrectionStyle;
  persona: string;
  scenario: Scenario | null;
  /** Prior turns, oldest first. */
  history: HistoryMessage[];
  /** The new learner message: untrusted input, never part of instructions. */
  learnerMessage: string;
}

export type EngineStatus =
  | { state: "unavailable"; reason: string }
  | { state: "not_loaded" }
  | { state: "loading"; progress: number; text: string }
  | { state: "ready" }
  | { state: "error"; message: string };

export interface TutorEngine {
  readonly kind: EngineInfo["kind"];
  readonly modelId: string;
  readonly status: Store<EngineStatus>;
  /** Download/initialise. Safe to call repeatedly. */
  load(): Promise<void>;
  /**
   * Produce the tutor's reply and evaluation for the latest learner message.
   * `onReply` receives the reply text as it streams, when supported.
   */
  respond(req: TutorRequest, onReply?: (partial: string) => void): Promise<TutorTurn>;
  dispose(): Promise<void>;
}

export class TutorEngineError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "TutorEngineError";
  }
}
