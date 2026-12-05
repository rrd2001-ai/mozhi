// Web implementation of the tutor platform: WebGPU + WebLLM.
// Flutter supplies its own TutorPlatform (native on-device runtime).

import type { TutorPlatform } from "@/core/tutor/tutor_service";
import { WebLlmEngine, webGpuAvailable } from "@/core/tutor/web/webllm_engine";

export const webTutorPlatform: TutorPlatform = {
  acceleratorAvailable: webGpuAvailable,
  createModelEngine: (modelId) => new WebLlmEngine(modelId),
};

/** Read text aloud with the browser's speech synthesis (listening exercises). */
export function speak(text: string, bcp47: string): void {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
  window.speechSynthesis.cancel();
  const u = new SpeechSynthesisUtterance(text);
  u.lang = bcp47;
  u.rate = 0.9;
  window.speechSynthesis.speak(u);
}
