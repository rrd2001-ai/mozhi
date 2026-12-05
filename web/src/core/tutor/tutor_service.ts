// App-wide tutor manager: detects device capability, remembers the learner's
// engine choice, keeps one model loaded across conversations, and always has
// the rules engine as a fallback. Platform specifics are injected, so this
// file ports to Dart unchanged in shape.

import type { KeyValueStore } from "../platform/kv";
import { Store } from "../state/store";
import type { EngineStatus, TutorEngine } from "./engine";
import { DEFAULT_MODEL_ID, modelById } from "./models";
import { RulesEngine } from "./rules_engine";

export type EngineChoice = "model" | "rules";

export interface TutorServiceState {
  /** null while detecting. */
  acceleratorAvailable: boolean | null;
  /** null until the learner has chosen. */
  choice: EngineChoice | null;
  modelId: string;
  status: EngineStatus;
}

export interface TutorPlatform {
  /** WebGPU on web; GPU/NPU support check on mobile. */
  acceleratorAvailable(): Promise<boolean>;
  createModelEngine(modelId: string): TutorEngine;
}

const CHOICE_KEY = "mozhi.tutor.choice";
const MODEL_KEY = "mozhi.tutor.model";

export class TutorService {
  readonly store: Store<TutorServiceState>;
  private modelEngine: TutorEngine | null = null;
  private unsubscribe: (() => void) | null = null;
  private readonly rules = new RulesEngine();

  constructor(
    private readonly platform: TutorPlatform,
    private readonly kv: KeyValueStore,
  ) {
    const savedModel = kv.get(MODEL_KEY);
    const choice = kv.get(CHOICE_KEY);
    this.store = new Store<TutorServiceState>({
      acceleratorAvailable: null,
      choice: choice === "model" || choice === "rules" ? choice : null,
      modelId: savedModel && modelById(savedModel) ? savedModel : DEFAULT_MODEL_ID,
      status: { state: "not_loaded" },
    });
  }

  async init(): Promise<void> {
    if (this.store.value.acceleratorAvailable !== null) return;
    const ok = await this.platform.acceleratorAvailable();
    this.store.patch({ acceleratorAvailable: ok });
    if (!ok && this.store.value.choice === "model") this.store.patch({ choice: null });
  }

  /** Choose and start loading an on-device model. */
  async useModel(modelId: string = this.store.value.modelId): Promise<void> {
    if (!modelById(modelId)) throw new Error(`Unknown model ${modelId}`);
    if (this.modelEngine && this.modelEngine.modelId !== modelId) {
      await this.disposeModel();
    }
    this.kv.set(CHOICE_KEY, "model");
    this.kv.set(MODEL_KEY, modelId);
    this.store.patch({ choice: "model", modelId });
    if (!this.modelEngine) {
      this.modelEngine = this.platform.createModelEngine(modelId);
      this.unsubscribe = this.modelEngine.status.subscribe(() =>
        this.store.patch({ status: this.modelEngine!.status.value }),
      );
      this.store.patch({ status: this.modelEngine.status.value });
    }
    await this.modelEngine.load();
  }

  useRules(): void {
    this.kv.set(CHOICE_KEY, "rules");
    this.store.patch({ choice: "rules" });
  }

  /**
   * The engine to use right now: the model when chosen and ready, otherwise
   * the rules engine. Never throws, so a conversation can always continue.
   */
  current(): TutorEngine {
    const s = this.store.value;
    if (s.choice === "model" && this.modelEngine && s.status.state === "ready") {
      return this.modelEngine;
    }
    return this.rules;
  }

  /** Resume a previous model choice (model files are cached after first download). */
  async resume(): Promise<void> {
    await this.init();
    const s = this.store.value;
    if (s.choice === "model" && s.acceleratorAvailable && !this.modelEngine) {
      await this.useModel(s.modelId).catch(() => undefined);
    }
  }

  private async disposeModel(): Promise<void> {
    this.unsubscribe?.();
    await this.modelEngine?.dispose();
    this.modelEngine = null;
    this.store.patch({ status: { state: "not_loaded" } });
  }
}
