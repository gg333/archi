import { HelpLink } from "./HelpLink";
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createFormats } from "./CreateDialog";
import type { Settings, ShellIntegrationStatus } from "../types";
import { confirm } from "@tauri-apps/plugin-dialog";
import { cancelJob, jobStatus, useForType, archiveError, checkUpdate, installUpdate } from "../api";

export const defaults = {
  startup: "welcome",
  conflict: "ask",
  enclose: false,
  encrypt: false,
  autoUpdates: false,
  density: "regular",
  theme: "system",
  sidebar: true,
  inspector: false,
  left: 212,
  right: 230,
} as {
  startup: "welcome" | "recent" | "choose";
  conflict: "ask" | "skip" | "keepBoth";
  enclose: boolean;
  encrypt: boolean;
  autoUpdates: boolean;
  density: "regular" | "compact" | "roomy";
  theme: "system" | "light" | "dark";
  sidebar: boolean;
  inspector: boolean;
  left: number;
  right: number;
};
export type Preferences = typeof defaults;
const storageKey = "archi.preferences.1";
export function readPreferences(): Preferences {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    const result = { ...defaults };
    for (const key of Object.keys(result) as (keyof Preferences)[]) {
      if (typeof result[key] === "boolean" && typeof saved[key] === "boolean")
        Object.assign(result, { [key]: saved[key] });
    }
    for (const key of ["left", "right"] as const)
      if (Number.isInteger(saved[key])) result[key] = clamp(saved[key]);
    if (["recent", "choose"].includes(saved.startup)) result.startup = saved.startup;
    if (["skip", "keepBoth"].includes(saved.conflict)) result.conflict = saved.conflict;
    if (["compact", "roomy"].includes(saved.density)) result.density = saved.density;
    if (["dark", "light"].includes(saved.theme)) result.theme = saved.theme;
    return result;
  } catch {
    return { ...defaults };
  }
}

export function writePreferences(prefs: Preferences) {
  localStorage.setItem(storageKey, JSON.stringify(prefs));
}
export function usePreferences() {
  const [prefs, setPrefs] = useState(readPreferences);
  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => {
      document.documentElement.dataset.theme =
        prefs.theme === "system" ? (media?.matches ? "dark" : "light") : prefs.theme;
    };
    apply();
    media?.addEventListener("change", apply);
    document.documentElement.dataset.density = prefs.density;
    try {
      localStorage.setItem(storageKey, JSON.stringify(prefs));
    } catch {
      /* session only */
    }
    return () => {
      media?.removeEventListener("change", apply);
    };
  }, [prefs]);
  return [prefs, setPrefs] as const;
}
function clamp(value: number) {
  return Math.max(160, Math.min(340, value));
}
export function Divider({
  side,
  width,
  resize,
}: {
  side: "left" | "right";
  width: number;
  resize: (value: number) => void;
}) {
  const origin = useRef({ x: 0, width });
  const direction = side === "left" ? 1 : -1;
  return (
    <div
      className={"pane-divider " + side}
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={side === "left" ? "Sidebar width" : "Inspector width"}
      aria-valuemin={160}
      aria-valuemax={340}
      aria-valuenow={width}
      aria-valuetext={width + " pixels"}
      title="Drag or use arrow keys to resize. Double-click or press Enter to reset."
      onDoubleClick={() => resize(defaults[side])}
      onPointerDown={(event) => {
        origin.current = { x: event.clientX, width };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        if (event.currentTarget.hasPointerCapture(event.pointerId))
          resize(clamp(origin.current.width + direction * (event.clientX - origin.current.x)));
      }}
      onKeyDown={(event) => {
        if (["Home","End","Enter"].includes(event.key)) {
          event.preventDefault();
          resize(event.key==="Home" ? 160 : event.key==="End" ? 340 : defaults[side]);
        } else if (["ArrowLeft", "ArrowRight"].includes(event.key)) {
          event.preventDefault();
          resize(clamp(width + direction * (event.key === "ArrowLeft" ? -10 : 10)));
        }
      }}
    />
  );
}

