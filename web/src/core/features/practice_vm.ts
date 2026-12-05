// Practice hub: scenarios and starting a conversation. Flutter: PracticeNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { ScenarioSummary } from "../api/types";
import { errorMessage, Store, type Load } from "../state/store";

export interface PracticeState {
  scenarios: Load<ScenarioSummary[]>;
  starting: boolean;
  error: string | null;
}

export class PracticeVM {
  readonly store = new Store<PracticeState>({ scenarios: { status: "idle" }, starting: false, error: null });

  constructor(private readonly api: MozhiApi) {}

  async load(pathId: string): Promise<void> {
    this.store.patch({ scenarios: { status: "loading" } });
    try {
      this.store.patch({ scenarios: { status: "ready", data: await this.api.scenarios(pathId) } });
    } catch (e) {
      this.store.patch({ scenarios: { status: "error", message: errorMessage(e) } });
    }
  }

  /** Returns the new conversation id. */
  async start(pathId: string, scenario: ScenarioSummary | null): Promise<string | null> {
    this.store.patch({ starting: true, error: null });
    try {
      const session = await this.api.startConversation({
        learning_path_id: pathId,
        mode: scenario ? scenario.mode : "free",
        scenario_id: scenario?.id,
        correction_style: "end_of_turn",
      });
      this.store.patch({ starting: false });
      return session.id;
    } catch (e) {
      this.store.patch({ starting: false, error: errorMessage(e) });
      return null;
    }
  }
}
