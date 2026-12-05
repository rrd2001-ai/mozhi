// Static language metadata used before the API responds (onboarding) and
// for display. The API's /languages list is authoritative for availability.

import type { LanguageCode } from "./api/types";

export interface LanguageMeta {
  code: LanguageCode;
  english: string;
  native: string;
  /** BCP-47 tag for speech synthesis and Intl. */
  bcp47: string;
  greeting: string;
}

export const LANGUAGES: Record<LanguageCode, LanguageMeta> = {
  en: { code: "en", english: "English", native: "English", bcp47: "en-IN", greeting: "Hello" },
  hi: { code: "hi", english: "Hindi", native: "हिन्दी", bcp47: "hi-IN", greeting: "नमस्ते" },
  ta: { code: "ta", english: "Tamil", native: "தமிழ்", bcp47: "ta-IN", greeting: "வணக்கம்" },
  te: { code: "te", english: "Telugu", native: "తెలుగు", bcp47: "te-IN", greeting: "నమస్కారం" },
};

export const LANGUAGE_CODES: LanguageCode[] = ["en", "hi", "ta", "te"];

export function languageName(code: LanguageCode, inLanguage: LanguageCode = "en"): string {
  const m = LANGUAGES[code];
  return inLanguage === code ? m.native : `${m.native} · ${m.english}`;
}