const sections = [
  "General",
  "Extraction",
  "Compression",
  "Finder",
  "Appearance",
  "Privacy & Security",
  "Updates",
  "Advanced",
] as const;
const levels = { store: "Store", fast: "Fast", normal: "Normal", maximum: "Maximum" };
function choice<T extends string>(
  label: string,
  value: T,
  options: Partial<Record<T, string>>,
  change: (value: T) => void,
) {
  return (
    <label>
      {label}
      <select value={value} onChange={(e) => change(e.target.value as T)}>
        {Object.entries(options).map(([id, name]) => (
          <option key={id} value={id}>
            {String(name)}
          </option>
        ))}
      </select>
    </label>
  );
}
function toggle(label: string, checked: boolean, change: (v: boolean) => void) {
  return (
    <label className="checkbox-label">
      <input type="checkbox" checked={checked} onChange={(e) => change(e.target.checked)} />
      {label}
    </label>
  );
}

export function useUpdates(auto: boolean, idle: boolean) {
  const [available, setAvailable] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [checking, setChecking] = useState(false);
  const [download, setDownload] = useState<number | null>(null);
  const [installing, setInstalling] = useState(false);
  useEffect(()=>{
    if (!installing) return;
    let live=true;
    const timer=setInterval(()=>{
      void jobStatus().then(job=>{
        if (!live || job?.operation!=="update") return;
        setDownload(job.cancellable ? job.id : null);
        if (job.phase==="cancelling") setNotice("Stopping before installation. Waiting for the download to finish…");
        else if (job.phase==="finishing") setNotice("Installing the verified update. Archi will restart…");
        else if (job.totalBytes>0) setNotice(job.percent>=99 ? "Finishing download and verifying the signature…" : "Downloading update · "+job.percent+"%");
      }).catch(()=>{ /* installation reports errors separately */ });
    },500);
    return ()=>{live=false;clearInterval(timer);};
  },[installing]);
  const active = useRef(false);
  const checked = useRef(0);
  async function check() {
    if (active.current) return;
    active.current = true;
    checked.current = Date.now();
    setChecking(true);
    setNotice("Checking GitHub for updates…");
    try {
      const version = await checkUpdate();
      setAvailable(version);
      setNotice(version ? "Archi " + version + " is available." : "Archi is up to date.");
      try {
        localStorage.setItem("archi.lastCheck", String(Date.now()));
      } catch {
        /* session only */
      }
    } catch (e) {
      setAvailable(null);
      setNotice(archiveError(e).message);
    } finally {
      active.current = false;
      setChecking(false);
    }
  }
  useEffect(() => {
    if (!auto || !idle) return;
    const due = () => {
      let last = checked.current;
      try {
        last = Math.max(last, Number(localStorage.getItem("archi.lastCheck")) || 0);
      } catch {
        /* session only */
      }
      if (last > Date.now() || Date.now() - last >= 86400000) void check();
    };
    due();
    const timer = setInterval(due, 3600000);
    return () => clearInterval(timer);
  }, [auto, idle]);
  async function install() {
    if (!available || active.current) return;
    active.current = true;
    if (!await confirm("Archi will close all tabs and restart. Save any changes to Settings first.", {title:"Install Archi " + available + "?", okLabel:"Install and Restart"}).catch(()=>false)) {
      active.current = false;
      return;
    }
    setInstalling(true);
    setNotice("Downloading and verifying the signed update…");
    try {
      await installUpdate(available);
    } catch (e) {
      setNotice(archiveError(e).message);
      setDownload(null);
      setAvailable(null);
      setInstalling(false);
      active.current = false;
    }
  }
  async function stop() {
    if (download === null) return;
    try {
      if (await cancelJob(download)) setNotice("Stopping before installation…");
    } catch (e) { setNotice(archiveError(e).message); }
  }
  return { check, install, available, notice, checking, installing, stop, download };
}

