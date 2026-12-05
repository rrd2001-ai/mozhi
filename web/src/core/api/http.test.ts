import { describe, expect, it, vi } from "vitest";
import { MemoryTokenStore } from "../auth/token_store";
import { ApiError, HttpClient } from "./http";

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

const pair = (n: number) => ({ access_token: `a${n}`, refresh_token: `r${n}`, expires_in: 900, token_type: "Bearer" as const, refresh_expires_at: "2027-01-01T00:00:00Z" });

describe("HttpClient", () => {
  it("refreshes once on 401 and retries with the new token", async () => {
    const tokens = new MemoryTokenStore("a0", "r0");
    const seen: string[] = [];
    const fetchImpl = vi.fn(async (url: string | URL | Request, init?: RequestInit) => {
      const u = String(url);
      if (u.endsWith("/auth/refresh")) return json(200, pair(1));
      const auth = (init?.headers as Record<string, string>).authorization!;
      seen.push(auth);
      return auth === "Bearer a1" ? json(200, { ok: true }) : json(401, { error: { code: "unauthorized", message: "expired" } });
    });
    const http = new HttpClient({ baseUrl: "http://x", tokens, fetchImpl: fetchImpl as typeof fetch });

    // Two concurrent requests share one refresh.
    const [a, b] = await Promise.all([http.get("/api/v1/me"), http.get("/api/v1/progress")]);
    expect(a).toEqual({ ok: true });
    expect(b).toEqual({ ok: true });
    expect(fetchImpl.mock.calls.filter((c) => String(c[0]).endsWith("/auth/refresh"))).toHaveLength(1);
    expect(tokens.refreshToken()).toBe("r1");
  });

  it("expires the session when refresh fails", async () => {
    const tokens = new MemoryTokenStore("a0", "r0");
    const onSessionExpired = vi.fn();
    const fetchImpl = vi.fn(async (url: string | URL | Request) =>
      String(url).endsWith("/auth/refresh")
        ? json(401, { error: { code: "unauthorized", message: "reused" } })
        : json(401, { error: { code: "unauthorized", message: "expired" } }),
    );
    const http = new HttpClient({ baseUrl: "http://x", tokens, onSessionExpired, fetchImpl: fetchImpl as typeof fetch });
    await expect(http.get("/api/v1/me")).rejects.toMatchObject({ status: 401, code: "unauthorized" });
    expect(onSessionExpired).toHaveBeenCalledOnce();
    expect(tokens.refreshToken()).toBeNull();
  });

  it("maps contract errors and network failures", async () => {
    const tokens = new MemoryTokenStore();
    const bad = new HttpClient({
      baseUrl: "http://x",
      tokens,
      fetchImpl: (async () => json(422, { error: { code: "validation_failed", message: "bad email" } })) as typeof fetch,
    });
    await expect(bad.post("/api/v1/auth/login", {})).rejects.toEqual(new ApiError(422, "validation_failed", "bad email"));

    const down = new HttpClient({
      baseUrl: "http://x",
      tokens,
      fetchImpl: (async () => {
        throw new TypeError("fetch failed");
      }) as typeof fetch,
    });
    await expect(down.get("/health")).rejects.toMatchObject({ code: "network_error" });
  });
});
