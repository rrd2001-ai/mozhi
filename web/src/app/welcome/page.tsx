"use client";

import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { WelcomeVM } from "@/core/features/welcome_vm";
import { LANGUAGE_CODES, LANGUAGES } from "@/core/lang";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function WelcomePage() {
  const { session } = useServices();
  const vm = useVM(() => new WelcomeVM(session));
  const s = useStore(vm.store);
  const auth = useStore(session.store);
  const router = useRouter();
  // Before sign-in the UI follows the language picked in the form.
  const t = useT(s.familiarLanguage);

  useEffect(() => {
    if (auth.status === "signed_in") router.replace(session.activePath ? "/home/" : "/onboarding/");
  }, [auth, session, router]);

  return (
    <main className="page narrow">
      <h1>மொழி · Mozhi</h1>
      <p className="muted">{t("welcome.tagline")}</p>

      <form
        className="card"
        onSubmit={(e) => {
          e.preventDefault();
          void vm.submit();
        }}
      >
        <h2>{s.mode === "signup" ? t("welcome.signup") : t("welcome.signin")}</h2>

        {s.mode === "signup" && (
          <>
            <div className="field">
              <span>{t("auth.familiar")}</span>
              <div className="pills">
                {LANGUAGE_CODES.map((c) => (
                  <button
                    type="button"
                    key={c}
                    className={s.familiarLanguage === c ? "pill selected" : "pill"}
                    onClick={() => vm.update({ familiarLanguage: c })}
                    lang={LANGUAGES[c].bcp47}
                  >
                    {LANGUAGES[c].native}
                  </button>
                ))}
              </div>
            </div>
            <label className="field">
              <span>{t("auth.name")}</span>
              <input value={s.displayName} autoComplete="name" onChange={(e) => vm.update({ displayName: e.target.value })} />
            </label>
          </>
        )}

        <label className="field">
          <span>{t("auth.email")}</span>
          <input type="email" value={s.email} autoComplete="email" onChange={(e) => vm.update({ email: e.target.value })} />
        </label>
        <label className="field">
          <span>{t("auth.password")}</span>
          <input
            type="password"
            value={s.password}
            autoComplete={s.mode === "signup" ? "new-password" : "current-password"}
            onChange={(e) => vm.update({ password: e.target.value })}
          />
          {s.mode === "signup" && <small className="muted">{t("auth.password_hint")}</small>}
        </label>

        {s.error && <p className="error">{s.error}</p>}
        <button className="btn block" type="submit" disabled={!vm.canSubmit}>
          {s.submitting ? t("common.loading") : s.mode === "signup" ? t("welcome.signup") : t("welcome.signin")}
        </button>
        <button
          type="button"
          className="btn link block"
          onClick={() => vm.update({ mode: s.mode === "signup" ? "signin" : "signup" })}
        >
          {s.mode === "signup" ? t("auth.have_account") : t("auth.no_account")}
        </button>
      </form>
    </main>
  );
}
