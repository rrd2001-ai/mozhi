"use client";

import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { GOAL_OPTIONS, OnboardingVM } from "@/core/features/onboarding_vm";
import { LANGUAGE_CODES, LANGUAGES } from "@/core/lang";
import { LoadView, Spinner } from "@/ui/components/common";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function OnboardingPage() {
  const { api, session } = useServices();
  const auth = useStore(session.store);
  const router = useRouter();

  useEffect(() => {
    if (auth.status === "signed_out") router.replace("/welcome/");
  }, [auth.status, router]);

  if (auth.status !== "signed_in") return <Spinner />;
  return <Onboarding api={api} session={session} />;
}

function Onboarding({ api, session }: Pick<ReturnType<typeof useServices>, "api" | "session">) {
  const vm = useVM(() => new OnboardingVM(api, session));
  const s = useStore(vm.store);
  const t = useT();
  const router = useRouter();

  useEffect(() => {
    void vm.load();
  }, [vm]);

  return (
    <main className="page narrow">
      <h1>{t("onboarding.target_title")}</h1>

      <div className="field">
        <span>{t("auth.familiar")}</span>
        <div className="pills">
          {LANGUAGE_CODES.map((c) => (
            <button key={c} className={s.source === c ? "pill selected" : "pill"} onClick={() => vm.setSource(c)}>
              {LANGUAGES[c].native}
            </button>
          ))}
        </div>
      </div>
      <p className="muted">{t("onboarding.target_sub", { lang: LANGUAGES[s.source].native })}</p>

      <LoadView load={s.directions} onRetry={() => void vm.load()}>
        {() => (
          <div className="lang-grid">
            {vm.targets.map((d) => (
              <button
                key={d.target}
                className={s.target === d.target ? "lang-card selected" : "lang-card"}
                onClick={() => vm.setTarget(d.target)}
              >
                <span className="native" lang={LANGUAGES[d.target].bcp47}>
                  {LANGUAGES[d.target].native}
                </span>
                <span className="muted small">{LANGUAGES[d.target].english}</span>
                {!d.content_available && <span className="muted small"> · {t("onboarding.coming_soon")}</span>}
              </button>
            ))}
          </div>
        )}
      </LoadView>

      <div className="field">
        <span>{t("onboarding.goal")}</span>
        <div className="pills">
          {GOAL_OPTIONS.map((m) => (
            <button key={m} className={s.dailyGoalMinutes === m ? "pill selected" : "pill"} onClick={() => vm.setGoal(m)}>
              {t("common.min", { n: m })}
            </button>
          ))}
        </div>
      </div>

      {s.error && <p className="error">{s.error}</p>}
      <button
        className="btn block"
        disabled={!s.target || s.submitting}
        onClick={async () => {
          if (await vm.submit()) router.replace("/home/");
        }}
      >
        {t("onboarding.start")}
      </button>
    </main>
  );
}
