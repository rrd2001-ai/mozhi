import { describe, expect, it } from "vitest";
import { learner, request } from "../test/fixtures";
import { evaluateWithRules } from "./rules_engine";

describe("rules engine", () => {
  it("suggests a polite request and a capital I for English", () => {
    const t = evaluateWithRules(request("i want a coffee"));
    expect(t.natural_alternative).toBe("I'd like a coffee, please.");
    expect(t.corrections.map((c) => c.error_code)).toEqual(["en.politeness.want_vs_would_like", "en.spelling.capital_i"]);
    // Explanations come in the teaching language (Tamil).
    expect(t.corrections[0]!.explanation).toMatch(/[஀-௿]/);
  });

  it("flags writing in the wrong script for non-English targets", () => {
    const t = evaluateWithRules(request("hello", { learner: learner({ target_language: "ta", teaching_language: "en" }) }));
    expect(t.understandable).toBe(false);
    expect(t.corrections[0]!.error_code).toBe("ta.vocabulary.other");
    expect(t.reply).toMatch(/[஀-௿]/);
  });

  it("completes a food scenario after three learner turns", () => {
    const scenario = { id: "s", slug: "restaurant.order_food", brief: {} };
    const history = Array.from({ length: 3 }, () => ({ role: "learner" as const, content: "x" }));
    expect(evaluateWithRules(request("The bill, please.", { scenario })).task_completed).toBe(false);
    expect(evaluateWithRules(request("The bill, please.", { scenario, history })).task_completed).toBe(true);
  });

  it("keeps scores in range and at most two corrections", () => {
    const t = evaluateWithRules(request("i want i"));
    expect(t.corrections.length).toBeLessThanOrEqual(2);
    for (const v of Object.values(t.scores)) expect(v).toBeGreaterThanOrEqual(0), expect(v).toBeLessThanOrEqual(1);
  });
});
