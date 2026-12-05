# Client architecture and Flutter porting guide

The web app (`web/`) is the first client. It is laid out so the Flutter app
can be written by translating files one-to-one, not by redesigning. This
document explains the layers, the on-device AI tutor and the mapping to Dart.

## 1. Layers

```
web/src/
  core/            Plain TypeScript. No React, no Next.js, no DOM except behind interfaces.
    api/           schema.d.ts (generated from docs/api/openapi.yaml), types.ts aliases,
                   http.ts (bearer auth, single-flight refresh), mozhi_api.ts (one method per endpoint)
    auth/          TokenStore interface, AuthSession (restoring | signed_out | signed_in)
    state/         Store<S> observable + Load<T> async state
    platform/      KeyValueStore, id generation
    i18n/          interface strings (en, hi, ta, te), same keys on every platform
    tutor/         on-device tutor: engine contract, prompt, parser, rules engine, TutorService
      web/         WebLLM engine + worker (the only browser-specific tutor code)
    features/      one view model per screen (WelcomeVM, LessonVM, ConversationVM, …)
    app_services.ts  composition root: builds api, session, tutor from injected platform pieces
  ui/              React bindings: useStore, AppProvider, shared widgets
  app/             Next.js routes (static export). Screens only render VM state and call VM methods.
```

Rules that keep the port mechanical:

1. **All behaviour lives in `core/`.** A screen reads `vm.store` and calls
   `vm.someAction()`. If a screen contains an `if` about business state, it
   belongs in the VM.
2. **Platform pieces are interfaces injected at the composition root:**
   `TokenStore`, `KeyValueStore`, `TutorPlatform`. `core/` never touches
   `localStorage`, `navigator` or `window` directly, except the WebLLM engine
   under `tutor/web/`, which Flutter replaces.
3. **Types come from the OpenAPI contract**, never hand-written. Change
   `docs/api/openapi.yaml` first, then run `npm run gen:api` (web) and
   `openapi-generator` (Dart).
4. **No routing state in VMs.** VMs return results (`submit()` → `true`,
   `start()` → conversation id) and the screen navigates.

## 2. Mapping to Flutter

| Web (`web/src/…`) | Flutter (`mobile/lib/…`) |
|---|---|
| `core/state/store.ts` `Store<S>` | `ValueNotifier<S>` or a Riverpod `Notifier<S>` |
| `core/state/store.ts` `Load<T>` | sealed class `Load<T>` (`Idle`, `Loading`, `Ready`, `Failed`) |
| `ui/use_store.ts` `useStore` | `ValueListenableBuilder` / `ref.watch` |
| `core/api/schema.d.ts` + `types.ts` | `openapi-generator` Dart models (`dart-dio`) |
| `core/api/http.ts` | `dio` with an auth interceptor (same single-flight refresh) |
| `core/api/mozhi_api.ts` | `MozhiApi` class, same method names |
| `core/auth/token_store.ts` `BrowserTokenStore` | `flutter_secure_storage` (Keychain / Keystore) |
| `core/platform/kv.ts` `LocalStorageKv` | `shared_preferences` |
| `core/platform/ids.ts` | `package:uuid` v4 |
| `core/i18n/strings.ts` | ARB files `app_{en,hi,ta,te}.arb`, same keys; `{name}` placeholders match ARB syntax |
| `core/features/*_vm.ts` | `*_notifier.dart`, same state fields and methods |
| `core/tutor/{engine,prompt,parse,rules_engine,tutor_service}.ts` | Port unchanged in shape to Dart |
| `core/tutor/web/webllm_engine.ts` | Native on-device engine (see §3) implementing `TutorEngine` |
| `ui/web_platform.ts` `speak()` | `flutter_tts` |
| `app/<route>/page.tsx` | `go_router` route + screen widget |
| `app/globals.css` tokens | `ThemeData` / `ColorScheme` with the same values |

Routes use query parameters (`/lesson/?id=…`) because the web build is a
static export; in `go_router` they become path parameters.

## 3. The on-device tutor

No hosted AI provider is used. The model runs on the learner's device, and the
server never calls a model.

```
ConversationVM.send(text)
  ├─ TutorService.current()        model engine if chosen and ready, else RulesEngine
  ├─ engine.respond(request)       local inference; reply streams to the UI
  │     prompt.ts → model → parse.ts (defensive JSON → TutorTurn)
  └─ POST /conversations/{id}/turns   {client_turn_id, learner_text, turn, engine}
        server: validate, sanitize (cap corrections by band, clamp scores,
        normalise error codes), store, XP, activity/streak, mastery weight 0.25
```

- **Web engine:** WebLLM on WebGPU in a Web Worker. Models (`core/tutor/models.ts`):
  Qwen3 1.7B (default, ~2 GB), Gemma 4 E2B (~3.4 GB), Qwen3 0.6B (~1.4 GB).
  The download happens once and is cached by the browser.
- **Fallback:** `RulesEngine` works on every device with no download. It
  replies from per-language phrase banks and catches a few patterns. The UI
  says it is basic.
- **Flutter engine:** implement `TutorEngine` over a native runtime (for
  example MediaPipe LLM Inference or a llama.cpp binding) with the same
  prompt and parser. `TutorPlatform.acceleratorAvailable()` checks for a
  usable GPU/NPU and enough memory.
- **Trust:** because evaluation happens on the client, the server treats it
  as weak, advisory evidence: corrections are capped, scores clamped, mastery
  weight is 0.25 (lessons graded on the server use full weight), and XP for
  turns is capped per day. A modified client can inflate its own
  conversation feedback, but cannot change lesson grading.
- **Idempotency:** a turn is generated once and saved with `client_turn_id`.
  If saving fails, the VM keeps it as `unsaved` and retries with the same id;
  the server returns the stored result (`replayed: true`).

Known limits: small models are much weaker in Tamil and Telugu than in
English and Hindi. Run the evaluation set (plan item 3.14) per direction
before relying on model explanations in ta/te.

## 4. Testing

`npm test` runs Vitest over `src/core/**/*.test.ts`: parser, prompt injection
guard, rules engine, i18n completeness, HTTP refresh, and the lesson and
conversation VMs against fake APIs. The same cases should be ported as Dart
unit tests so both clients behave identically.
