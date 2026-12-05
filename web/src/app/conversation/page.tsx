"use client";

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";
import { ConversationVM, type ChatMessage } from "@/core/features/conversation_vm";
import { LANGUAGES } from "@/core/lang";
import { ErrorBox, Spinner } from "@/ui/components/common";
import { Shell, type SignedIn } from "@/ui/components/shell";
import { useServices, useT, type Translate } from "@/ui/app_context";
import { useStore, useVM } from "@/ui/use_store";

export default function ConversationPage() {
  return (
    <Suspense fallback={<Spinner />}>
      <Shell>{(ctx) => <ConversationLoader {...ctx} />}</Shell>
    </Suspense>
  );
}

function ConversationLoader(ctx: SignedIn) {
  const id = useSearchParams().get("id");
  if (!id) return <ErrorBox message="Missing conversation id" />;
  return <Conversation key={id} conversationId={id} {...ctx} />;
}

function Conversation({ conversationId, path }: SignedIn & { conversationId: string }) {
  const { api, tutor } = useServices();
  const vm = useVM(() => new ConversationVM(api, tutor));
  const s = useStore(vm.store);
  const engine = useStore(tutor.store);
  const t = useT();
  const [draft, setDraft] = useState("");
  const endRef = useRef<HTMLDivElement>(null);
  const target = LANGUAGES[path.target_language];

  useEffect(() => {
    void vm.load(conversationId);
  }, [vm, conversationId]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [s.messages.length, s.streaming]);

  if (s.status === "loading") return <Spinner />;
  if (s.status === "error" || !s.context) return <ErrorBox message={s.error ?? ""} onRetry={() => void vm.load(conversationId)} />;

  const scenario = s.context.scenario;
  const goal = typeof scenario?.brief.goal === "string" ? scenario.brief.goal : null;
  const usingModel = engine.choice === "model" && engine.status.state === "ready";

  const send = () => {
    // Keep the draft if the VM can't take it yet (previous turn still saving).
    if (!draft.trim() || !vm.canSend) return;
    const text = draft;
    setDraft("");
    void vm.send(text);
  };

  return (
    <>
      <div className="spread">
        <h1>{scenario?.title ?? t("practice.free")}</h1>
        {!s.ended && (
          <button className="btn link" onClick={() => void vm.end()}>
            {t("chat.end")}
          </button>
        )}
      </div>
      <p className="notice small">
        {t("practice.ai_notice")} {usingModel ? "" : t("practice.basic_active")}
      </p>
      {goal && <p className="muted small">🎯 {t("chat.goal", { goal })}</p>}

      <div className="chat" aria-live="polite">
        {s.messages.map((m) => (
          <Message key={m.key} m={m} t={t} lang={target.bcp47} />
        ))}
        {s.streaming !== null && (
          <div className="msg tutor" lang={target.bcp47}>
            {s.streaming || <span className="muted">{t("chat.thinking")}</span>}
          </div>
        )}
        <div ref={endRef} />
      </div>

      {s.taskCompleted && <p className="ok">✅ {t("chat.task_done")}</p>}
      {s.xpEarned > 0 && <p className="muted small">{t("lesson.xp", { n: s.xpEarned })}</p>}

      {s.unsaved && (
        <div className="error-box">
          <p>{t("chat.save_failed")}</p>
          <button className="btn secondary" disabled={s.sending} onClick={() => void vm.retrySave()}>
            {t("chat.retry_save")}
          </button>
        </div>
      )}
      {s.error && !s.unsaved && <p className="error">{s.error}</p>}

      {s.ended ? (
        <div className="stack">
          <p className="muted">{t("chat.ended")}</p>
          <Link className="btn" href="/practice/">
            {t("nav.practice")}
          </Link>
        </div>
      ) : (
        <form
          className="composer"
          onSubmit={(e) => {
            e.preventDefault();
            send();
          }}
        >
          <textarea
            rows={2}
            maxLength={1000}
            value={draft}
            lang={target.bcp47}
            placeholder={t("chat.placeholder", { lang: target.native })}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                send();
              }
            }}
          />
          <button className="btn" type="submit" disabled={!draft.trim() || !vm.canSend}>
            {t("chat.send")}
          </button>
        </form>
      )}
    </>
  );
}

function Message({ m, t, lang }: { m: ChatMessage; t: Translate; lang: string }) {
  const f = m.feedback;
  return (
    <>
      <div className={`msg ${m.role}`} lang={lang}>
        {m.content}
      </div>
      {m.role === "learner" && f && (f.corrections.length > 0 || f.natural_alternative) && (
        <div className="feedback">
          {f.corrections.map((c, i) => (
            <div className="fix" key={i}>
              <del lang={lang}>{c.excerpt}</del> → <ins lang={lang}>{c.suggestion}</ins>
              {c.explanation && <div className="muted small">{c.explanation}</div>}
            </div>
          ))}
          {f.natural_alternative && (
            <div className="fix">
              <span className="muted">{t("chat.better")}</span> <span lang={lang}>{f.natural_alternative}</span>
            </div>
          )}
        </div>
      )}
    </>
  );
}
