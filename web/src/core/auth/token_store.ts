// Token persistence behind an interface so each platform picks its storage.
//
// Web (this file): access token in memory, refresh token in localStorage so
// sessions survive reloads. localStorage is readable by any script on the
// origin, so an XSS bug would expose the refresh token. Hardening path (plan
// item 1.21): move the refresh token to an HttpOnly cookie set by the API.
//
// Flutter: `flutter_secure_storage` (Keychain / Android Keystore).

import type { TokenPair } from "../api/types";

export interface TokenStore {
  accessToken(): string | null;
  refreshToken(): string | null;
  save(tokens: TokenPair): void;
  clear(): void;
}

const REFRESH_KEY = "mozhi.refresh_token";

export class BrowserTokenStore implements TokenStore {
  private access: string | null = null;

  accessToken() {
    return this.access;
  }

  refreshToken() {
    return typeof localStorage === "undefined" ? null : localStorage.getItem(REFRESH_KEY);
  }

  save(tokens: TokenPair) {
    this.access = tokens.access_token;
    localStorage.setItem(REFRESH_KEY, tokens.refresh_token);
  }

  clear() {
    this.access = null;
    if (typeof localStorage !== "undefined") localStorage.removeItem(REFRESH_KEY);
  }
}

/** In-memory store for tests. */
export class MemoryTokenStore implements TokenStore {
  constructor(
    private access: string | null = null,
    private refresh: string | null = null,
  ) {}
  accessToken() {
    return this.access;
  }
  refreshToken() {
    return this.refresh;
  }
  save(t: TokenPair) {
    this.access = t.access_token;
    this.refresh = t.refresh_token;
  }
  clear() {
    this.access = this.refresh = null;
  }
}
