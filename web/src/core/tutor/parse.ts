// Turn raw model output into a well-formed TutorTurn. Small models sometimes
// drift even under constrained decoding (truncation, out-of-range numbers), so
// this is defensive: coerce what can be coerced, drop what can't, and fail
// only if there is no usable reply. The server validates again.

import type { Correction, TutorTurn } from "../api/types";
import { TutorEngineError } from "./engine";

const CATEGORIES = new Set<Correction["category"]>([
  "grammar", "vocabulary", "natural_expression", "pronunciation", "spelling", "word_order", "register", "comprehension",
]);
const SEVERITIES = new Set<Correction["severity"]>(["minor", "moderate", "major"]);

const MAX_REPLY = 2000;
const MAX_FIELD = 600;

function str(v: unknown, max: number): string {
  return typeof v === "string" ? v.trim().slice(0, max) : "";
}

function score(v: unknown): number {
  const n = typeof v === "number" ? v : Number(v);
  return Number.isFinite(n) ? Math.min(1, Math.max(0, n)) : 0;
}

/** Strip a ```json fence or leading prose some models add. */
function extractJson(raw: string): string {
  const fenced = raw.match(/```(?:json)?\s*([\s\S]*?)```/);
  if (fenced?.[1]) return fenced[1];
  const start = raw.indexOf("{");
  const end = raw.lastIndexOf("}");
  return start >= 0 && end > start ? raw.slice(start, end + 1) : raw;
}

export function parseTurn(raw: string): TutorTurn {
  let data: Record<string, unknown>;
  try {
    data = JSON.parse(extractJson(raw)) as Record<string, unknown>;
  } catch {
    throw new TutorEngineError("The tutor's answer could not be read. Please try again.");
  }
  const reply = str(data.reply, MAX_REPLY);
  if (!reply) throw new TutorEngineError("The tutor did not reply. Please try again.");

  const corrections: Correction[] = Array.isArray(data.corrections)
    ? data.corrections
        .filter((c): c is Record<string, unknown> => typeof c === "object" && c !== null)
        .filter((c) => CATEGORIES.has(c.category as Correction["category"]) && SEVERITIES.has(c.severity as Correction["severity"]))
        .map((c) => ({
          category: c.category as Correction["category"],
          severity: c.severity as Correction["severity"],
          error_code: str(c.error_code, 80),
          excerpt: str(c.excerpt, MAX_FIELD),
          suggestion: str(c.suggestion, MAX_FIELD),
          explanation: str(c.explanation, MAX_FIELD),
        }))
        // A correction that suggests the same text is noise.
        .filter((c) => c.suggestion !== "" && c.suggestion !== c.excerpt)
        .slice(0, 10)
    : [];

  const scores = (data.scores ?? {}) as Record<string, unknown>;
  const alt = str(data.natural_alternative, 1000);

  return {
    reply,
    understandable: data.understandable !== false,
    natural_alternative: alt || null,
    corrections,
    scores: {
      grammar: score(scores.grammar),
      vocabulary: score(scores.vocabulary),
      fluency: score(scores.fluency),
      task: score(scores.task),
    },
    task_completed: data.task_completed === true,
  };
}

/**
 * Best-effort extraction of the `reply` string from partial streamed JSON,
 * so the UI can show the reply while the evaluation is still generating.
 */
export function partialReply(partial: string): string {
  const m = partial.match(/"reply"\s*:\s*"((?:[^"\\]|\\.)*)/);
  if (!m?.[1]) return "";
  try {
    return JSON.parse(`"${m[1].replace(/\\$/, "")}"`) as string;
  } catch {
    return m[1];
  }
}
