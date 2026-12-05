// WebLLM (WebGPU) tutor engine. Browser-only; the Flutter app replaces this
// file with a native on-device engine implementing the same interface.

import type { MLCEngineInterface } from "@mlc-ai/web-llm";
import type { TutorTurn } from "../../api/types";
import { Store } from "../../state/store";
import { TutorEngineError, type EngineStatus, type TutorEngine, type TutorRequest } from "../engine";
import { modelById, type ModelOption } from "../models";
import { parseTurn, partialReply } from "../parse";
import { systemPrompt, TURN_SCHEMA, userPrompt } from "../prompt";

/** True when this browser exposes a usable WebGPU adapter. */
export async function webGpuAvailable(): Promise<boolean> {
  if (typeof navigator === "undefined" || !("gpu" in navigator)) return false;
  try {
    const gpu = (navigator as unknown as { gpu: { requestAdapter(): Promise<unknown> } }).gpu;
    return (await gpu.requestAdapter()) !== null;
  } catch {
    return false;
  }
}

export class WebLlmEngine implements TutorEngine {
  readonly kind = "webllm" as const;
  readonly status = new Store<EngineStatus>({ state: "not_loaded" });
  private engine: MLCEngineInterface | null = null;
  private worker: Worker | null = null;
  private loading: Promise<void> | null = null;
  private readonly model: ModelOption;

  constructor(readonly modelId: string) {
    const m = modelById(modelId);
    if (!m) throw new TutorEngineError(`Unknown model ${modelId}`);
    this.model = m;
  }

  load(): Promise<void> {
    if (this.engine) return Promise.resolve();
    this.loading ??= this.doLoad().finally(() => {
      this.loading = null;
    });
    return this.loading;
  }

  private async doLoad(): Promise<void> {
    if (!(await webGpuAvailable())) {
      this.status.set({ state: "unavailable", reason: "webgpu" });
      throw new TutorEngineError("WebGPU is not available in this browser.");
    }
    this.status.set({ state: "loading", progress: 0, text: "" });
    try {
      // Loaded on demand: keeps WebLLM out of the initial page bundle.
      const webllm = await import("@mlc-ai/web-llm");
      this.worker = new Worker(new URL("./webllm.worker.ts", import.meta.url), { type: "module" });
      this.engine = await webllm.CreateWebWorkerMLCEngine(this.worker, this.modelId, {
        initProgressCallback: (r) =>
          this.status.set({ state: "loading", progress: r.progress, text: r.text }),
      });
      this.status.set({ state: "ready" });
    } catch (e) {
      this.worker?.terminate();
      this.worker = null;
      this.engine = null;
      const message = e instanceof Error ? e.message : String(e);
      this.status.set({ state: "error", message });
      throw new TutorEngineError(message);
    }
  }

  async respond(req: TutorRequest, onReply?: (partial: string) => void): Promise<TutorTurn> {
    await this.load();
    const engine = this.engine;
    if (!engine) throw new TutorEngineError("The tutor is not loaded.");

    const stream = await engine.chat.completions.create({
      messages: [
        { role: "system", content: systemPrompt(req) },
        { role: "user", content: userPrompt(req) },
      ],
      response_format: { type: "json_object", schema: JSON.stringify(TURN_SCHEMA) },
      temperature: 0.4,
      max_tokens: 700,
      stream: true,
      ...(this.model.disableThinking ? { extra_body: { enable_thinking: false } } : {}),
    });

    let raw = "";
    let shown = "";
    for await (const chunk of stream) {
      raw += chunk.choices[0]?.delta?.content ?? "";
      if (onReply) {
        const r = partialReply(raw);
        if (r !== shown) {
          shown = r;
          onReply(r);
        }
      }
    }
    return parseTurn(raw);
  }

  async dispose(): Promise<void> {
    await this.engine?.unload().catch(() => undefined);
    this.worker?.terminate();
    this.engine = null;
    this.worker = null;
    this.status.set({ state: "not_loaded" });
  }
}
