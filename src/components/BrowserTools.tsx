import { useEffect, useState } from "react";
import type { SearchFilters } from "../api";
import type { ArchiveDocument, ArchiveEntry, SortKey } from "../types";
import { Modal } from "./Modal";

const titles = { name: "Name", type: "Kind", size: "Size", modified: "Modified", packedSize: "Compressed", ratio: "Ratio", encrypted: "Encrypted", method: "Method", crc: "CRC" };
export type Column = keyof typeof titles;
const keys = Object.keys(titles) as Column[];
const defaults = { name: 196, type: 86, size: 94, modified: 178, packedSize: 114, ratio: 76, encrypted: 102, method: 112, crc: 102 };
const standard = { order: keys, visible: keys.slice(0, 4), widths: defaults };
const storageKey = "archi.columns.v1";

function readColumns() {
  try {
    const value: typeof standard = JSON.parse(localStorage.getItem(storageKey) ?? "null");
    if (value && value.order.length === keys.length && keys.every(k => value.order.includes(k)
      && Number.isFinite(value.widths[k]) && value.widths[k] >= 68 && value.widths[k] <= 900)
      && Array.isArray(value.visible) && value.visible.includes("name")) return value;
  } catch { /* A private or damaged preference store should not prevent launch. */ }
  return standard;
}

export function useColumns(sort: SortKey, descending: boolean, onSort: (key: SortKey) => void) {
  const [config, set] = useState(readColumns);
  const [editing, edit] = useState(false);
  const { order, widths, visible } = config;
  const columns = order.filter(key => visible.includes(key));
  useEffect(() => {
    try { localStorage.setItem(storageKey, JSON.stringify(config)); } catch { /* Session only */ }
  }, [config]);
  function move(index: number, delta: number) {
    const reordered = [...order];
    reordered.splice(index + delta, 0, ...reordered.splice(index, 1));
    set({ ...config, order: reordered });
  }
  function toggle(key: Column) {
    if (sort === key) onSort("name");
    set({ ...config, visible: visible.includes(key) ? visible.filter(k => k !== key) : [...visible, key] });
  }
  const dialog = editing && <Modal className="column-dialog" labelledBy="column-title" onClose={() => edit(false)}>
    <h2 id="column-title">Columns</h2>
    {order.map((key, i) => <div className="column-choice" key={key}>
      <label><input type="checkbox" disabled={key === "name"} checked={visible.includes(key)} onChange={() => toggle(key)} /> {titles[key]}</label>
      <button disabled={!i} aria-label={"Move " + titles[key] + " left"} onClick={() => move(i, -1)}>←</button>
      <button disabled={i === order.length - 1} aria-label={"Move " + titles[key] + " right"} onClick={() => move(i, 1)}>→</button>
    </div>)}
    <div className="column-choice"><button onClick={() => { set(standard); if (!standard.visible.includes(sort)) onSort("name"); }}>Restore Defaults</button>
    <button className="primary-button" onClick={() => edit(false)}>Done</button></div>
  </Modal>;
  const header = <thead onContextMenu={event => { event.preventDefault(); edit(true); }}><tr>
    {columns.map(key => {
      const sortable = key !== "method" && key !== "encrypted" && key !== "crc";
      return <th key={key} aria-label={titles[key]} style={{width: widths[key]}} aria-sort={key === sort ? descending ? "descending" : "ascending" : undefined}>
        {sortable ? <button className="sort-button" onClick={() => onSort(key)}>{titles[key]}{key === sort && (descending ? " ↓" : " ↑")}</button> : titles[key]}
        <span className="resize-column" role="separator" aria-label={titles[key]+" column width"} aria-orientation="vertical"
          aria-valuenow={widths[key]} aria-valuemin={68} aria-valuemax={900} tabIndex={0}
          onKeyDown={event=>{
            if(event.key!=="ArrowRight"&&event.key!=="ArrowLeft")return;
            event.preventDefault();
            const width=Math.max(68,Math.min(900,widths[key]+(event.key==="ArrowRight"?12:-12)));
            set({...config,widths:{...widths,[key]:width}});
          }} title="Drag to resize. Double-click to reset." onDoubleClick={() => set({...config, widths:{...widths,[key]:defaults[key]}})}
          onPointerDown={event => {
            if (event.button !== 0) return;
            const handle = event.currentTarget;
            const start = event.clientX;
            handle.setPointerCapture(event.pointerId);
            handle.onpointermove = e => {
              const width = Math.max(68, Math.min(900, widths[key] + e.clientX - start));
              set({...config, widths:{...widths,[key]:width}});
            };
            handle.onlostpointercapture = () => { handle.onpointermove = null; };
          }} />
      </th>;
    })}
  </tr></thead>;
  return { reload:()=>set(readColumns()), reset:()=>set(standard), columns, header, dialog, editing, customize: () => edit(true), width: columns.reduce((n,k) => n + widths[k], 0) };
}

