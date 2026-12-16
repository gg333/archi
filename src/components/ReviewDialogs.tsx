import { useState } from "react";
import type { Decisions, FileConflict, ArchiveDocument } from "../types";
import { Modal } from "./Modal";

type Answer = Decisions[string]["policy"];
export function ConflictReview({
  items,
  destination,
  resolve,
  cancel,
}: {
  items: FileConflict[];
  destination: string;
  resolve: (choices: Decisions) => void;
  cancel: () => void;
}) {
  const [answers, setAnswers] = useState<Decisions>({});
  const [all, setAll] = useState(false);
  const [index, setIndex] = useState(0);
  const current = items[index];
  function choose(policy: Answer) {
    const next = {
      ...answers,
      ...Object.fromEntries(
        (all ? items.slice(index) : [current]).map((item) => [item.path, { policy, version: item.version }]),
      ),
    };
    if (all || index === items.length - 1) resolve(next);
    else {
      setAnswers(next);
      setIndex(index + 1);
    }
  }
  function info(label: string, size: number, date: number | null) {
    return (
      <div>
        <strong>{label}</strong>
        <p>{size.toLocaleString()} bytes</p>
        <p>{date == null ? "Date unavailable" : new Date(date).toLocaleString()}</p>
      </div>
    );
  }
  return (
    <Modal labelledBy="conflict-title" className="conflict-review" onClose={cancel}>
      <h2 id="conflict-title">Review existing items</h2>
      <p>Destination · {destination}</p>
      <section aria-live="polite" aria-atomic="true">
        <p>
          Item {index + 1} of {items.length}
        </p>
        <h3>{current.path}</h3>
        <div className="compare">
          {info("On disk", current.existingSize, current.existingModified)}
          {info("In archive", current.incomingSize, current.incomingModified)}
        </div>
        {!current.replaceable && <p>Folders and links cannot be replaced. Keep both or skip this item.</p>}
      </section>
      {index + 1 < items.length && (
        <label className="checkbox-label">
          <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} />
          Apply to all remaining items
        </label>
      )}
      <footer className="review-buttons">
        <button onClick={cancel}>Cancel</button>
        {index > 0 && (
          <button
            onClick={() => {
              setAll(false);
              setIndex(index - 1);
            }}
          >
            Back
          </button>
        )}
        <button
          className="danger-button"
          disabled={!current.replaceable || (all && items.slice(index).some((item) => !item.replaceable))}
          onClick={() => choose("replace")}
        >
          Replace
        </button>
        <button onClick={() => choose("skip")}>Skip</button>
        <button className="primary-button" onClick={() => choose("keepBoth")}>
          Keep Both
        </button>
      </footer>
    </Modal>
  );
}

export function ChecksumDialog({
  archive,
  values,
  close,
}: {
  archive: ArchiveDocument;
  values: [string, string];
  close: () => void;
}) {
  const [input, setInput] = useState("");
  const [copied, setCopied] = useState("");
  const hash = input.trim().split(/\s+/)[0].toLowerCase();
  const valid = /^(?:[\da-f]{64}|[\da-f]{128})$/.test(hash);
  return (
    <Modal labelledBy="hash-title" className="hash-dialog" onClose={close}>
      <h2 id="hash-title">Checksums</h2>
      <p>
        {archive.name}
        {archive.volumeCount > 1 ? " · First volume only" : ""}
      </p>
      {values.map((value, i) => (
        <div key={value}>
          <strong>{i ? "SHA-512" : "SHA-256"}</strong>
          <button
            onClick={() =>
              void navigator.clipboard.writeText(value).then(
                () => setCopied(value),
                () => setCopied("error"),
              )
            }
          >
            {copied === value ? "Copied" : "Copy"}
          </button>
          <code>{value}</code>
        </div>
      ))}
      {copied === "error" && <p role="alert">Select the checksum and press ⌘C to copy it.</p>}
      <label>
        Verify against a trusted checksum
        <input
          placeholder="Paste SHA-256 or SHA-512"
          spellCheck={false}
          value={input}
          onChange={(e) => setInput(e.target.value)}
        />
      </label>
      <p role="status">
        {!hash
          ? ""
          : !valid
            ? "Enter 64 or 128 hexadecimal digits."
            : values.includes(hash)
              ? "Checksum matches."
              : "Checksum does not match."}
      </p>
      <footer className="review-buttons">
        <button onClick={close}>Done</button>
      </footer>
    </Modal>
  );
}

export function TransferDialog({
  targets,
  count,
  folder,
  copy,
  close,
  initial,
}: {
  targets: ArchiveDocument[];
  count: number;
  folder: (path: string) => string;
  copy: (target: ArchiveDocument) => void;
  close: () => void;
  initial?: string;
}) {
  const [path, select] = useState(initial ?? targets[0]?.path);
  const target = targets.find((tab) => tab.path === path);
  return (
    <Modal labelledBy="transfer-title" onClose={close}>
      <h2 id="transfer-title">Copy to another tab</h2>
      <p>
        Copy {count} selected {count === 1 ? "item" : "items"} using temporary local copies. The original archive
        stays unchanged.
      </p>
      <label>
        Destination archive
        <select value={path} onChange={(e) => select(e.target.value)}>
          {targets.map((tab) => (
            <option key={tab.path} value={tab.path}>
              {tab.name} — {tab.path}
            </option>
          ))}
        </select>
      </label>
      <p>Folder · {folder(path) || "Archive root"}</p>
      <footer className="review-buttons">
        <button onClick={close}>Cancel</button>
        <button className="primary-button" disabled={!target} onClick={() => target && copy(target)}>
          Copy Items
        </button>
      </footer>
    </Modal>
  );
}

export function KeyboardHelp({ close }: { close: () => void }) {
  return (
    <Modal labelledBy="shortcuts-title" onClose={close}>
      <h2 id="shortcuts-title">Keyboard shortcuts</h2>
      <div className="shortcuts">
        {Object.entries({
          "Open archive": "⌘O",
          "New archive": "⌘N",
          "Extract selection or archive": "⌘E",
          "Test integrity": "⇧⌘T",
          Checksums: "⇧⌘K",
          "Quick Look": "Space",
          Search: "⌘F",
          "Toggle inspector": "⌥⌘I",
          "Toggle sidebar": "⌃⌘S",
          "Next or previous tab": "⌃Tab / ⇧⌃Tab",
          "Close tab": "⌘W",
          Settings: "⌘,",
          "Archi Help": "⌘?",
          "Keyboard shortcuts": "⌘/",
        }).map(([title, key]) => (
          <div key={title}>
            {title}
            <kbd>{key}</kbd>
          </div>
        ))}
      </div>
      <footer className="review-buttons">
        <button onClick={close}>Done</button>
      </footer>
    </Modal>
  );
}