interface Props {
  settings: Settings;
  prefs: Preferences;
  setSettings: (s: Settings) => void;
  setPrefs: (p: Preferences) => void;
  integration: ShellIntegrationStatus | null;
  error: string | null;
  status: string;
  version: string | null;
  recentCount: number;
  updates: ReturnType<typeof useUpdates>;
  showUpdates: number;
  showFinder: number;
  close: () => void;
  save: (event: FormEvent) => void;
  chooseFolder: () => void;
  refresh: () => void;
  clearHistory: () => void;
  reset: () => void;
  exportLog: () => void;
  clearLog: () => void;
  columns: () => void;
}
export function SettingsWindow(props: Props) {
  const { settings: s, prefs: p, updates: u, integration } = props;
  const [section, setSection] = useState<(typeof sections)[number]>(props.showUpdates ? "Updates" : "General");
  useEffect(() => {
    if (props.showUpdates) setSection("Updates");
  }, [props.showUpdates]);
  useEffect(() => {
    if (props.showFinder) setSection("Finder");
  }, [props.showFinder]);
  const change = (values: Partial<Settings>) => props.setSettings({ ...s, ...values });
  const prefer = (values: Partial<Preferences>) => props.setPrefs({ ...p, ...values });
  const button = (text: string, run: () => void, disabled = false) => (
    <button type="button" disabled={disabled} onClick={run}>
      {text}
    </button>
  );
  const limit = (label: string, key: "maxExpandedBytes" | "maxPreviewBytes", sizes: number[]) => (
    <label>
      {label}
      <select value={s[key]} onChange={(e) => change({ [key]: Number(e.target.value) })}>
        {[...new Set([...sizes, s[key] / 1048576])].map((n) => (
          <option key={n} value={n * 1048576}>
            {n >= 1024 ? n / 1024 + " GiB" : n + " MiB"}
          </option>
        ))}
      </select>
    </label>
  );
  const pages: Record<typeof section, ReactNode> = {
    General: (
      <>
        {choice(
          "At startup",
          p.startup,
          { welcome: "Show welcome screen", recent: "Reopen last archive", choose: "Choose an archive…" },
          (startup) => prefer({ startup }),
        )}
        {toggle("Remember recent archives", s.historyEnabled, (historyEnabled) => change({ historyEnabled }))}
        {!s.historyEnabled && p.startup === "recent" && (
          <p>Archi shows the welcome screen while history is off.</p>
        )}
        {toggle("Notify me when operations finish", s.notifications, (notifications) => change({ notifications }))}
        <p>Open Settings with ⌘, and view keyboard shortcuts with ⌘/.</p>
      </>
    ),
    Extraction: (
      <>
        {choice(
          "Extract to",
          s.extractionDestination,
          { ask: "Ask every time", sibling: "Folder beside archive", custom: "Custom folder" },
          (extractionDestination) => change({ extractionDestination }),
        )}
        {s.extractionDestination === "custom" && (
          <div>
            {button("Choose Folder…", props.chooseFolder)}
            <p>{s.customDestination || "Choose a destination before saving."}</p>
          </div>
        )}
        {choice(
          "When files already exist",
          p.conflict,
          { ask: "Compare files", keepBoth: "Keep both", skip: "Skip existing" },
          (conflict) => prefer({ conflict }),
        )}
        {toggle("Enclose loose files in a folder at the chosen destination", p.enclose, (enclose) =>
          prefer({ enclose }),
        )}
        {toggle("Reveal extracted files in Finder", s.revealOnCompletion, (revealOnCompletion) =>
          change({ revealOnCompletion }),
        )}
        {toggle("Close after a successful Finder extraction", s.closeAfterExtract, (closeAfterExtract) =>
          change({ closeAfterExtract }),
        )}
        <p>Finder and batch extraction keep both copies and group loose files automatically.</p>
      </>
    ),
    Compression: (
      <>
        {choice(
          "Default format",
          s.defaultFormat,
          Object.fromEntries(createFormats.map((f) => [f.value, f.label])),
          (defaultFormat) => change({ defaultFormat }),
        )}
        {choice("ZIP compression", s.zipCompression, levels, (zipCompression) => change({ zipCompression }))}
        {choice("7z compression", s.sevenZipCompression, levels, (sevenZipCompression) =>
          change({ sevenZipCompression }),
        )}
        {choice("Other formats", s.defaultCompression, levels, (defaultCompression) =>
          change({ defaultCompression }),
        )}
        {toggle("Start new ZIP and 7z archives with encryption enabled", p.encrypt, (encrypt) =>
          prefer({ encrypt }),
        )}
        <p>
          Archi asks for a new password when creating an encrypted archive. Quick ZIP from Finder uses the creation
          dialog when this is on.
        </p>
      </>
    ),
    Finder: (
      <>
        {choice(
          "When opening archives",
          s.finderOpen,
          { browse: "Browse contents", extract: "Extract automatically", ask: "Ask each time" },
          (finderOpen) => change({ finderOpen }),
        )}
        <strong>Finder Services</strong>
        <p>
          {!integration
            ? "Checking integration…"
            : integration.available && integration.providerRegistered && integration.serviceActions>0
              ? integration.serviceActions +
                " services configured. Archi declares " +
                integration.documentExtensions +
                " archive extensions."
              : "Services are unavailable. Check that Archi is in Applications."}
        </p>
        <p>Enable actions in System Settings → Keyboard → Keyboard Shortcuts → Services.</p>
        <Associations integration={integration} refresh={props.refresh} />
      </>
    ),
    Appearance: (
      <>
        {choice("Appearance", p.theme, { system: "Match macOS", light: "Light", dark: "Dark" }, (theme) =>
          prefer({ theme }),
        )}
        {choice(
          "Table spacing",
          p.density,
          { compact: "Compact", regular: "Regular", roomy: "Spacious" },
          (density) => prefer({ density }),
        )}
        {toggle("Show folder sidebar", p.sidebar, (sidebar) => prefer({ sidebar }))}
        {toggle("Show inspector", p.inspector, (inspector) => prefer({ inspector }))}
        {toggle("Show hidden entries", s.showHiddenEntries, (showHiddenEntries) => change({ showHiddenEntries }))}
        <div>
          {button("Customize Columns…", props.columns)}{" "}
          {button("Reset Widths", () => prefer({ left: defaults.left, right: defaults.right }))}
        </div>
        <p>Drag a divider or focus it and use the arrow keys. Archi remembers your layout.</p>
      </>
    ),
    "Privacy & Security": (
      <>
        {toggle("Keep recent archive history", s.historyEnabled, (historyEnabled) => change({ historyEnabled }))}
        <div>{button("Clear History (" + props.recentCount + ")…", props.clearHistory, !props.recentCount)}</div>
        <HelpLink topic="limits">How extraction limits protect your Mac</HelpLink>
        {limit("Warn before extracting more than", "maxExpandedBytes", [1024, 10240, 102400, 1048576])}
        {limit("Preview and nested archive limit", "maxPreviewBytes", [10, 100, 500, 1024])}
        <p>
          Temporary copies stay on this Mac. Passwords are never stored in preferences. Close an archive to forget
          its password.
        </p>
      </>
    ),
    Updates: (
      <>
        <strong>Archi {props.version}</strong>
        {toggle("Automatically check for updates daily", p.autoUpdates, (autoUpdates) => prefer({ autoUpdates }))}
        <p>
          Checks contact GitHub. Archive contents and paths stay local. Installing a verified update restarts Archi
          and closes all tabs.
        </p>
        <div>
          {button("Check for Updates", u.check, u.checking || u.installing)}{" "}
          {u.available && button("Install " + u.available + " and Restart", u.install, u.checking || u.installing)}
        </div>
        {u.installing && u.download != null && button("Cancel Update", u.stop)}
        <p role="status">{u.notice}</p>
        <HelpLink topic="install">Update or reinstall Archi</HelpLink>
      </>
    ),
    Advanced: (
      <>
        <strong>Local diagnostics</strong>
        <p>Export a log for troubleshooting or delete previous records.</p>
        <div>
          {button("Export Log…", props.exportLog)} {button("Clear Log…", props.clearLog)}
        </div>
        <strong>Troubleshooting</strong>
        <p>If Finder actions are missing, check the Finder section and relaunch Archi from Applications.</p>
        <div>{button("Restore Defaults…", props.reset)}</div>
      </>
    ),
  };
  return (
    <main className="modal-card settings-dialog standalone-settings" aria-labelledby="settings-title">
      <form className="preferences" onSubmit={props.save}>
        <nav aria-label="Settings sections">
          {sections.map((name, index) => (
            <button
              type="button"
              key={name}
              disabled={u.installing}
              aria-current={name === section ? "page" : undefined}
              onClick={() => setSection(name)}
              onKeyDown={(event) => {
                if (!["ArrowDown", "ArrowUp"].includes(event.key)) return;
                event.preventDefault();
                const next = (index + (event.key === "ArrowDown" ? 1 : -1) + sections.length) % sections.length;
                setSection(sections[next]);
                event.currentTarget.parentElement?.querySelectorAll("button")[next]?.focus();
              }}
            >
              {name}
            </button>
          ))}
        </nav>
        <div className="preferences-pane">
          <h2 id="settings-title">
            Settings <span> / {section}</span>
          </h2>
          <section key={section} aria-label={section + " settings"}>{pages[section]}</section>
          {props.error ? <p role="alert">{props.error}</p> : props.status && <p role="status">{props.status}</p>}
          <footer>
            <button type="button" disabled={u.installing} onClick={props.close}>
              Cancel
            </button>
            <button type="submit" disabled={u.installing} className="primary-button">
              Save
            </button>
          </footer>
        </div>
      </form>
    </main>
  );
}

