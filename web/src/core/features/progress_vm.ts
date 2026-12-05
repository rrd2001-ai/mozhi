// Progress screen. Flutter: ProgressNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { ProgressResponse } from "../api/types";
import { errorMessage, Store, type Load } from "../state/store";

export class ProgressVM {
  readonly store = new Store<Load<ProgressResponse>>({ status: "idle" });

  constructor(private readonly api: MozhiApi) {}

  async load(pathId: string): Promise<void> {
    this.store.set({ status: "loading" });
    try {
      this.store.set({ status: "ready", data: await this.api.progress(pathId) });
    } catch (e) {
      this.store.set({ status: "error", message: errorMessage(e) });
    }
  }
}
