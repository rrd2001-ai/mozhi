"use client";
// Answer-collecting widgets per exercise kind. Grading happens on the server;
// each widget only produces the response shape the grader expects
// (crates/curriculum/src/grading.rs).

import { useMemo, useState } from "react";
import type { ExerciseView, LanguageCode } from "@/core/api/types";
import type { Answer } from "@/core/features/lesson_vm";
import { LANGUAGES } from "@/core/lang";
import { useT } from "../app_context";
import { speak } from "../web_platform";

interface Props {
  exercise: ExerciseView;
  target: LanguageCode;
  answer: Answer | null;
  disabled: boolean;
  onAnswer: (a: Answer | null) => void;
}

function strings(v: unknown): string[] {
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
}

function str(v: unknown): string | null {
  return typeof v === "string" && v.length > 0 ? v : null;
}

function shuffled<T>(items: T[]): T[] {
  const a = [...items];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j]!, a[i]!];
  }
  return a;
}

export function ExerciseWidget(props: Props) {
  const { exercise: ex, target } = props;
  const t = useT();
  const p = ex.prompt;
  // Text to read aloud for listening kinds; prompt text to show otherwise.
  const spoken = str(p.audio_text) ?? str(p.text) ?? str(p.word);
  const shown = ex.source_expression ?? str(p.sentence) ?? str(p.text) ?? str(p.word);
  const listening = ex.kind === "listen_select" || ex.kind === "listen_type";

  return (
    <div className="exercise">
      <p className="instruction">{ex.instruction}</p>
      {listening && spoken ? (
        <button className="btn secondary listen" onClick={() => speak(spoken, LANGUAGES[target].bcp47)}>
          🔊 {t("lesson.listen")}
        </button>
      ) : (
        shown && <p className="prompt-text" lang={ex.source_expression ? undefined : LANGUAGES[target].bcp47}>{shown}</p>
      )}
      {ex.hints.length > 0 && <p className="muted small">💡 {ex.hints.join(" · ")}</p>}
      <Body {...props} />
    </div>
  );
}

function Body(props: Props) {
  const t = useT();
  switch (props.exercise.kind) {
    case "introduce_word":
      return null;
    case "multiple_choice":
    case "listen_select":
      return <Choice {...props} />;
    case "translate_to_target":
    case "translate_to_source":
    case "fill_blank":
    case "listen_type":
      return (
        <textarea
          className="answer-input"
          rows={2}
          placeholder={t("lesson.type_answer")}
          disabled={props.disabled}
          value={props.answer && "text" in props.answer ? props.answer.text : ""}
          onChange={(e) => props.onAnswer(e.target.value.trim() ? { text: e.target.value } : null)}
          autoFocus
        />
      );
    case "reorder_words":
      return <Reorder {...props} />;
    case "match_pairs":
      return <MatchPairs {...props} />;
    default:
      return <p className="muted">{t("lesson.unsupported")}</p>;
  }
}

function Choice({ exercise, answer, disabled, onAnswer }: Props) {
  const options = strings(exercise.prompt.options);
  const chosen = answer && "choice_index" in answer ? answer.choice_index : null;
  return (
    <div className="choices" role="radiogroup">
      {options.map((o, i) => (
        <button
          key={i}
          role="radio"
          aria-checked={chosen === i}
          className={chosen === i ? "choice selected" : "choice"}
          disabled={disabled}
          onClick={() => onAnswer({ choice_index: i })}
        >
          {o}
        </button>
      ))}
    </div>
  );
}

function Reorder({ exercise, disabled, onAnswer }: Props) {
  const t = useT();
  const bank = useMemo(() => shuffled(strings(exercise.prompt.tokens).map((w, i) => ({ w, i }))), [exercise.id]);
  const [picked, setPicked] = useState<number[]>([]);
  const update = (next: number[]) => {
    setPicked(next);
    onAnswer(next.length === bank.length ? { tokens: next.map((i) => bank.find((b) => b.i === i)!.w) } : null);
  };
  return (
    <div>
      <p className="muted small">{t("lesson.tap_words")}</p>
      <div className="sentence">
        {picked.map((i) => (
          <button key={i} className="chip" disabled={disabled} onClick={() => update(picked.filter((x) => x !== i))}>
            {bank.find((b) => b.i === i)!.w}
          </button>
        ))}
      </div>
      <div className="bank">
        {bank
          .filter((b) => !picked.includes(b.i))
          .map((b) => (
            <button key={b.i} className="chip" disabled={disabled} onClick={() => update([...picked, b.i])}>
              {b.w}
            </button>
          ))}
      </div>
    </div>
  );
}

function MatchPairs({ exercise, disabled, onAnswer }: Props) {
  const t = useT();
  const left = strings(exercise.prompt.left);
  const right = useMemo(() => shuffled(strings(exercise.prompt.right)), [exercise.id]);
  const [pairs, setPairs] = useState<[string, string][]>([]);
  const [active, setActive] = useState<string | null>(null);

  const pairOf = (l: string) => pairs.find((p) => p[0] === l)?.[1];
  const used = new Set(pairs.map((p) => p[1]));

  const pickRight = (r: string) => {
    if (!active) return;
    const next = [...pairs.filter((p) => p[0] !== active && p[1] !== r), [active, r] as [string, string]];
    setPairs(next);
    setActive(null);
    onAnswer(next.length === left.length ? { pairs: next } : null);
  };
  const unpair = (l: string) => {
    const next = pairs.filter((p) => p[0] !== l);
    setPairs(next);
    setActive(l);
    onAnswer(null);
  };

  return (
    <div>
      <p className="muted small">{t("lesson.match")}</p>
      <div className="pairs">
        <div className="col">
          {left.map((l) => (
            <button
              key={l}
              className={active === l ? "choice selected" : pairOf(l) ? "choice paired" : "choice"}
              disabled={disabled}
              onClick={() => (pairOf(l) ? unpair(l) : setActive(l))}
            >
              {l}
              {pairOf(l) && <span className="muted"> → {pairOf(l)}</span>}
            </button>
          ))}
        </div>
        <div className="col">
          {right.map((r) => (
            <button key={r} className="choice" disabled={disabled || used.has(r) || !active} onClick={() => pickRight(r)}>
              {r}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