function Associations({integration, refresh}: Pick<Props, "integration" | "refresh">) {
  const [working, setWorking] = useState("");
  const [notice, setNotice] = useState("");
  const rows = Object.entries(integration?.handlers ?? {});
  async function choose(ext: string, previous: string) {
    setWorking(ext);
    setNotice("");
    try {
      if (!await confirm("Currently opened by " + previous + ". This changes the default in macOS immediately, including other extensions of the same file type.", {
        title: "Use Archi for ." + ext + " files?", okLabel: "Use Archi",
      })) return;
      await useForType(ext);
      setNotice("Confirmed. Archi is the default for ." + ext + " files.");
    } catch (error) {
      setNotice(archiveError(error).message);
    } finally {
      refresh();
      setWorking("");
    }
  }
  return <>
    <div className="association-heading"><strong>Default applications</strong>
      <button type="button" disabled={!!working} onClick={refresh}>Refresh Status</button></div>
    {rows.some(([,app]) => app.otherCopy) && <p role="alert">Finder points to another copy of Archi. Keep one copy in Applications and select it below.</p>}
    <p>These defaults apply immediately to all files of a type. Finder’s Always Open With overrides the default for just one file. To change the type in Finder, use Get Info → Open with → Change All.</p>
    <HelpLink topic="finder">ZIP still opens in Archive Utility?</HelpLink>
    {notice && <p role="status">{notice}</p>}
    {rows.length > 0 && <table className="associations" aria-label="Default applications">
      <thead><tr><th>Format</th><th>Opens with</th><th>Action</th></tr></thead>
      <tbody>{rows.map(([ext,app]) => <tr key={ext}>
        <th scope="row">.{ext}</th><td>{app.otherCopy ? "Archi (other copy)" : app.name}</td>
        <td>{app.current ? "Default" : app.canChange ?
          <button type="button" disabled={!!working} aria-label={"Use Archi for ." + ext}
            onClick={()=>void choose(ext,app.name)}>{working===ext ? "Waiting…" : "Use Archi…"}</button> : "Use Finder"}</td>
      </tr>)}</tbody>
    </table>}
  </>;
}
