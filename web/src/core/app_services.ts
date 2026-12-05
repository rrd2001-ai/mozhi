// Composition root: builds every service once. The UI receives this through
// a React context. Flutter port: the same graph registered with Riverpod
// providers (or get_it) in `lib/core/app_services.dart`.

import { HttpClient } from "./api/http";
import { MozhiApi } from "./api/mozhi_api";
import { AuthSession } from "./auth/session";
import { BrowserTokenStore, type TokenStore } from "./auth/token_store";
import { LocalStorageKv, type KeyValueStore } from "./platform/kv";
import { TutorService, type TutorPlatform } from "./tutor/tutor_service";

export interface AppServices {
  api: MozhiApi;
  session: AuthSession;
  tutor: TutorService;
}

export interface AppServiceDeps {
  baseUrl: string;
  tokens?: TokenStore;
  kv?: KeyValueStore;
  tutorPlatform: TutorPlatform;
}

export function createAppServices(deps: AppServiceDeps): AppServices {
  const tokens = deps.tokens ?? new BrowserTokenStore();
  let session: AuthSession | null = null;
  const http = new HttpClient({
    baseUrl: deps.baseUrl,
    tokens,
    onSessionExpired: () => session?.expire(),
  });
  const api = new MozhiApi(http);
  session = new AuthSession(api, http, tokens);
  const tutor = new TutorService(deps.tutorPlatform, deps.kv ?? new LocalStorageKv());
  return { api, session, tutor };
}
