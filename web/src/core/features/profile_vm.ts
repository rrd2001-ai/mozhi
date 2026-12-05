// Profile: switch paths, change teaching language and goal, sign out, delete.
// Flutter: ProfileNotifier.

import type { MozhiApi } from "../api/mozhi_api";
import type { LanguageCode } from "../api/types";
import type { AuthSession } from "../auth/session";
import { errorMessage, Store } from "../state/store";

export interface ProfileState {
  busy: boolean;
  error: string | null;
  saved: boolean;
}

export class ProfileVM {
  readonly store = new Store<ProfileState>({ busy: false, error: null, saved: false });

  constructor(
    private readonly api: MozhiApi,
    private readonly session: AuthSession,
  ) {}

  async activate(pathId: string): Promise<void> {
    await this.run(async () => {
      await this.api.activateLearningPath(pathId);
      await this.session.reloadMe();
    });
  }

  async updatePath(pathId: string, update: { teaching_language?: LanguageCode; daily_goal_minutes?: number }) {
    await this.run(async () => {
      await this.api.updateLearningPath(pathId, update);
      await this.session.reloadMe();
      this.store.patch({ saved: true });
    });
  }

  async logout(): Promise<void> {
    await this.session.logout();
  }

  async deleteAccount(): Promise<void> {
    await this.run(async () => {
      await this.api.deleteAccount();
      this.session.expire();
    });
  }

  private async run(fn: () => Promise<void>): Promise<void> {
    this.store.set({ busy: true, error: null, saved: false });
    try {
      await fn();
      this.store.patch({ busy: false });
    } catch (e) {
      this.store.set({ busy: false, error: errorMessage(e), saved: false });
    }
  }
}
