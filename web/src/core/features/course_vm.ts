// Course map. Flutter: CourseNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { CourseMap } from "../api/types";
import { errorMessage, Store, type Load } from "../state/store";

export class CourseVM {
  readonly store = new Store<Load<CourseMap>>({ status: "idle" });

  constructor(private readonly api: MozhiApi) {}

  async load(pathId: string): Promise<void> {
    this.store.set({ status: "loading" });
    try {
      this.store.set({ status: "ready", data: await this.api.courseMap(pathId) });
    } catch (e) {
      this.store.set({ status: "error", message: errorMessage(e) });
    }
  }
}
