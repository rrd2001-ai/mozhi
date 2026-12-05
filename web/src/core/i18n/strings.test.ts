import { describe, expect, it } from "vitest";
import { LANGUAGE_CODES } from "../lang";
import { missingKeys, translate } from "./strings";

describe("i18n", () => {
  it.each(LANGUAGE_CODES)("%s has every key", (lang) => {
    expect(missingKeys(lang)).toEqual([]);
  });

  it("substitutes variables", () => {
    expect(translate("en", "home.minutes", { done: 3, goal: 10 })).toBe("3 of 10 min");
  });

  it("keeps placeholders in every translation", () => {
    for (const lang of LANGUAGE_CODES) {
      expect(translate(lang, "home.minutes")).toContain("{done}");
      expect(translate(lang, "home.minutes")).toContain("{goal}");
    }
  });
});
