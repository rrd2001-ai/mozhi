"use client";
// React binding for core Stores. Flutter equivalent: ValueListenableBuilder /
// ref.watch.

import { useState, useSyncExternalStore } from "react";
import type { Store } from "@/core/state/store";

export function useStore<S>(store: Store<S>): S {
  return useSyncExternalStore(store.subscribe, store.getSnapshot, store.getSnapshot);
}

/** Create a view model once per mounted screen. */
export function useVM<T>(factory: () => T): T {
  const [vm] = useState(factory);
  return vm;
}
