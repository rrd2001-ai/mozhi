// Conversation with the on-device tutor. Flutter: ConversationNotifier.
//
// Per turn: run the local engine (streaming the reply), then save the
// structured turn to the server. If saving fails, the learner still sees the
// reply and can retry saving; the client_turn_id makes the retry idempotent.

import type { MozhiApi } from "../api/mozhi_api";
import type { ConversationContext, MessageView, TurnRequest, TutorTurn } from "../api/types";
import { newId } from "../platform/ids";
import { errorMessage, Store } from "../state/store";
import type { CorrectionStyle, HistoryMessage } from "../tutor/engine";
import { PROMPT_VERSION } from "../tutor/prompt";
import type { TutorService } from "../tutor/tutor_service";

export interface FeedbackCorrection {
  category: string;
  severity: string;
  excerpt: string;
  suggestion: string;
  explanation?: string | null;
}

export interface Feedback {
  understandable: boolean;
  natural_alternative: string | null;
  corrections: FeedbackCorrection[];
}

export interface ChatMessage {
  key: string;
  role: "learner" | "tutor";
  content: string;
  feedback: Feedback | null;
}

export interface ConversationState {
  status: "loading" | "ready" | "error";
  context: ConversationContext | null;
  messages: ChatMessage[];
  /** Reply text while the engine is generating. */
  streaming: string | null;
  sending: boolean;
  /** A turn generated locally but not yet saved. */
  unsaved: TurnRequest | null;
  taskCompleted: boolean;
  ended: boolean;
  xpEarned: number;
  error: string | null;
}

export class ConversationVM {
  readonly store = new Store<ConversationState>({
    status: "loading",
    context: null,
    messages: [],
    streaming: null,
    sending: false,
    unsaved: null,
    taskCompleted: false,
    ended: false,
    xpEarned: 0,
    error: null,
  });
  private id = "";

  constructor(
    private readonly api: MozhiApi,
    private readonly tutor: TutorService,
  ) {}

  async load(conversationId: string): Promise<void> {
    this.id = conversationId;
    try {
      const context = await this.api.conversation(conversationId);
      this.store.patch({
        status: "ready",
        context,
        messages: context.messages.map(fromServer),
        taskCompleted: context.session.task_completed,
        ended: context.session.status !== "active",
      });
    } catch (e) {
      this.store.patch({ status: "error", error: errorMessage(e) });
    }
  }

  /** False while a turn is generating or saving, after the end, or with an unsaved turn. */
  get canSend(): boolean {
    const s = this.store.value;
    return !!s.context && !s.sending && !s.ended && !s.unsaved;
  }

  async send(text: string): Promise<void> {
    const s = this.store.value;
    const learnerText = text.trim();
    if (!learnerText || !this.canSend || !s.context) return;

    const learnerKey = newId();
    const history: HistoryMessage[] = s.messages.map((m) => ({ role: m.role, content: m.content }));
    this.store.patch({
      sending: true,
      streaming: "",
      error: null,
      messages: [...s.messages, { key: learnerKey, role: "learner", content: learnerText, feedback: null }],
    });

    const engine = this.tutor.current();
    const started = performance.now();
    let turn: TutorTurn;
    try {
      turn = await engine.respond(
        {
          learner: s.context.learner,
          mode: s.context.session.mode,
          correctionStyle: s.context.session.correction_style as CorrectionStyle,
          persona: s.context.persona,
          scenario: s.context.scenario ?? null,
          history,
          learnerMessage: learnerText,
        },
        (partial) => this.store.patch({ streaming: partial }),
      );
    } catch (e) {
      // Remove the unanswered message so the learner can resend it.
      this.store.patch({
        sending: false,
        streaming: null,
        error: errorMessage(e),
        messages: this.store.value.messages.filter((m) => m.key !== learnerKey),
      });
      return;
    }

    const request: TurnRequest = {
      client_turn_id: learnerKey,
      learner_text: learnerText,
      turn,
      engine: {
        kind: engine.kind,
        model: engine.modelId,
        prompt_version: PROMPT_VERSION,
        latency_ms: Math.round(performance.now() - started),
      },
    };
    this.store.patch({
      streaming: null,
      messages: [
        ...this.store.value.messages.map((m) => (m.key === learnerKey ? { ...m, feedback: fromTurn(turn) } : m)),
        { key: `${learnerKey}-reply`, role: "tutor", content: turn.reply, feedback: null },
      ],
    });
    await this.save(request);
  }

  /** Retry saving a turn that failed to reach the server. */
  async retrySave(): Promise<void> {
    const pending = this.store.value.unsaved;
    if (pending && !this.store.value.sending) {
      this.store.patch({ sending: true });
      await this.save(pending);
    }
  }

  async end(): Promise<void> {
    try {
      await this.api.endConversation(this.id);
      this.store.patch({ ended: true });
    } catch (e) {
      this.store.patch({ error: errorMessage(e) });
    }
  }

  private async save(request: TurnRequest): Promise<void> {
    try {
      const res = await this.api.submitTurn(this.id, request);
      // Show the server's sanitized feedback (corrections capped by level).
      this.store.patch({
        sending: false,
        unsaved: null,
        xpEarned: this.store.value.xpEarned + res.xp_awarded,
        taskCompleted: this.store.value.taskCompleted || res.turn.task_completed,
        messages: this.store.value.messages.map((m) =>
          m.key === request.client_turn_id ? { ...m, feedback: fromTurn(res.turn) } : m,
        ),
      });
    } catch (e) {
      this.store.patch({ sending: false, unsaved: request, error: errorMessage(e) });
    }
  }
}

function fromTurn(t: TutorTurn): Feedback {
  return {
    understandable: t.understandable,
    natural_alternative: t.natural_alternative ?? null,
    corrections: t.corrections.map((c) => ({
      category: c.category,
      severity: c.severity,
      excerpt: c.excerpt,
      suggestion: c.suggestion,
      explanation: c.explanation,
    })),
  };
}

function fromServer(m: MessageView): ChatMessage {
  const f = m.feedback;
  return {
    key: m.id,
    role: m.role,
    content: m.content,
    feedback: f
      ? {
          understandable: f.understandable ?? true,
          natural_alternative: f.natural_alternative ?? null,
          corrections: (f.corrections ?? []).map((c, i) => ({
            category: c.category ?? "grammar",
            severity: c.severity ?? "minor",
            excerpt: c.excerpt ?? "",
            suggestion: c.suggestion ?? "",
            // The server stores one explanation per message (the first correction's).
            explanation: i === 0 ? f.explanation : null,
          })),
        }
      : null,
  };
}
