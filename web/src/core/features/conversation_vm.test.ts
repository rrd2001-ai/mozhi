import { describe, expect, it, vi } from "vitest";
import type { MozhiApi } from "../api/mozhi_api";
import type { TurnRequest, TurnResponse } from "../api/types";
import { MemoryKv } from "../platform/kv";
import { context } from "../test/fixtures";
import { TutorService, type TutorPlatform } from "../tutor/tutor_service";
import { ConversationVM } from "./conversation_vm";

const noGpu: TutorPlatform = {
  acceleratorAvailable: async () => false,
  createModelEngine: () => {
    throw new Error("no model in tests");
  },
};

function setup(submitTurn: (id: string, r: TurnRequest) => Promise<TurnResponse>) {
  const api = {
    conversation: vi.fn(async () => context()),
    submitTurn: vi.fn(submitTurn),
    endConversation: vi.fn(async () => undefined),
  } as unknown as MozhiApi & { submitTurn: ReturnType<typeof vi.fn> };
  const tutor = new TutorService(noGpu, new MemoryKv());
  return { api, vm: new ConversationVM(api, tutor) };
}

const ok = async (_: string, r: TurnRequest): Promise<TurnResponse> => ({
  learner_message_id: "l",
  tutor_message_id: "t",
  turn: { ...r.turn, corrections: r.turn.corrections.slice(0, 1) },
  replayed: false,
  xp_awarded: 2,
});

describe("ConversationVM", () => {
  it("runs the rules tutor and saves the structured turn", async () => {
    const { api, vm } = setup(ok);
    await vm.load("c1");
    await vm.send("i want a coffee");

    const s = vm.store.value;
    expect(s.messages.map((m) => m.role)).toEqual(["learner", "tutor"]);
    expect(s.xpEarned).toBe(2);
    expect(s.sending).toBe(false);
    const req = api.submitTurn.mock.calls[0]![1] as TurnRequest;
    expect(req.engine).toMatchObject({ kind: "rules", model: "rules-v1", prompt_version: "tutor-web-v1" });
    expect(req.client_turn_id).toBe(s.messages[0]!.key);
    // Feedback shown is the server's sanitized version (capped to one here).
    expect(s.messages[0]!.feedback!.corrections).toHaveLength(1);
  });

  it("keeps an unsaved turn and retries with the same client_turn_id", async () => {
    let fail = true;
    const { api, vm } = setup(async (id, r) => {
      if (fail) throw new Error("offline");
      return ok(id, r);
    });
    await vm.load("c1");
    await vm.send("Hello");
    expect(vm.store.value.unsaved).not.toBeNull();
    // Blocked from sending more until saved.
    await vm.send("More");
    expect(api.submitTurn).toHaveBeenCalledTimes(1);

    fail = false;
    await vm.retrySave();
    expect(vm.store.value.unsaved).toBeNull();
    const ids = api.submitTurn.mock.calls.map((c) => (c[1] as TurnRequest).client_turn_id);
    expect(ids[0]).toBe(ids[1]);
  });

  it("ignores empty input and ended sessions", async () => {
    const { api, vm } = setup(ok);
    await vm.load("c1");
    await vm.send("   ");
    await vm.end();
    await vm.send("Hello");
    expect(api.submitTurn).not.toHaveBeenCalled();
    expect(vm.store.value.ended).toBe(true);
  });
});

describe("ConversationVM.canSend", () => {
  it("is false while a turn is saving", async () => {
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    const { vm } = setup(async (id, r) => {
      await gate;
      return ok(id, r);
    });
    await vm.load("c1");
    expect(vm.canSend).toBe(true);
    const pending = vm.send("Hello there");
    await new Promise((r) => setTimeout(r, 0));
    expect(vm.canSend).toBe(false);
    release();
    await pending;
    expect(vm.canSend).toBe(true);
  });
});
