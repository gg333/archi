import { expect, it, vi } from "vitest";
import page from "../../website/help.html?raw";
import script from "../../docs/help/guide.js?raw";
import manifest from "../../docs/help/topics.json";
import { helpTopic } from "../components/HelpLink";

it("finds the five support tasks, navigates and recovers from empty search", () => {
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  document.body.innerHTML = new DOMParser().parseFromString(page, "text/html").body.innerHTML;
  // Run the same static, dependency-free script as the packaged webview.
  new Function(script)();
  const input = document.querySelector<HTMLInputElement>("#search")!;
  const active = () => document.querySelector("article:not([hidden])")?.id;
  for (const [query, expected] of [
    ["Why does my ZIP still open in Archive Utility?", "finder"],
    ["Why can’t I edit a RAR archive?", "edit"],
    ["Why is Archi asking for an extraction limit confirmation?", "limits"],
    ["Where can I find my files after interrupted extraction?", "recovery"],
    ["How do I open a split archive?", "split"],
  ]) {
    input.value = query;
    input.dispatchEvent(new Event("input"));
    input.dispatchEvent(new KeyboardEvent("keydown", {key:"Enter"}));
    expect(active()).toBe(expected);
  }
  document.querySelector<HTMLButtonElement>("#back")!.click();
  expect(active()).toBe("recovery");
  document.querySelector<HTMLButtonElement>("#forward")!.click();
  expect(active()).toBe("split");
  input.value = "<unrecognised>";
  input.dispatchEvent(new Event("input"));
  expect(document.querySelector<HTMLElement>("#empty")!.hidden).toBe(false);
  input.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
  expect(document.querySelectorAll("nav a:not([hidden])")).toHaveLength(manifest.length);
  vi.unstubAllGlobals();
});

it("connects error codes to bundled articles", () => {
  for (const code of ["missing_volume", "wrong_password", "archive_not_writable", "expansion_limit_exceeded",
    "recovery_pending", "invalid_destination", "drive_missing", "update_invalid", "unknown"]) {
    expect(manifest.some(t => t.id === helpTopic(code))).toBe(true);
  }
});
