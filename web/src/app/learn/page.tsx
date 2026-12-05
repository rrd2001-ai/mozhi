"use client";

import Link from "next/link";
import { useEffect } from "react";
import { CourseVM } from "@/core/features/course_vm";
import { LoadView } from "@/ui/components/common";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function LearnPage() {
  return <Shell>{(ctx) => <Learn {...ctx} />}</Shell>;
}

function Learn({ path }: SignedIn) {
  const { api } = useServices();
  const vm = useVM(() => new CourseVM(api));
  const s = useStore(vm.store);
  const t = useT();

  useEffect(() => {
    void vm.load(path.id);
  }, [vm, path.id]);

  return (
    <>
      <h1>{t("learn.title")}</h1>
      <LoadView load={s} onRetry={() => void vm.load(path.id)}>
        {(course) =>
          course.levels.length === 0 ? (
            <p className="card muted">{t("learn.no_content")}</p>
          ) : (
            course.levels.map((level) => (
              <div key={level.band}>
                <h2>{level.band}</h2>
                {level.units.map((unit) => (
                  <section className="card unit" key={unit.id}>
                    <h2>{unit.title}</h2>
                    <p className="muted small">{unit.communicative_goal}</p>
                    {unit.lessons.map((l) => (
                      <div className="lesson-row" key={l.id}>
                        <div>
                          <div>{l.title}</div>
                          <span className="muted small">{t("common.min", { n: l.estimated_minutes })}</span>
                          {l.state === "completed" && l.best_score != null && (
                            <span className="badge done"> {Math.round(l.best_score * 100)}%</span>
                          )}
                        </div>
                        {l.state === "locked" ? (
                          <span className="badge" title={t("learn.locked")}>🔒</span>
                        ) : (
                          <Link className={l.state === "completed" ? "btn secondary" : "btn"} href={`/lesson/?id=${l.id}`}>
                            {l.state === "completed" ? t("learn.replay") : t("learn.start")}
                          </Link>
                        )}
                      </div>
                    ))}
                  </section>
                ))}
              </div>
            ))
          )
        }
      </LoadView>
    </>
  );
}
