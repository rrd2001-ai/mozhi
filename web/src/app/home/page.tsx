"use client";

import Link from "next/link";
import { useEffect } from "react";
import type { Recommendation } from "@/core/api/types";
import { goalProgress, HomeVM } from "@/core/features/home_vm";
import { LANGUAGES } from "@/core/lang";
import { LoadView, ProgressBar } from "@/ui/components/common";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function HomePage() {
  return <Shell>{(ctx) => <Home {...ctx} />}</Shell>;
}

function recommendationHref(r: Recommendation, nextLessonId: string | null | undefined): string {
  switch (r.activity) {
    case "guided_conversation":
      return "/practice/";
    case "continue_path":
      return nextLessonId ? `/lesson/?id=${nextLessonId}` : "/learn/";
    default:
      return "/learn/";
  }
}

function Home({ me, path }: SignedIn) {
  const { api } = useServices();
  const vm = useVM(() => new HomeVM(api));
  const s = useStore(vm.store);
  const t = useT();

  useEffect(() => {
    void vm.load(path.id);
  }, [vm, path.id]);

  return (
    <>
      <h1>{t("home.greeting", { name: me.user.display_name })}</h1>
      <p className="muted">
        {t("home.learning", {
          target: LANGUAGES[path.target_language].native,
          source: LANGUAGES[path.source_language].native,
        })}
      </p>

      <LoadView load={s} onRetry={() => void vm.load(path.id)}>
        {({ progress, course }) => {
          const g = goalProgress(progress);
          return (
            <>
              <section className="card">
                <div className="spread">
                  <h2>{t("home.daily_goal")}</h2>
                  <span>🔥 {t("home.streak", { n: progress.xp.current_streak })}</span>
                </div>
                <ProgressBar value={g.ratio} label={t("home.daily_goal")} />
                <p className="muted small">
                  {g.ratio >= 1 ? t("home.goal_met") : t("home.minutes", { done: g.doneMin, goal: g.goalMin })} ·{" "}
                  {t("home.xp", { n: progress.xp.today_xp })}
                </p>
              </section>

              {course.next_lesson_id ? (
                <Link className="btn block" href={`/lesson/?id=${course.next_lesson_id}`}>
                  {t("home.continue")}
                </Link>
              ) : (
                <p className="muted">{t("learn.no_content")}</p>
              )}

              <Link className="card link-card" href={recommendationHref(progress.recommendation, course.next_lesson_id)} style={{ marginTop: "1rem" }}>
                <p className="muted small">{t("home.next_step")}</p>
                <h2>{t(`rec.${progress.recommendation.activity}`)}</h2>
              </Link>

              <Link className="card link-card" href="/practice/">
                <h2>💬 {t("home.practice_cta")}</h2>
              </Link>
            </>
          );
        }}
      </LoadView>
    </>
  );
}
