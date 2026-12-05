// Sign in / create account. Flutter: WelcomeNotifier.

import type { LanguageCode } from "../api/types";
import type { AuthSession } from "../auth/session";
import { errorMessage, Store } from "../state/store";

export interface WelcomeState {
  mode: "signin" | "signup";
  email: string;
  password: string;
  displayName: string;
  familiarLanguage: LanguageCode;
  submitting: boolean;
  error: string | null;
}

export class WelcomeVM {
  readonly store = new Store<WelcomeState>({
    mode: "signup",
    email: "",
    password: "",
    displayName: "",
    familiarLanguage: "ta",
    submitting: false,
    error: null,
  });

  constructor(private readonly session: AuthSession) {}

  update(p: Partial<Omit<WelcomeState, "submitting" | "error">>) {
    this.store.patch({ ...p, error: null });
  }

  get canSubmit(): boolean {
    const s = this.store.value;
    const base = /\S+@\S+\.\S+/.test(s.email) && s.password.length >= (s.mode === "signup" ? 10 : 1);
    return !s.submitting && base && (s.mode === "signin" || s.displayName.trim().length > 0);
  }

  async submit(): Promise<boolean> {
    if (!this.canSubmit) return false;
    const s = this.store.value;
    this.store.patch({ submitting: true, error: null });
    try {
      if (s.mode === "signup") {
        await this.session.register({
          email: s.email.trim(),
          password: s.password,
          displayName: s.displayName.trim(),
          familiarLanguage: s.familiarLanguage,
        });
      } else {
        await this.session.login(s.email.trim(), s.password);
      }
      this.store.patch({ submitting: false });
      return true;
    } catch (e) {
      this.store.patch({ submitting: false, error: errorMessage(e) });
      return false;
    }
  }
}
