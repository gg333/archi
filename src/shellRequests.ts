import { useEffect, useEffectEvent, useRef } from "react";
import type { ShellRequest } from "./types";

export type FileDropAction = "ignore" | "add" | "open" | "extract" | "ask" | "create";

export function fileDropAction(
  paths: string[],
  creating: boolean,
  archiveCanModify: boolean,
  isArchive: (path: string) => boolean,
): FileDropAction {
  if (!paths.length) return "ignore";
  if (creating) return "create";
  if (paths.every(isArchive)) {
    // An archive dropped on an editable archive could mean either; the user decides.
    if (archiveCanModify) return "ask";
    return paths.length === 1 ? "open" : "extract";
  }
  return archiveCanModify ? "add" : "create";
}

export function useShellRequests(
  ready: boolean,
  take: () => Promise<ShellRequest[]>,
  handle: (request: ShellRequest) => Promise<void>,
  takeRejections: () => Promise<string[]>,
  onRejected: (messages: string[]) => void,
  onError: (caught: unknown) => void,
) {
  const polling = useRef(false);
  const pending = useRef<ShellRequest[]>([]);
  const refused = useRef<string[]>([]);

  // Both native reads remove items. Keep the results across effect cleanup if
  // another operation or dialog starts while the IPC call is in flight.
  const dispatch = useEffectEvent(async () => {
    const request = pending.current.shift();
    if (request) await handle(request);
    else if (refused.current.length) onRejected(refused.current.splice(0));
  });
  const report = useEffectEvent(onError);

  useEffect(() => {
    if (!ready) return;
    let active = true;
    const poll = async () => {
      if (!active || polling.current) return;
      polling.current = true;
      try {
        if (!pending.current.length && !refused.current.length) {
          pending.current.push(...await take());
          if (active && !pending.current.length) refused.current = await takeRejections();
        }
        if (active) await dispatch();
      } catch (caught) {
        if (active) report(caught);
      } finally {
        polling.current = false;
      }
    };
    void poll();
    const timer = window.setInterval(poll, 400);
    return () => { active = false; window.clearInterval(timer); };
  }, [ready, take, takeRejections]);
}
