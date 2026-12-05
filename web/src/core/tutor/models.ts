// On-device model catalogue for the web (WebLLM prebuilt models).
// Sizes are approximate GPU memory needs from WebLLM's model list; the
// download is of similar size and is cached by the browser after first use.
//
// Quality note: models this small handle English well and Hindi reasonably;
// Tamil and Telugu output is noticeably weaker. Evaluate per direction
// (plan item 3.14) before relying on them for explanations in ta/te.

export interface ModelOption {
  id: string;
  label: string;
  approxMB: number;
  description: string;
  /** Qwen3 models need thinking disabled for direct answers. */
  disableThinking: boolean;
}

export const MODEL_OPTIONS: ModelOption[] = [
  {
    id: "Qwen3-1.7B-q4f16_1-MLC",
    label: "Qwen3 1.7B",
    approxMB: 2040,
    description: "Recommended. Multilingual, runs on most laptops.",
    disableThinking: true,
  },
  {
    id: "gemma-4-E2B-it-q4f16_1-MLC",
    label: "Gemma 4 E2B",
    approxMB: 3390,
    description: "Better language quality. Needs a stronger GPU.",
    disableThinking: false,
  },
  {
    id: "Qwen3-0.6B-q4f16_1-MLC",
    label: "Qwen3 0.6B",
    approxMB: 1400,
    description: "Lightest. Faster on weak devices, lower quality.",
    disableThinking: true,
  },
];

export const DEFAULT_MODEL_ID = MODEL_OPTIONS[0]!.id;

export function modelById(id: string): ModelOption | undefined {
  return MODEL_OPTIONS.find((m) => m.id === id);
}

export function formatSize(mb: number): string {
  return mb >= 1000 ? `~${(mb / 1000).toFixed(1)} GB` : `~${Math.round(mb)} MB`;
}
