import { useState, useEffect, useRef, type FormEvent } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { isPermissionGranted, requestPermission } from "@tauri-apps/plugin-notification";
import { defaults, usePreferences, useUpdates, writePreferences, SettingsWindow } from "./Preferences";
import { useColumns } from "./BrowserTools";
import type { Settings, ShellIntegrationStatus } from "../types";
import {
  archiveError,
  getSettings,
  saveSettings,
  resetSettings,
  recentArchives,
  shellIntegrationStatus,
  clearRecentArchives,
  clearDiagnostics,
  exportDiagnostics,
} from "../api";

export async function notificationPermission() {
  return (await isPermissionGranted()) || (await requestPermission()) === "granted";
}

// Dedicated webview. Only the archive window consumes Finder requests and menu events.
export function SettingsHost() {
  const [saved, setSaved] = usePreferences();
  const [draft, setDraft] = useState(saved);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [version, setVersion] = useState<string | null>(null);
  const [integration, setIntegration] = useState<ShellIntegrationStatus | null>(null);
  const [count, setCount] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState("");
  const [finderPage, setFinderPage] = useState((window as Window & { __ARCHI_FINDER__?: boolean }).__ARCHI_FINDER__ ? 1 : 0);
  const [updatesPage, setUpdatesPage] = useState(0);
  const updates = useUpdates(false, false);
  const layout = useColumns("name", false, () => {});
  const saving = useRef(false);
  function fail(e: unknown) {
    setError(archiveError(e).message);
  }
  function feedback(notice: string) {
    setStatus(notice);
    setError(null);
  }
  function refresh() {
    void shellIntegrationStatus().then(setIntegration).catch(fail);
  }
  function refreshCount() {
    void recentArchives()
      .then((values) => setCount(values.length))
      .catch(fail);
  }
  function check() {
    setUpdatesPage((n) => n + 1);
    void updates.check();
  }
  useEffect(() => {
    void getVersion().then(setVersion).catch(fail);
    void getSettings().then(setSettings).catch(fail);
    refresh();
    refreshCount();
    if ((window as Window & { __ARCHI_UPDATES__?: boolean }).__ARCHI_UPDATES__) check();
    const finder = listen("preferences-finder", () => {setFinderPage(n=>n+1);refresh();});
    const listener = listen("preferences-updates", check);
    return () => {
      void finder.then(dispose=>dispose());
      void listener.then((dispose) => dispose());
    };
  }, []);
  async function close() {
    if (!updates.installing) await getCurrentWindow().close().catch(fail);
  }
  useEffect(() => {
    const shortcut = (event: KeyboardEvent) => {
      if (layout.editing) return;
      if (event.key === "Escape" || ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "w")) {
        event.preventDefault();
        void close();
      }
    };
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, [layout.editing, updates.installing]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!settings || saving.current || updates.installing) return;
    saving.current = true;
    try {
      if (settings.notifications && !(await notificationPermission())) {
        setError("Allow Archi notifications in System Settings or disable completion notifications.");
        return;
      }
      await saveSettings(settings);
      writePreferences(draft);
      setSaved(draft);
      await close();
    } catch (e) {
      fail(e);
    } finally {
      saving.current = false;
    }
  }

  async function reset() {
    if (
      !(await confirm("Restore default settings, column choices and pane widths?", { title: "Restore Defaults" }))
    )
      return;
    const restored = await resetSettings();
    setSettings(restored);
    setSaved(defaults);
    setDraft(defaults);
    layout.reset();
    refreshCount();
    feedback("Defaults restored.");
  }
  async function clearHistory() {
    if (!(await confirm("Clear recent archive history?", { title: "Clear recent archives", kind: "warning" })))
      return;
    await clearRecentArchives();
    setCount(0);
    feedback("History cleared.");
  }
  async function clearLog() {
    if (!(await confirm("Delete local diagnostics?", { title: "Clear Log", kind: "warning" }))) return;
    await clearDiagnostics();
    feedback("Log cleared.");
  }
  async function exportLog() {
    const path = await save({
      title: "Export Diagnostics",
      defaultPath: "Archi Diagnostics.log",
      filters: [{ name: "Log", extensions: ["log"] }],
    });
    if (path) {
      await exportDiagnostics(path);
      feedback("Diagnostics exported.");
    }
  }
  async function chooseFolder() {
    const path = await open({ multiple: false, directory: true, title: "Default Extraction Folder" });
    if (path && settings) setSettings({ ...settings, customDestination: path });
  }
  if (!settings)
    return (
      <main className="modal-card standalone-settings">
        <p role={error ? "alert" : "status"}>{error || "Loading settings…"}</p>
        {error && <button onClick={() => void reset().catch(fail)}>Restore Defaults…</button>}
      </main>
    );
  return (
    <>
      <SettingsWindow
        settings={settings}
        setSettings={setSettings}
        prefs={draft}
        setPrefs={setDraft}
        version={version}
        integration={integration}
        recentCount={count}
        error={error}
        status={status}
        showUpdates={updatesPage} showFinder={finderPage}
        updates={updates}
        close={close}
        save={submit}
        chooseFolder={() => void chooseFolder().catch(fail)}
        refresh={refresh}
        clearHistory={() => void clearHistory().catch(fail)}
        reset={() => void reset().catch(fail)}
        exportLog={() => void exportLog().catch(fail)}
        clearLog={() => void clearLog().catch(fail)}
        columns={layout.customize}
      />
      {layout.dialog}
    </>
  );
}
