import { HelpLink } from "./HelpLink";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { archiveError, outputFiles, suggestOutput, type Creation } from "../api";
import type { ArchiveFormat, CompressionLevel, Settings } from "../types";
import { Modal } from "./Modal";

export function CreateDialog({ encryptNew=false, settings, inputs, setInputs, onClose, onCreate, running }: {
  settings: Settings;
  encryptNew?: boolean;
  inputs: string[];
  setInputs: React.Dispatch<React.SetStateAction<string[]>>;
  onClose: () => void;
  onCreate: (options: Creation) => Promise<string | null>;
  running: boolean;
}) {
  const [format, setFormat] = useState(settings.defaultFormat);
  const [compression, setCompression] = useState(compressionFor(format, settings));
  const [volumeSize, setVolumeSize] = useState<number>();
  const [encrypt, setEncrypt] = useState(encryptNew && supportsArchiveOptions(format));
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [visible, setVisible] = useState(false);
  const [chosen, setChosen] = useState("");
  const [suggestion, setSuggestion] = useState("");
  const [error, setError] = useState("");
  const [checking, setChecking] = useState(false);
  const mounted = useRef(false);
  const option = createFormats.find((item) => item.value === format)!;
  const output = chosen || suggestion;
  const advanced = supportsArchiveOptions(format);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => {
    let active = true;
    setSuggestion("");
    if (!chosen && inputs.length) {
      void suggestOutput(inputs, option.extension).then((value) => {
        if (active) setSuggestion(value);
      }).catch((caught) => { if (active) setError(archiveError(caught).message); });
    }
    return () => { active = false; };
  }, [inputs, chosen, option]);

  function clearSecrets() {
    setPassword(""); setConfirmation(""); setVisible(false);
  }
  function changeFormat(next: ArchiveFormat) {
    setFormat(next); setCompression(compressionFor(next, settings));
    setVolumeSize(undefined); setEncrypt(encryptNew && supportsArchiveOptions(next)); clearSecrets();
    setChosen(""); setSuggestion(""); setError("");
  }
  async function add(directory: boolean) {
    const files = await open({ directory, multiple: true, title: directory ? "Add Folders" : "Add Files" });
    if (files && mounted.current) {
      setError("");
      setInputs((current) => [...new Set([...current, ...files])]);
    }
  }
  async function choose() {
    const path = await save({ title: "Save Archive", defaultPath: output || "Archive." + option.extension,
      filters: [{ name: option.label, extensions: [option.extension.split(".").pop()!] }] });
    if (path) { setChosen(path); setError(""); }
  }
  function fail(message: string, id: string) {
    setError(message); document.getElementById(id)?.focus();
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (checking || running) return;
    if (!inputs.length) return fail("Add a file or folder first.", "create-add-files");
    if (isStreamFormat(format) && inputs.length !== 1) return fail("Choose one file or use a TAR format for several items.", "create-add-files");
    if (!output) return fail("Choose where to save the archive.", "create-output-choose");
    if (encrypt && !password) return fail("Enter a password or turn off encryption.", "create-password");
    if (encrypt && password !== confirmation) return fail("The passwords do not match.", "create-confirmation");
    setChecking(true); setError("");
    try {
      const approved = await outputFiles(output, !!volumeSize);
      if (!mounted.current) return;
      if (approved.length) {
        const names = approved.slice(0, 6).map((file) => file.path).join("\n");
        const more = approved.length > 6 ? "\n…and " + (approved.length - 6) + " more volumes" : "";
        if (!await confirm("Replace " + approved.length + " existing file(s)?\n\n" + names + more + "\n\nThis cannot be undone.", {
          title: "Replace existing archive files?", kind: "warning", okLabel: "Replace", cancelLabel: "Cancel",
        }) || !mounted.current) return;
      }
      clearSecrets();
      const failure = await onCreate({
        inputs, output, format, compression, volumeSize, approved, openResult: true,
        password: encrypt ? password : undefined, passwordConfirmation: encrypt ? confirmation : undefined,
      });
      if (failure) setError(failure);
    } catch (caught) {
      clearSecrets(); setError(archiveError(caught).message);
    } finally { setChecking(false); }
  }

  if (running) return null;
  return <Modal className="create-dialog" labelledBy="create-title" onClose={onClose}>
    <form className="modal-form" onSubmit={submit}>
      <h2 id="create-title">New Archive</h2>
      {error && <p className="inline-error" role="alert">{error}</p>}
      <div className="source-picker">
        <div><strong>Items</strong><span>{inputs.length ? inputs.length + " selected" : "Drop files and folders here"}</span></div>
        <div className="header-actions">
          <button id="create-add-files" type="button" onClick={() => void add(false)}>Add Files…</button>
          <button type="button" onClick={() => void add(true)}>Add Folder…</button>
        </div>
      </div>
      {inputs.length > 0 && <ul className="source-list">{inputs.map((path) =>
        <li key={path} title={path}><span>{path.split("/").pop()}</span>
          <button type="button" aria-label={"Remove " + path} onClick={() => setInputs((items) => items.filter((item) => item !== path))}>×</button>
        </li>)}</ul>}
      <label>Save as<div className="output-picker">
        <input readOnly title={output} value={output.split("/").pop()} placeholder="Choose a location" />
        <button id="create-output-choose" type="button" onClick={() => void choose()}>Choose…</button>
      </div></label>
      {output && <p className="save-folder" title={output}>{output.slice(0, output.lastIndexOf("/")) || "/"}</p>}
      <label>Format<select value={format} onChange={(e) => changeFormat(e.target.value as ArchiveFormat)}>
        {createFormats.map((item) => <option key={item.value} value={item.value}>{item.label}</option>)}
      </select></label>
      {isStreamFormat(format) && <p>For a folder or multiple items, choose a TAR format.</p>}
      {advanced && <label className="checkbox-label"><input type="checkbox" checked={encrypt}
        onChange={(e) => { clearSecrets(); setEncrypt(e.target.checked); }} />Encrypt archive</label>}
      {encrypt && <div className="form-grid">
        <label>Password<input id="create-password" autoComplete="new-password" type={visible ? "text" : "password"} value={password} onChange={(e) => setPassword(e.target.value)} /></label>
        <label>Confirm password<input id="create-confirmation" autoComplete="new-password" type={visible ? "text" : "password"} value={confirmation} onChange={(e) => setConfirmation(e.target.value)} /></label>
        <label className="checkbox-label"><input type="checkbox" checked={visible} onChange={(e) => setVisible(e.target.checked)} />Show passwords</label>
      </div>}
      {encrypt && format === "zip" && <p className="compatibility-note">Some older ZIP tools cannot open AES-256 encrypted archives.</p>}
      <HelpLink topic="create">Formats and passwords</HelpLink>
      <details className="create-advanced"><summary>Advanced options{volumeSize ? " · Split archive" : ""}</summary>
        <div className="form-grid">
          <label>Compression<select value={compression} onChange={(e) => setCompression(e.target.value as CompressionLevel)}>
            <option value="store">Store</option><option value="fast">Fast</option><option value="normal">Normal</option><option value="maximum">Maximum</option>
          </select></label>
          {advanced && <HelpLink topic="split">How to use split archives</HelpLink>}
          {advanced && <label>Split into volumes<select value={volumeSize ?? ""} onChange={(e) => setVolumeSize(Number(e.target.value) || undefined)}>
            <option value="">Single archive</option><option value={10 * 1024 ** 2}>10 MiB</option><option value={100 * 1024 ** 2}>100 MiB</option>
            <option value={1024 ** 3}>1 GiB</option><option value={4 * 1024 ** 3}>4 GiB</option>
          </select></label>}
        </div>
      </details>
      <div className="modal-actions">
        <button type="button" onClick={onClose}>Cancel</button>
        <button className="primary-button" type="submit" disabled={checking}>Create {option.label}</button>
      </div>
    </form>
  </Modal>;
}

export const createFormats: { value: ArchiveFormat; label: string; extension: string }[] = [
  { value: "zip", label: "ZIP", extension: "zip" },
  { value: "sevenZip", label: "7z", extension: "7z" },
  { value: "tarGzip", label: "TAR.GZ", extension: "tar.gz" },
  { value: "tarXz", label: "TAR.XZ", extension: "tar.xz" },
  { value: "tarZstd", label: "TAR.ZST", extension: "tar.zst" },
  { value: "gzip", label: "GZIP stream", extension: "gz" },
  { value: "xz", label: "XZ stream", extension: "xz" },
  { value: "zstd", label: "Zstandard stream", extension: "zst" },
];
export function compressionFor(format: ArchiveFormat, settings: Settings) {
  if (format === "zip") return settings.zipCompression;
  if (format === "sevenZip") return settings.sevenZipCompression;
  return settings.defaultCompression;
}
function supportsArchiveOptions(format: ArchiveFormat) { return format === "zip" || format === "sevenZip"; }
function isStreamFormat(format: ArchiveFormat) { return format === "gzip" || format === "xz" || format === "zstd"; }
