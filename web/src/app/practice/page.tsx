"use client";

import { useRouter } from "next/navigation";
import { useEffect } from "react";
import type { ScenarioSummary } from "@/core/api/types";
import { PracticeVM } from "@/core/features/practice_vm";
import { LoadView } from "@/ui/components/common";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { TutorSetup } from "@/ui/components/tutor_setup";
import { useServices, useT } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function PracticePage() {
  return <Shell>{(ctx) => <Practice {...ctx} />}</Shell>;
}

function Practice({ path }: SignedIn) {
  const { api, tutor } = useServices();
  const vm = useVM(() => new PracticeVM(api));
  const s = useStore(vm.store);
  const t = useT();
  const router = useRouter();

  useEffect(() => {
    void vm.load(path.id);
    void tutor.init();
  }, [vm, tutor, path.id]);

  const start = async (scenario: ScenarioSummary | null) => {
    const id = await vm.start(path.id, scenario);
    if (id) router.push(`/conversation/?id=${id}`);
  };

  return (
    <>
      <h1>{t("practice.title")}</h1>
      <TutorSetup />

      {s.error && <p className="error">{s.error}</p>}

      <button className="card link-card" style={{ width: "100%", textAlign: "left" }} disabled={s.starting} onClick={() => void start(null)}>
        <h2>💬 {t("practice.free")}</h2>
        <p className="muted small">{t("practice.free_desc")}</p>
      </button>

      <h2>{t("practice.scenarios")}</h2>
      <LoadView load={s.scenarios} onRetry={() => void vm.load(path.id)}>
        {(list) => (
          <>
            {list.map((sc) => (
              <button
                key={sc.id}
                className="card link-card"
                style={{ width: "100%", textAlign: "left" }}
                disabled={s.starting}
                onClick={() => void start(sc)}
              >
                <h2>{sc.title}</h2>
                <p className="muted small">{sc.description}</p>
                <span className="badge">
                  {sc.min_band}–{sc.max_band}
                </span>
              </button>
            ))}
          </>
        )}
      </LoadView>
    </>
  );
}
