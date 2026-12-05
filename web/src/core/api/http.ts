// Minimal HTTP client: JSON in/out, bearer auth, one transparent refresh on
// 401, and errors mapped to the contract's stable error codes.
//
// Flutter port: `lib/core/api/http_client.dart` using `package:http` (or dio
// with an interceptor) with the same behaviour.

import type { ErrorCode, TokenPair } from "./types";
import type { TokenStore } from "../auth/token_store";

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: ErrorCode | "network_error",
    message: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

export interface HttpClientOptions {
  baseUrl: string;
  tokens: TokenStore;
  /** Called when refresh fails: the session is over. */
  onSessionExpired?: () => void;
  fetchImpl?: typeof fetch;
}

export class HttpClient {
  private refreshing: Promise<boolean> | null = null;
  private readonly fetchImpl: typeof fetch;

  constructor(private readonly opts: HttpClientOptions) {
    this.fetchImpl = opts.fetchImpl ?? ((...a) => fetch(...a));
  }

  get<T>(path: string): Promise<T> {
    return this.request<T>("GET", path);
  }

  post<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>("POST", path, body ?? {});
  }

  patch<T>(path: string, body: unknown): Promise<T> {
    return this.request<T>("PATCH", path, body);
  }

  delete<T>(path: string): Promise<T> {
    return this.request<T>("DELETE", path);
  }

  private async request<T>(method: string, path: string, body?: unknown, retried = false): Promise<T> {
    const headers: Record<string, string> = {};
    const access = this.opts.tokens.accessToken();
    if (access) headers.authorization = `Bearer ${access}`;
    if (body !== undefined) headers["content-type"] = "application/json";

    let res: Response;
    try {
      res = await this.fetchImpl(this.opts.baseUrl + path, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
      });
    } catch {
      throw new ApiError(0, "network_error", "Cannot reach the Mozhi server. Check your connection.");
    }

    if (res.status === 401 && access && !retried && !path.startsWith("/api/v1/auth/")) {
      if (await this.refresh()) return this.request<T>(method, path, body, true);
      this.opts.onSessionExpired?.();
    }

    if (res.status === 204) return undefined as T;
    const text = await res.text();
    const data: unknown = text ? safeJson(text) : undefined;
    if (!res.ok) {
      const err = (data as { error?: { code?: ErrorCode; message?: string } } | undefined)?.error;
      throw new ApiError(res.status, err?.code ?? "internal_error", err?.message ?? `HTTP ${res.status}`);
    }
    return data as T;
  }

  /** Restore a session from a stored refresh token (app start). */
  restore(): Promise<boolean> {
    return this.refresh();
  }

  /** Single-flight refresh: concurrent 401s share one refresh call. */
  private refresh(): Promise<boolean> {
    if (!this.refreshing) {
      this.refreshing = this.doRefresh().finally(() => {
        this.refreshing = null;
      });
    }
    return this.refreshing;
  }

  private async doRefresh(): Promise<boolean> {
    const refreshToken = this.opts.tokens.refreshToken();
    if (!refreshToken) return false;
    try {
      const res = await this.fetchImpl(this.opts.baseUrl + "/api/v1/auth/refresh", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ refresh_token: refreshToken }),
      });
      if (!res.ok) {
        this.opts.tokens.clear();
        return false;
      }
      this.opts.tokens.save((await res.json()) as TokenPair);
      return true;
    } catch {
      return false;
    }
  }
}

function safeJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
