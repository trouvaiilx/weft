import { useRef, useState } from "react";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Actions = { [name: string]: (...args: any[]) => any };

/**
 * The same functions for the component's lifetime, each running the latest
 * version of itself. Memoized children can then take a set of handlers without
 * re-rendering whenever the parent does.
 */
export function useStableActions<T extends object>(actions: T): T {
  const latest = useRef(actions);
  latest.current = actions;
  const [stable] = useState(
    () =>
      Object.fromEntries(
        Object.keys(actions).map((name) => [
          name,
          (...args: unknown[]) => (latest.current as Actions)[name](...args),
        ])
      ) as T
  );
  return stable;
}
