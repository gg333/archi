import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ShellRequest } from "./types";
import { fileDropAction, useShellRequests } from "./shellRequests";

describe("file drop routing", () => {
  const isArchive = (path: string) => path.endsWith(".zip") || path.endsWith(".7z");

  it("routes drops by the current workspace", () => {
    expect(fileDropAction([], false, false, isArchive)).toBe("ignore");
    expect(fileDropAction(["/tmp/report.pdf"], true, false, isArchive)).toBe("create");
    expect(fileDropAction(["/tmp/report.pdf"], false, true, isArchive)).toBe("add");
    expect(fileDropAction(["/tmp/nested.zip", "/tmp/report.pdf"], false, true, isArchive)).toBe("add");
    expect(fileDropAction(["/tmp/nested.zip"], false, true, isArchive)).toBe("ask");
    expect(fileDropAction(["/tmp/one.zip"], false, false, isArchive)).toBe("open");
    expect(fileDropAction(["/tmp/one.zip", "/tmp/two.7z"], false, false, isArchive)).toBe("extract");
    expect(fileDropAction(["/tmp/one.zip", "/tmp/report.pdf"], false, false, isArchive)).toBe("create");
  });
});

describe("shell request queue", () => {
  const extract: ShellRequest = { version: 1, action: "extract_here", paths: ["/tmp/one.zip"], createdAt: 1, nonce: "1" };
  const noRejections = async () => [];

  it("waits for settings and dispatches a cold launch once with the latest handler", async () => {
    const take = vi.fn(async () => [extract]);
    const initial = vi.fn(async () => {});
    const latest = vi.fn(async () => {});
    const { rerender, unmount } = renderHook(({ ready, handle }) =>
      useShellRequests(ready, take, handle, noRejections, vi.fn(), vi.fn()),
      { initialProps: { ready: false, handle: initial }, reactStrictMode: true });
    expect(take).not.toHaveBeenCalled();
    await act(async () => {
      rerender({ ready: true, handle: initial });
      rerender({ ready: true, handle: latest });
    });
    expect(take).toHaveBeenCalledTimes(1);
    expect(initial).not.toHaveBeenCalled();
    expect(latest).toHaveBeenCalledExactlyOnceWith(extract);
    unmount();
  });

  it("retains a destructive read across a busy interval and resumes in order", async () => {
    let finish!: (requests: ShellRequest[]) => void;
    const take = vi.fn(() => new Promise<ShellRequest[]>((resolve) => { finish = resolve; }));
    const handle = vi.fn(async (_request: ShellRequest) => {});
    const { rerender, unmount } = renderHook((ready) =>
      useShellRequests(ready, take, handle, noRejections, vi.fn(), vi.fn()), { initialProps: true });
    rerender(false);
    await act(async () => finish([extract, { ...extract, action: "test_archive", nonce: "2" }]));
    expect(handle).not.toHaveBeenCalled();
    rerender(true);
    rerender(false);
    await act(async () => {});
    rerender(true);
    expect(handle.mock.calls.map(([request]) => request.action)).toEqual(["extract_here", "test_archive"]);
    expect(take).toHaveBeenCalledTimes(1);
    unmount();
  });
});
