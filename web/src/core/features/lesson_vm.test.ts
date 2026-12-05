import { describe, expect, it, vi } from "vitest";
import type { MozhiApi } from "../api/mozhi_api";
import type { ExerciseView, LessonView, SubmitAttempt } from "../api/types";
import { LessonVM } from "./lesson_vm";

const ex = (id: string, kind: ExerciseView["kind"]): ExerciseView => ({
  id,
  position: 1,
  kind,
  skill: "vocabulary",
  instruction: "do it",
  hints: [],
  prompt: { options: ["a", "b"] },
});

const lesson: LessonView = {
  id: "L",
  kind: "core",
  estimated_minutes: 5,
  title: "t",
  teaching_language: "ta",
  exercises: [ex("e1", "multiple_choice"), ex("e2", "translate_to_target")],
};

function setup() {
  const api = {
    lesson: vi.fn(async () => lesson),
    startLessonSession: vi.fn(async () => ({ id: "S", learning_path_id: "P", lesson_id: "L", started_at: "" })),
    submitAttempt: vi.fn(async (_req: SubmitAttempt) => ({ attempt_id: "a", is_correct: true, score: 1, xp_awarded: 1, replayed: false })),
    completeLessonSession: vi.fn(async () => ({
      session: { id: "S", learning_path_id: "P", lesson_id: "L", started_at: "", score: 0.5 },
      exercises_total: 2,
      exercises_answered: 1,
      xp_awarded: 10,
    })),
  };
  return { api, vm: new LessonVM(api as unknown as MozhiApi) };
}

describe("LessonVM", () => {
  it("answers, skips and completes", async () => {
    const { api, vm } = setup();
    await vm.load("P", "L");
    expect(vm.store.value.phase).toBe("answering");

    await vm.check(); // no answer yet: ignored
    expect(api.submitAttempt).not.toHaveBeenCalled();

    vm.setAnswer({ choice_index: 0 });
    await vm.check();
    expect(vm.store.value.phase).toBe("checked");
    expect(api.submitAttempt.mock.calls[0]![0]).toMatchObject({
      learning_path_id: "P",
      exercise_id: "e1",
      lesson_session_id: "S",
      response: { choice_index: 0 },
    });

    await vm.next();
    expect(vm.exercise!.id).toBe("e2");
    await vm.skip();
    expect(vm.store.value.phase).toBe("done");
    expect(vm.store.value.completion!.xp_awarded).toBe(10);
  });

  it("each check uses a fresh client_attempt_id", async () => {
    const { api, vm } = setup();
    await vm.load("P", "L");
    vm.setAnswer({ choice_index: 1 });
    await vm.check();
    await vm.next();
    vm.setAnswer({ text: "x" });
    await vm.check();
    const ids = api.submitAttempt.mock.calls.map((c) => c[0].client_attempt_id);
    expect(new Set(ids).size).toBe(2);
  });
});
