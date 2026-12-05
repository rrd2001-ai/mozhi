"use client";

import { useEffect } from "react";
import { ProgressVM } from "@/core/features/progress_vm";
import { LANGUAGES } from "@/core/lang";
import { LoadView, ProgressBar } from "@/ui/components/common";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function ProgressPage() {
  return <Shell>{(ctx) => <Progress {...ctx} />}</Shell>;
}

function Progress({ path }: SignedIn) {
  const { api } = useServices();
  const vm = useVM(() => new ProgressVM(api));
  const s = useStore(vm.store);
  const t = useT();

  useEffect(() => {
    void vm.load(path.id);
  }, [vm, path.id]);

  return (
    <>
      <h1>{t("progress.title")}</h1>
      <LoadView load={s} onRetry={() => void vm.load(path.id)}>
        {(p) => (
          <>
            <div className="stats">
              <div className="stat">
                <b>{p.xp.total_xp}</b>
                <span className="muted small">{t("progress.total_xp")}</span>
              </div>
              <div className="stat">
                <b>🔥 {p.xp.current_streak}</b>
                <span className="muted small">{t("progress.streak")}</span>
              </div>
              <div className="stat">
                <b>{p.xp.longest_streak}</b>
                <span className="muted small">{t("progress.longest")}</span>
              </div>
              <div className="stat">
                <b>{p.lessons_completed}</b>
                <span className="muted small">{t("progress.lessons")}</span>
              </div>
            </div>

            <section className="card">
              <h2>{t("progress.skills")}</h2>
              {p.skills.map((sk) => (
                <div className="skill-row" key={sk.skill}>
                  <span>{t(`skill.${sk.skill}`)}</span>
                  <div title={sk.evidence_count > 0 ? t("progress.evidence", { n: sk.evidence_count }) : t("progress.no_evidence")}>
                    <ProgressBar value={sk.evidence_count > 0 ? sk.mastery : 0} label={t(`skill.${sk.skill}`)} />
                  </div>
                  <span className="muted small">{sk.evidence_count > 0 ? `${Math.round(sk.mastery * 100)}%` : "–"}</span>
                </div>
              ))}
            </section>

            <p className="muted small">
              {t("progress.band_note", {
                band: p.learning_path.proficiency_band,
                lang: LANGUAGES[p.learning_path.teaching_language].native,
              })}
            </p>
          </>
        )}
      </LoadView>
    </>
  );
}
