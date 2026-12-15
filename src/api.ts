import { invoke } from "@tauri-apps/api/core";
import type {
  ArchiveDocument,
  ArchiveError,
  ArchiveFolder,
  ArchiveFormat,
  CompressionLevel,
  ConflictPolicy,
  EntryPage,
  ExtractResult,
  JobSnapshot,
  Settings,
  ShellIntegrationStatus,
  ShellRequest,
  SortKey,
  TestResult,
} from "./types";

export function openArchive(path: string, password?: string): Promise<ArchiveDocument> {
  return invoke("open_archive", { path, password });
}

export function extractArchive(
  path: string,
  destination: string,
  conflictPolicy: ConflictPolicy,
  entries?: string[],
  password?: string,
  maxExpandedBytes = 10 * 1024 ** 3,
  allowUnbounded = false,
  enclose = false,
): Promise<ExtractResult> {
  return invoke("start_extract", {
    path,
    destination,
    conflictPolicy,
    entries,
    password,
    maxExpandedBytes,
    allowUnbounded,
    enclose,
  });
}

export function openArchiveEntry(
  path: string,
  entry: string,
  quickLook: boolean,
  password?: string,
): Promise<void> {
  return invoke("open_archive_entry", { path, entry, quickLook, password });
}

export function prepareArchiveEntry(path: string, entry: string, password?: string): Promise<string> {
  return invoke("prepare_archive_entry", { path, entry, password });
}

export interface OutputFile { path: string; version: string }

export interface Creation {
  inputs: string[];
  output: string;
  format: ArchiveFormat;
  compression: CompressionLevel;
  password?: string;
  passwordConfirmation?: string;
  volumeSize?: number;
  approved: OutputFile[];
  openResult: boolean;
}

export function outputFiles(output: string, split: boolean): Promise<OutputFile[]> {
  return invoke("output_files", { output, split });
}

export function suggestOutput(inputs: string[], extension: string): Promise<string> {
  return invoke("suggest_output", { inputs, extension });
}

export function createArchive(options: Creation): Promise<ArchiveDocument> {
  return invoke("create_archive", { ...options });
}

export function addToArchive(
  path: string,
  inputs: string[],
  compression: CompressionLevel,
  password: string | undefined,
  folder: string,
  replaceExisting: boolean,
): Promise<ArchiveDocument> {
  return invoke("add_to_archive", { path, inputs, compression, password, folder, replaceExisting });
}

export function deleteArchiveEntries(
  path: string,
  entries: string[],
  password?: string,
): Promise<ArchiveDocument> {
  return invoke("delete_archive_entries", { path, entries, password });
}

export function renameArchiveEntry(
  path: string,
  entry: string,
  newName: string,
  password?: string,
): Promise<ArchiveDocument> {
  return invoke("rename_archive_entry", { path, entry, newName, password });
}

export function setArchiveComment(
  path: string,
  comment: string,
  password?: string,
): Promise<ArchiveDocument> {
  return invoke("set_archive_comment", { path, comment, password });
}

export function testArchive(path: string, password?: string): Promise<TestResult> {
  return invoke("test_archive", { path, password });
}

export function jobStatus(): Promise<JobSnapshot | null> {
  return invoke("job_status");
}

export interface SearchFilters {
  currentFolder?: boolean;
  extension?: string;
  minBytes?: number;
  maxBytes?: number;
  from?: string;
  through?: string;
}

export function releaseArchive(path: string): Promise<void> {
  return invoke("release_archive", { path });
}

export function prepareArchiveSelection(path: string, entries: string[], password?: string): Promise<string[]> {
  return invoke("prepare_archive_selection", { path, entries, password });
}

export function entryPage(
  path: string,
  folder: string,
  query: string,
  fileType: string,
  sort: SortKey,
  descending: boolean,
  page: number,
  pageSize: number,
  showHidden: boolean,
  filters?: SearchFilters,
): Promise<EntryPage> {
  return invoke("entry_page", {
    path,
    folder,
    query,
    fileType,
    sort,
    descending,
    page,
    pageSize,
    filters,
    showHidden,
  });
}

export function entryPaths(
  path: string,
  folder: string,
  query: string,
  fileType: string,
  showHidden: boolean,
  filters?: SearchFilters,
): Promise<string[]> {
  return invoke("view_entry_paths", { path, folder, query, filters, fileType, showHidden });
}

export function archiveFolders(path: string, folder: string, showHidden: boolean): Promise<ArchiveFolder[]> {
  return invoke("archive_folders", { path, folder, showHidden });
}

export function archiveChanged(path: string): Promise<boolean> {
  return invoke("archive_changed", { path });
}

export function entryIcons(keys: string[]): Promise<Record<string, string>> {
  return invoke("entry_icons", { keys });
}

export function getSettings(): Promise<Settings> {
  return invoke("get_settings");
}

export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke("save_settings", { settings });
}

export function resetSettings(): Promise<Settings> {
  return invoke("reset_settings");
}

export function recentArchives(): Promise<string[]> {
  return invoke("recent_archives");
}

export function clearRecentArchives(): Promise<void> {
  return invoke("clear_recent_archives");
}

export function recordDiagnostic(event: string, code?: string): Promise<void> {
  return invoke("record_diagnostic", { event, code });
}

export function clearDiagnostics(): Promise<void> {
  return invoke("clear_diagnostics");
}

export function exportDiagnostics(destination: string): Promise<void> {
  return invoke("export_diagnostics", { destination });
}

export function openDestination(path: string): Promise<void> {
  return invoke("open_destination", { path });
}

export function cancelJob(): Promise<boolean> {
  return invoke("cancel_job");
}

export function setMenuEnabled(items: Record<string, boolean>): Promise<void> {
  return invoke("set_menu_enabled", { items });
}

export function setRecentMenu(paths: string[]): Promise<void> {
  return invoke("set_recent_menu", { paths });
}

export function closeAfterExtraction(): Promise<void> {
  return invoke("close_after_extraction");
}

export function takeShellRequests(): Promise<ShellRequest[]> {
  return invoke("take_shell_requests");
}

export function takeShellRejections(): Promise<string[]> {
  return invoke("take_shell_rejections");
}

export function shellIntegrationStatus(): Promise<ShellIntegrationStatus> {
  return invoke("shell_integration_status");
}

export function defaultZipOutput(inputs: string[]): Promise<string> {
  return invoke("default_zip_output", { inputs });
}

export function archiveError(error: unknown): ArchiveError {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error
  ) {
    return error as ArchiveError;
  }
  return {
    code: "unexpected_error",
    message: error instanceof Error ? error.message : String(error),
  };
}
