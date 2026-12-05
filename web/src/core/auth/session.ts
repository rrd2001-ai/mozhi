// Signed-in state for the whole app. Flutter port: an `AuthNotifier`.

import type { HttpClient } from "../api/http";
import type { MozhiApi } from "../api/mozhi_api";
import type { AuthResponse, LanguageCode, LearningPath, MeResponse } from "../api/types";
import type { TokenStore } from "./token_store";
import { Store } from "../state/store";

export type SessionState =
  | { status: "restoring" }
  | { status: "signed_out" }
  | { status: "signed_in"; me: MeResponse };

export class AuthSession {
  readonly store = new Store<SessionState>({ status: "restoring" });

  constructor(
    private readonly api: MozhiApi,
    private readonly http: HttpClient,
    private readonly tokens: TokenStore,
  ) {}

  /** On app start: exchange a stored refresh token for a session. */
  async restore(): Promise<void> {
    if (!this.tokens.refreshToken()) {
      this.store.set({ status: "signed_out" });
      return;
    }
    try {
      if (await this.http.restore()) {
        await this.reloadMe();
        return;
      }
    } catch {
      // fall through
    }
    this.store.set({ status: "signed_out" });
  }

  async register(input: {
    email: string;
    password: string;
    displayName: string;
    familiarLanguage: LanguageCode;
  }): Promise<void> {
    const res = await this.api.register({
      email: input.email,
      password: input.password,
      display_name: input.displayName,
      familiar_language: input.familiarLanguage,
      interface_language: input.familiarLanguage,
      timezone: browserTimezone(),
      device_label: "web",
    });
    await this.signedIn(res);
  }

  async login(email: string, password: string): Promise<void> {
    await this.signedIn(await this.api.login({ email, password, device_label: "web" }));
  }

  async logout(): Promise<void> {
    const rt = this.tokens.refreshToken();
    if (rt) await this.api.logout(rt).catch(() => undefined);
    this.expire();
  }

  /** Called when the server rejects our tokens. */
  expire(): void {
    this.tokens.clear();
    this.store.set({ status: "signed_out" });
  }

  async reloadMe(): Promise<MeResponse> {
    const me = await this.api.me();
    this.store.set({ status: "signed_in", me });
    return me;
  }

  get me(): MeResponse | null {
    const s = this.store.value;
    return s.status === "signed_in" ? s.me : null;
  }

  get activePath(): LearningPath | null {
    const me = this.me;
    if (!me) return null;
    return me.learning_paths.find((p) => p.is_active) ?? me.learning_paths[0] ?? null;
  }

  /** Language for UI strings: interface preference, else familiar language. */
  get uiLanguage(): LanguageCode {
    return this.me?.preferences.interface_language ?? "en";
  }

  private async signedIn(res: AuthResponse): Promise<void> {
    this.tokens.save(res.tokens);
    await this.reloadMe();
  }
}

function browserTimezone(): string | undefined {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return undefined;
  }
}
