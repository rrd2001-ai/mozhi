// A tiny observable state holder. View models own one; UI subscribes.
//
// Flutter port: `ValueNotifier<S>` / `ChangeNotifier` (or a Riverpod
// `Notifier<S>`). React binds via `useStore` (useSyncExternalStore).

export type Listener = () => void;

export class Store<S> {
  private listeners = new Set<Listener>();

  constructor(private state: S) {}

  get value(): S {
    return this.state;
  }

  set(next: S | ((prev: S) => S)): void {
    const value = typeof next === "function" ? (next as (p: S) => S)(this.state) : next;
    if (Object.is(value, this.state)) return;
    this.state = value;
    for (const l of this.listeners) l();
  }

  /** Shallow-merge a partial update (object states only). */
  patch(partial: Partial<S>): void {
    this.set((prev) => ({ ...prev, ...partial }));
  }

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): S => this.state;
}

/** Async-operation state used by every screen. */
export type Load<T> =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: T }
  | { status: "error"; message: string };

export function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
