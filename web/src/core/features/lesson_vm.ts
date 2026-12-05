// Lesson player state machine. Grading is done by the server; the client only
// collects answers. Flutter: LessonNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { AttemptResult, ExerciseView, LessonCompletion, LessonView } from "../api/types";
import { newId } from "../platform/ids";
import { errorMessage, Store } from "../state/store";

export type Answer =
  | { choice_index: number }
  | { text: string }
  | { tokens: string[] }
  | { pairs: [string, string][] }
  | Record<string, never>;

export type LessonPhase = "loading" | "answering" | "checking" | "checked" | "finishing" | "done" | "error";

export interface LessonState {
  phase: LessonPhase;
  lesson: LessonView | null;
  sessionId: string | null;
  index: number;
  answer: Answer | null;
  result: AttemptResult | null;
  correct: number;
  completion: LessonCompletion | null;
  error: string | null;
}

/** Kinds the web client can collect answers for. */
const SUPPORTED = new Set<ExerciseView["kind"]>([
  "introduce_word", "multiple_choice", "listen_select", "translate_to_target", "translate_to_source",
  "fill_blank", "listen_type", "reorder_words", "match_pairs",
]);

export function isSupported(e: ExerciseView): boolean {
  return SUPPORTED.has(e.kind);
}

export class LessonVM {
  readonly store = new Store<LessonState>({
    phase: "loading",
    lesson: null,
    sessionId: null,
    index: 0,
    answer: null,
    result: null,
    correct: 0,
    completion: null,
    error: null,
  });
  private pathId = "";

  constructor(private readonly api: MozhiApi) {}

  get exercise(): ExerciseView | null {
    const s = this.store.value;
    return s.lesson?.exercises[s.index] ?? null;
  }

  get isLast(): boolean {
    const s = this.store.value;
    return !!s.lesson && s.index >= s.lesson.exercises.length - 1;
  }

  async load(pathId: string, lessonId: string): Promise<void> {
    this.pathId = pathId;
    this.store.patch({ phase: "loading", error: null });
    try {
      const [lesson, session] = await Promise.all([
        this.api.lesson(lessonId, pathId),
        this.api.startLessonSession(pathId, lessonId),
      ]);
      this.store.patch({
        phase: "answering",
        lesson,
        sessionId: session.id,
        index: 0,
        answer: lesson.exercises[0]?.kind === "introduce_word" ? {} : null,
      });
    } catch (e) {
      this.store.patch({ phase: "error", error: errorMessage(e) });
    }
  }

  setAnswer(answer: Answer | null) {
    if (this.store.value.phase !== "answering") return;
    this.store.patch({ answer });
  }

  async check(): Promise<void> {
    const s = this.store.value;
    const ex = this.exercise;
    if (!ex || !s.sessionId || s.answer === null || s.phase !== "answering") return;
    this.store.patch({ phase: "checking", error: null });
    try {
      const result = await this.api.submitAttempt({
        learning_path_id: this.pathId,
        exercise_id: ex.id,
        lesson_session_id: s.sessionId,
        client_attempt_id: newId(),
        response: s.answer,
        answered_at: new Date().toISOString(),
      });
      this.store.patch({ phase: "checked", result, correct: s.correct + (result.is_correct ? 1 : 0) });
      // Nothing to review on an introduction card: move straight on.
      if (ex.kind === "introduce_word") await this.next();
    } catch (e) {
      this.store.patch({ phase: "answering", error: errorMessage(e) });
    }
  }

  async skip(): Promise<void> {
    if (this.store.value.phase === "answering") await this.next();
  }

  async next(): Promise<void> {
    const s = this.store.value;
    if (!s.lesson) return;
    if (this.isLast) {
      await this.finish();
      return;
    }
    const index = s.index + 1;
    this.store.patch({
      phase: "answering",
      index,
      answer: s.lesson.exercises[index]?.kind === "introduce_word" ? {} : null,
      result: null,
      error: null,
    });
  }

  private async finish(): Promise<void> {
    const s = this.store.value;
    if (!s.sessionId) return;
    this.store.patch({ phase: "finishing" });
    try {
      const completion = await this.api.completeLessonSession(s.sessionId);
      this.store.patch({ phase: "done", completion });
    } catch (e) {
      // e.g. every exercise skipped: nothing answered.
      this.store.patch({ phase: "error", error: errorMessage(e) });
    }
  }
}
