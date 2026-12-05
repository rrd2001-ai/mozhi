"use client";
// Builds the app services once (client-only) and exposes them to screens.
// Flutter: a ProviderScope with providers for api, session and tutor.

import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import type { LanguageCode } from "@/core/api/types";
import { createAppServices, type AppServices } from "@/core/app_services";
import { translate, type StringKey } from "@/core/i18n/strings";
import { useStore } from "./use_store";
import { webTutorPlatform } from "./web_platform";

const AppContext = createContext<AppServices | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [services, setServices] = useState<AppServices | null>(null);

  useEffect(() => {
    const s = createAppServices({
      baseUrl: process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080",
      tutorPlatform: webTutorPlatform,
    });
    setServices(s);
    void s.session.restore();
    void s.tutor.resume();
  }, []);

  if (!services) return <div className="center muted">…</div>;
  return <AppContext.Provider value={services}>{children}</AppContext.Provider>;
}

export function useServices(): AppServices {
  const s = useContext(AppContext);
  if (!s) throw new Error("useServices outside AppProvider");
  return s;
}

export type Translate = (key: StringKey, vars?: Record<string, string | number>) => string;

/** Translator for the signed-in user's interface language (or an override). */
export function useT(override?: LanguageCode): Translate {
  const { session } = useServices();
  const state = useStore(session.store);
  const lang = override ?? (state.status === "signed_in" ? session.uiLanguage : "en");
  return useCallback((key, vars) => translate(lang, key, vars), [lang]);
}
