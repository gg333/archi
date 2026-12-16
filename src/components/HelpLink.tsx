import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

const remedies: Record<string, string> = {
  missing_volume: "split", volumes_exist: "split", damaged_archive: "split",
  wrong_password: "create", password_required: "create",
  archive_not_writable: "edit", unsupported_method: "formats",
  expansion_limit_exceeded: "limits", expansion_size_unknown: "limits",
  recovery_pending: "recovery", extraction_incomplete: "recovery", extraction_rolled_back: "recovery",
  destination_failed: "extract", invalid_destination: "extract", drive_missing: "extract",
  insufficient_space: "extract", staging_failed: "extract", preview_size_exceeded: "nested",
  finder_request_refused: "finder", finder_selection_incomplete: "finder",
};

export function helpTopic(code: string) {
  return remedies[code] ?? (code.startsWith("update_") ? "install" : "troubleshooting");
}

export function HelpLink({topic, children, onChoose}: {topic: string; children: string; onChoose?: () => void}) {
  const [failed, setFailed] = useState(false);
  return <>
    <button role={onChoose ? "menuitem" : undefined} className="help-link" type="button" onClick={() => {
      setFailed(false);
      onChoose?.();
      void invoke("open_help", {topic}).catch(() => setFailed(true));
    }}>{children}</button>
    {failed && <span role="alert">Could not open Help. Try Help → Archi Help.</span>}
  </>;
}
