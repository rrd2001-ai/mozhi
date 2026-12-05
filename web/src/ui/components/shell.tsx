"use client";
// Signed-in frame: guards the route and shows the bottom navigation.

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, type ReactNode } from "react";
import type { LearningPath, MeResponse } from "@/core/api/types";
import { useServices, useT } from "../app_context";
import { useStore } from "../use_store";
import { Spinner } from "./common";

const NAV = [
  { href: "/home/", key: "nav.home" },
  { href: "/learn/", key: "nav.learn" },
  { href: "/practice/", key: "nav.practice" },
  { href: "/progress/", key: "nav.progress" },
  { href: "/profile/", key: "nav.profile" },
] as const;

export interface SignedIn {
  me: MeResponse;
  path: LearningPath;
}

/**
 * Renders children only for a signed-in user with a learning path; otherwise
 * redirects to /welcome or /onboarding.
 */
export function Shell({
  children,
  nav = true,
}: {
  children: (ctx: SignedIn) => ReactNode;
  nav?: boolean;
}) {
  const { session } = useServices();
  const state = useStore(session.store);
  const router = useRouter();
  const pathname = usePathname();
  const t = useT();
  const path = state.status === "signed_in" ? session.activePath : null;

  useEffect(() => {
    if (state.status === "signed_out") router.replace("/welcome/");
    else if (state.status === "signed_in" && !path) router.replace("/onboarding/");
  }, [state.status, path, router]);

  if (state.status !== "signed_in" || !path) return <Spinner />;

  return (
    <div className="app">
      <main className="page">{children({ me: state.me, path })}</main>
      {nav && (
        <nav className="tabs" aria-label="Main">
          {NAV.map((n) => (
            <Link key={n.href} href={n.href} className={pathname?.startsWith(n.href.slice(0, -1)) ? "tab active" : "tab"}>
              {t(n.key)}
            </Link>
          ))}
        </nav>
      )}
    </div>
  );
}
