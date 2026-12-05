"use client";
// Entry: route by session state.

import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { Spinner } from "@/ui/components/common";
import { useServices } from "@/ui/app_context";
import { useStore } from "@/ui/use_store";

export default function Index() {
  const { session } = useServices();
  const state = useStore(session.store);
  const router = useRouter();

  useEffect(() => {
    if (state.status === "signed_out") router.replace("/welcome/");
    else if (state.status === "signed_in") router.replace(session.activePath ? "/home/" : "/onboarding/");
  }, [state, session, router]);

  return <Spinner />;
}
