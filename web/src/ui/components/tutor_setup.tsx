"use client";
// Choose and prepare the on-device tutor: WebLLM model or the basic rules tutor.

import { formatSize, MODEL_OPTIONS, modelById } from "@/core/tutor/models";
import { useServices, useT } from "../app_context";
import { useStore } from "../use_store";
import { ProgressBar } from "./common";

export function TutorSetup() {
  const { tutor } = useServices();
  const s = useStore(tutor.store);
  const t = useT();
  const model = modelById(s.modelId);

  return (
    <section className="card">
      <h2>{t("practice.engine_title")}</h2>
      <p className="notice">{t("practice.ai_notice")}</p>

      {s.acceleratorAvailable === false && <p className="muted">{t("practice.no_webgpu")}</p>}

      {s.acceleratorAvailable && (
        <>
          <label className="field">
            <span>{t("practice.model")}</span>
            <select
              value={s.modelId}
              disabled={s.status.state === "loading"}
              onChange={(e) => void tutor.useModel(e.target.value).catch(() => undefined)}
            >
              {MODEL_OPTIONS.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label} ({formatSize(m.approxMB)}) – {m.description}
                </option>
              ))}
            </select>
          </label>

          {s.status.state === "loading" && (
            <div>
              <ProgressBar value={s.status.progress} />
              <p className="muted small">
                {t("practice.loading", { pct: Math.round(s.status.progress * 100) })}
              </p>
            </div>
          )}
          {s.choice === "model" && s.status.state === "ready" && (
            <p className="ok">{t("practice.ready", { model: model?.label ?? s.modelId })}</p>
          )}
          {s.status.state === "error" && <p className="error">{s.status.message}</p>}
          {(s.choice !== "model" || s.status.state === "not_loaded" || s.status.state === "error") && (
            <>
              <button className="btn" onClick={() => void tutor.useModel().catch(() => undefined)}>
                {t("practice.download", { size: formatSize(model?.approxMB ?? 0) })}
              </button>
              <p className="muted small">{t("practice.download_note")}</p>
            </>
          )}
        </>
      )}

      {s.choice === "rules" ? (
        <p className="muted">{t("practice.basic_active")}</p>
      ) : (
        <button className="btn link" onClick={() => tutor.useRules()}>
          {t("practice.basic")}
        </button>
      )}
    </section>
  );
}
