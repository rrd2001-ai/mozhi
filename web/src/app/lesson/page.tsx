"use client";

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect } from "react";
import { isSupported, LessonVM } from "@/core/features/lesson_vm";
import { ErrorBox, ProgressBar, Spinner } from "@/ui/components/common";
import { ExerciseWidget } from "@/ui/components/exercise";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

// Static export: the lesson id is a query parameter (/lesson/?id=…).
export default function LessonPage() {
  return (
    <Suspense fallback={<Spinner />}>
      <Shell nav={false}>{(ctx) => <LessonLoader {...ctx} />}</Shell>
    </Suspense>
  );
}

function LessonLoader(ctx: SignedIn) {
  const id = useSearchParams().get("id");
  if (!id) return <ErrorBox message="Missing lesson id" />;
  return <Lesson key={id} lessonId={id} {...ctx} />;
}

function Lesson({ lessonId, path }: SignedIn & { lessonId: string }) {
  const { api } = useServices();
  const vm = useVM(() => new LessonVM(api));
  const s = useStore(vm.store);
  const t = useT();
  const router = useRouter();

  useEffect(() => {
    void vm.load(path.id, lessonId);
  }, [vm, path.id, lessonId]);

  if (s.phase === "loading") return <Spinner />;
  if (s.phase === "error" && !s.lesson) return <ErrorBox message={s.error ?? ""} onRetry={() => void vm.load(path.id, lessonId)} />;

  const lesson = s.lesson!;

  if (s.phase === "done" && s.completion) {
    const c = s.completion;
    return (
      <div className="center stack">
        <h1>🎉 {t("lesson.complete_title")}</h1>
        <p>{t("lesson.score", { pct: Math.round((c.session.score ?? 0) * 100) })}</p>
        <p className="ok">{t("lesson.xp", { n: c.xp_awarded })}</p>
        {c.day?.goal_just_met && <p className="ok">{t("lesson.goal_met")}</p>}
        {c.day && <p>🔥 {t("home.streak", { n: c.day.current_streak })}</p>}
        <Link className="btn" href="/learn/">
          {t("lesson.back")}
        </Link>
      </div>
    );
  }

  const ex = vm.exercise;
  const total = lesson.exercises.length;
  const progress = (s.index + (s.phase === "checked" ? 1 : 0)) / Math.max(1, total);
  const supported = ex ? isSupported(ex) : false;

  return (
    <>
      <div className="lesson-top">
        <button className="close" aria-label={t("lesson.back")} onClick={() => router.push("/learn/")}>
          ✕
        </button>
        <ProgressBar value={progress} />
      </div>

      {s.index === 0 && s.phase === "answering" && lesson.explanation_md && (
        <details className="card" open>
          <summary>{t("lesson.explain")}</summary>
          <p className="explanation">{lesson.explanation_md}</p>
        </details>
      )}

      {ex && (
        <ExerciseWidget
          key={ex.id}
          exercise={ex}
          target={path.target_language}
          answer={s.answer}
          disabled={s.phase !== "answering"}
          onAnswer={(a) => vm.setAnswer(a)}
        />
      )}

      {s.phase === "checked" && s.result && (
        <div className={s.result.is_correct ? "result good" : "result bad"} role="status">
          <strong>{s.result.is_correct ? t("lesson.correct") : t("lesson.incorrect")}</strong>
          {!s.result.is_correct && s.result.expected && <p>{s.result.expected}</p>}
        </div>
      )}
      {s.error && <p className="error">{s.error}</p>}

      <div className="footer-actions">
        {s.phase === "answering" || s.phase === "checking" ? (
          <>
            <button className="btn link" onClick={() => void vm.skip()} disabled={s.phase === "checking"}>
              {t("lesson.skip")}
            </button>
            <button
              className="btn"
              onClick={() => void vm.check()}
              disabled={!supported || s.answer === null || s.phase === "checking"}
            >
              {ex?.kind === "introduce_word" ? t("lesson.continue") : t("lesson.check")}
            </button>
          </>
        ) : s.phase === "error" ? (
          <>
            <span />
            <Link className="btn" href="/learn/">
              {t("lesson.back")}
            </Link>
          </>
        ) : (
          <>
            <span />
            <button className="btn" onClick={() => void vm.next()} disabled={s.phase === "finishing"}>
              {t("lesson.continue")}
            </button>
          </>
        )}
      </div>
    </>
  );
}
