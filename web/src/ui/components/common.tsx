"use client";

import type { ReactNode } from "react";
import type { Load } from "@/core/state/store";
import { useT } from "../app_context";

export function Spinner({ label }: { label?: string }) {
  const t = useT();
  return (
    <div className="center muted" role="status">
      {label ?? t("common.loading")}
    </div>
  );
}

export function ErrorBox({ message, onRetry }: { message: string; onRetry?: () => void }) {
  const t = useT();
  return (
    <div className="error-box" role="alert">
      <p>{message}</p>
      {onRetry && (
        <button className="btn secondary" onClick={onRetry}>
          {t("common.retry")}
        </button>
      )}
    </div>
  );
}

/** Render a Load<T>: spinner, error with retry, or the content. */
export function LoadView<T>({
  load,
  onRetry,
  children,
}: {
  load: Load<T>;
  onRetry?: () => void;
  children: (data: T) => ReactNode;
}) {
  if (load.status === "ready") return <>{children(load.data)}</>;
  if (load.status === "error") return <ErrorBox message={load.message} onRetry={onRetry} />;
  return <Spinner />;
}

export function ProgressBar({ value, label }: { value: number; label?: string }) {
  const pct = Math.round(Math.max(0, Math.min(1, value)) * 100);
  return (
    <div className="bar" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label={label}>
      <div className="bar-fill" style={{ width: `${pct}%` }} />
    </div>
  );
}
