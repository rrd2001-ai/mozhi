"use client";

import Link from "next/link";
import { useState } from "react";
import type { LanguageCode } from "@/core/api/types";
import { GOAL_OPTIONS } from "@/core/features/onboarding_vm";
import { ProfileVM } from "@/core/features/profile_vm";
import { LANGUAGE_CODES, LANGUAGES } from "@/core/lang";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function ProfilePage() {
  return <Shell>{(ctx) => <Profile key={ctx.path.id} {...ctx} />}</Shell>;
}

function Profile({ me, path }: SignedIn) {
  const { api, session } = useServices();
  const vm = useVM(() => new ProfileVM(api, session));
  const s = useStore(vm.store);
  const t = useT();
  const [teaching, setTeaching] = useState<LanguageCode>(path.teaching_language);
  const [goal, setGoal] = useState(path.daily_goal_minutes);

  return (
    <>
      <h1>{t("profile.title")}</h1>
      <p className="muted">{me.user.display_name}</p>

      <section className="card">
        <h2>{t("profile.paths")}</h2>
        {me.learning_paths.map((p) => (
          <div className="lesson-row" key={p.id}>
            <span>
              {LANGUAGES[p.source_language].native} → {LANGUAGES[p.target_language].native}
            </span>
            {p.id === path.id ? (
              <span className="badge done">{t("profile.active")}</span>
            ) : (
              <button className="btn secondary" disabled={s.busy} onClick={() => void vm.activate(p.id)}>
                {t("profile.switch")}
              </button>
            )}
          </div>
        ))}
        <Link href="/onboarding/" className="btn link">
          + {t("profile.add_path")}
        </Link>
      </section>

      <section className="card">
        <label className="field">
          <span>{t("profile.teaching")}</span>
          <select value={teaching} onChange={(e) => setTeaching(e.target.value as LanguageCode)}>
            {LANGUAGE_CODES.map((c) => (
              <option key={c} value={c}>
                {LANGUAGES[c].native} · {LANGUAGES[c].english}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>{t("profile.daily_goal")}</span>
          <select value={goal} onChange={(e) => setGoal(Number(e.target.value))}>
            {GOAL_OPTIONS.map((m) => (
              <option key={m} value={m}>
                {t("common.min", { n: m })}
              </option>
            ))}
          </select>
        </label>
        <button
          className="btn"
          disabled={s.busy || (teaching === path.teaching_language && goal === path.daily_goal_minutes)}
          onClick={() => void vm.updatePath(path.id, { teaching_language: teaching, daily_goal_minutes: goal })}
        >
          {t("profile.save")}
        </button>
        {s.saved && <span className="ok"> ✓</span>}
      </section>

      {s.error && <p className="error">{s.error}</p>}

      <div className="stack">
        <button className="btn secondary" onClick={() => void vm.logout()}>
          {t("profile.logout")}
        </button>
        <button
          className="btn danger"
          disabled={s.busy}
          onClick={() => {
            if (window.confirm(t("profile.delete_confirm"))) void vm.deleteAccount();
          }}
        >
          {t("profile.delete")}
        </button>
      </div>
    </>
  );
}
