// Choose what to learn (the source language is the familiar language).
// Flutter: OnboardingNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { DirectionInfo, LanguageCode } from "../api/types";
import type { AuthSession } from "../auth/session";
import { errorMessage, Store, type Load } from "../state/store";

export interface OnboardingState {
  directions: Load<DirectionInfo[]>;
  source: LanguageCode;
  target: LanguageCode | null;
  dailyGoalMinutes: number;
  submitting: boolean;
  error: string | null;
}

export const GOAL_OPTIONS = [5, 10, 15, 20, 30];

export class OnboardingVM {
  readonly store: Store<OnboardingState>;

  constructor(
    private readonly api: MozhiApi,
    private readonly session: AuthSession,
  ) {
    this.store = new Store<OnboardingState>({
      directions: { status: "idle" },
      source: session.me?.preferences.familiar_language ?? "en",
      target: null,
      dailyGoalMinutes: 10,
      submitting: false,
      error: null,
    });
  }

  async load(): Promise<void> {
    this.store.patch({ directions: { status: "loading" } });
    try {
      const res = await this.api.languages();
      this.store.patch({ directions: { status: "ready", data: res.directions } });
    } catch (e) {
      this.store.patch({ directions: { status: "error", message: errorMessage(e) } });
    }
  }

  /** Targets for the current source, excluding directions the user already has. */
  get targets(): DirectionInfo[] {
    const s = this.store.value;
    if (s.directions.status !== "ready") return [];
    const existing = new Set(
      (this.session.me?.learning_paths ?? []).map((p) => `${p.source_language}-${p.target_language}`),
    );
    return s.directions.data.filter(
      (d) => d.source === s.source && !existing.has(`${d.source}-${d.target}`),
    );
  }

  setSource(source: LanguageCode) {
    this.store.patch({ source, target: null, error: null });
  }

  setTarget(target: LanguageCode) {
    this.store.patch({ target, error: null });
  }

  setGoal(minutes: number) {
    this.store.patch({ dailyGoalMinutes: minutes });
  }

  async submit(): Promise<boolean> {
    const s = this.store.value;
    if (!s.target || s.submitting) return false;
    this.store.patch({ submitting: true, error: null });
    try {
      await this.api.createLearningPath({
        direction: { source: s.source, target: s.target },
        daily_goal_minutes: s.dailyGoalMinutes,
      });
      await this.session.reloadMe();
      this.store.patch({ submitting: false });
      return true;
    } catch (e) {
      this.store.patch({ submitting: false, error: errorMessage(e) });
      return false;
    }
  }
}
