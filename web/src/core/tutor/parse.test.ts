import { describe, expect, it } from "vitest";
import { TutorEngineError } from "./engine";
import { parseTurn, partialReply } from "./parse";

const valid = {
  reply: "Sure! Anything else?",
  understandable: true,
  natural_alternative: "I'd like a coffee, please.",
  corrections: [
    { category: "natural_expression", severity: "minor", error_code: "en.politeness.want", excerpt: "I want", suggestion: "I'd like", explanation: "politer" },
  ],
  scores: { grammar: 0.8, vocabulary: 0.7, fluency: 0.6, task: 0.5 },
  task_completed: false,
};

describe("parseTurn", () => {
  it("parses well-formed output", () => {
    const t = parseTurn(JSON.stringify(valid));
    expect(t.reply).toBe(valid.reply);
    expect(t.corrections).toHaveLength(1);
    expect(t.scores.grammar).toBe(0.8);
  });

  it("strips code fences and surrounding prose", () => {
    const t = parseTurn("Here you go:\n```json\n" + JSON.stringify(valid) + "\n```\nHope it helps");
    expect(t.reply).toBe(valid.reply);
    expect(parseTurn("Answer: " + JSON.stringify(valid) + " done").reply).toBe(valid.reply);
  });

  it("clamps scores and drops invalid or no-op corrections", () => {
    const t = parseTurn(
      JSON.stringify({
        ...valid,
        scores: { grammar: 7, vocabulary: -1, fluency: "0.5", task: null },
        corrections: [
          { ...valid.corrections[0], category: "made_up" },
          { ...valid.corrections[0], severity: "fatal" },
          { ...valid.corrections[0], suggestion: "I want" },
          valid.corrections[0],
          "nonsense",
        ],
      }),
    );
    expect(t.scores).toEqual({ grammar: 1, vocabulary: 0, fluency: 0.5, task: 0 });
    expect(t.corrections).toHaveLength(1);
  });

  it("defaults understandable to true and empty alternative to null", () => {
    const t = parseTurn(JSON.stringify({ reply: "Hi", natural_alternative: "  " }));
    expect(t.understandable).toBe(true);
    expect(t.natural_alternative).toBeNull();
    expect(t.task_completed).toBe(false);
  });

  it("fails without a usable reply", () => {
    expect(() => parseTurn("not json")).toThrow(TutorEngineError);
    expect(() => parseTurn(JSON.stringify({ reply: "   " }))).toThrow(TutorEngineError);
  });
});

describe("partialReply", () => {
  it("extracts the reply while it streams", () => {
    expect(partialReply('{"reply": "Hel')).toBe("Hel");
    expect(partialReply('{"reply": "Say \\"hi\\" n')).toBe('Say "hi" n');
    expect(partialReply('{"reply": "ok", "understandable": tr')).toBe("ok");
  });

  it("returns empty before the reply starts and survives a dangling escape", () => {
    expect(partialReply('{"rep')).toBe("");
    expect(partialReply('{"reply": "line\\')).toBe("line");
  });
});
