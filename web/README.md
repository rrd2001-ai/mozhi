# Mozhi web

Next.js client (static export) for the Mozhi API. The AI tutor runs in the
browser (WebLLM on WebGPU) with a rule-based fallback; no AI provider or API
key is involved.

```sh
cp .env.example .env.local   # NEXT_PUBLIC_API_URL=http://localhost:8080
npm install
npm run dev                  # http://localhost:3000 (API must be running)
npm test                     # core unit tests
npm run typecheck
npm run build                # static site in out/
npm run gen:api              # regenerate types after changing docs/api/openapi.yaml
```

Builds use webpack (`--webpack`), not Turbopack: Turbopack copies the
WebLLM worker (`new Worker(new URL(...))`) as a raw `.ts` asset instead of
compiling it, so the model would never start.

If this folder is inside iCloud Drive (for example `~/Documents` with
"Optimize Mac Storage"), macOS can evict `node_modules` files and every
build stalls while they download. Keep the checkout outside iCloud, or
exclude `node_modules` from sync.

The API must allow the web origin (`CORS_ORIGINS=http://localhost:3000`).

The on-device model needs a browser with WebGPU (recent Chrome or Edge on
desktop; Safari 26+). Other browsers get the basic tutor.

Structure and the Flutter porting map: [../docs/client-architecture.md](../docs/client-architecture.md).
