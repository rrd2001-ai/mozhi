// Home: daily goal, streak, recommendation, next lesson. Flutter: HomeNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { CourseMap, ProgressResponse } from "../api/types";
import { errorMessage, Store, type Load } from "../state/store";

export interface HomeData {
  progress: ProgressResponse;
  course: CourseMap;
}

export class HomeVM {
  readonly store = new Store<Load<HomeData>>({ status: "idle" });

  constructor(private readonly api: MozhiApi) {}

  async load(pathId: string): Promise<void> {
    this.store.set({ status: "loading" });
    try {
      const [progress, course] = await Promise.all([this.api.progress(pathId), this.api.courseMap(pathId)]);
      this.store.set({ status: "ready", data: { progress, course } });
    } catch (e) {
      this.store.set({ status: "error", message: errorMessage(e) });
    }
  }
}

export function goalProgress(p: ProgressResponse): { doneMin: number; goalMin: number; ratio: number } {
  const goalMin = p.learning_path.daily_goal_minutes;
  const doneMin = Math.floor(p.xp.today_active_seconds / 60);
  return { doneMin, goalMin, ratio: Math.min(1, p.xp.today_active_seconds / (goalMin * 60)) };
}