export function SearchPanel({ filters, change }: { filters: SearchFilters; change: (next: SearchFilters) => void }) {
  function patch(next: SearchFilters) { change({ ...filters, ...next }); }
  return <div className="advanced-search">
    <select aria-label="Search scope" value={filters.currentFolder ? "folder" : "all"} onChange={e => patch({ currentFolder: e.target.value === "folder" })}>
      <option value="all">Entire archive</option><option value="folder">Current folder</option>
    </select>
    <input aria-label="Extension" placeholder="Extension" value={filters.extension ?? ""} onChange={e => patch({ extension: e.target.value })} />
    {(["minBytes","maxBytes"] as const).map(key => <input key={key} type="number" min="0" step="any" placeholder={key === "minBytes" ? "Min KB" : "Max KB"}
      aria-label={key === "minBytes" ? "Minimum KB" : "Maximum KB"} value={filters[key] === undefined ? "" : filters[key] / 1000}
      onChange={e => patch({ [key]: e.target.value ? Math.min(Number.MAX_SAFE_INTEGER, Math.max(0, Math.round(Number(e.target.value) * 1000))) : undefined })} />)}
    <label>From <input type="date" value={filters.from ?? ""} onChange={e => patch({ from: e.target.value || undefined })} /></label>
    <label>To <input type="date" value={filters.through ?? ""} onChange={e => patch({ through: e.target.value || undefined })} /></label>
    <button onClick={() => change({})}>Reset</button>
  </div>;
}

export function Inspector({ archive, entry, test, preview, bytes, count, disabled }: {
  archive: ArchiveDocument; entry: ArchiveEntry | null; test?: string; preview: () => void;
  bytes: (n: number) => string; count: number; disabled: boolean;
}) {
  const packed = archive.archiveBytes;
  const details = entry ? {
    Path: entry.path, Kind: entry.isDirectory ? "Folder" : "File",
    Size: entry.size == null ? "—" : bytes(entry.size),
    Compressed: entry.packedSize == null ? "—" : bytes(entry.packedSize),
    Modified: entry.modified ?? "—", Method: entry.method ?? "—", CRC: entry.crc ?? "—",
    Encrypted: entry.encrypted ? "Yes" : "No",
  } : {
    Format: archive.name.match(/(?:tar\.)?[^.]+$/i)?.[0].toUpperCase() ?? "—",
    Files: archive.entryCount - archive.folderCount, Folders: archive.folderCount,
    Expanded: bytes(archive.totalBytes), Packed: packed == null ? "—" : bytes(packed),
    ...(packed!=null&&packed>archive.totalBytes
      ? {"Archive overhead":bytes(packed-archive.totalBytes)}
      : {Savings:packed==null||!archive.totalBytes?"—":((1-packed/archive.totalBytes)*100).toFixed(1)+"%"}),
    Encrypted: archive.encrypted ? "Yes" : "No", Volumes: archive.volumeCount,
    "Integrity test": test ?? "Not tested this session", Location: archive.nested?"Temporary read-only copy":archive.path,
  };
  return <aside className="inspector" aria-label="Inspector">
    <strong>{entry ? "Selection" : count > 1 ? count + " selected" : archive.name}</strong>
    {Object.entries(details).map(([name,value]) => <div key={name}><small>{name}</small>{value}</div>)}
    {entry && !entry.isDirectory && (!entry.isLink || entry.hardLink) && <button disabled={disabled} onClick={preview}>Quick Look</button>}
  </aside>;
}
