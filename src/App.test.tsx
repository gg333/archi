import { cleanup, fireEvent, render, screen, waitFor, act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { confirm, message } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { archiveDocumentContract, archiveEntryContract, entryPageContract, settingsContract } from "./types.contract";
import type { Settings, ShellRequest } from "./types";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.8.0" }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setTitle: async () => {} }) }));
vi.mock("@tauri-apps/api/webview", () => ({ getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }) }));
vi.mock("@crabnebula/tauri-plugin-drag", () => ({ startDrag: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn(), confirm: vi.fn(), message: vi.fn() }));
vi.mock("@tauri-apps/plugin-notification", () => ({}));

const command = vi.mocked(invoke);
let settings: Settings;
let requests: ShellRequest[];
let responses: Record<string, unknown>;
const path = "/tmp/quarter.v2.tar.gz";
const destination = "/tmp/quarter.v2";
function queue(action: ShellRequest["action"]) {
  requests.push({ action, paths: [path], version: 1, nonce: "1", createdAt: 1 });
}
function calls(name: string) {
  return command.mock.calls.filter(([cmd]) => cmd === name).map(([, args]) => args);
}
beforeEach(() => {
  HTMLElement.prototype.scrollTo = vi.fn();
  requests = [];
  settings = { ...settingsContract };
  responses = {
    get_settings: settings, recent_archives: [], take_shell_rejections: [], archive_folders: [], entry_icons: {},
    open_archive: { ...archiveDocumentContract, path, name: "quarter.v2.tar.gz" },
    entry_page: entryPageContract, suggest_output: "/tmp/quarter.v2.tar.zip", output_files: [],
    start_extract: { filesExtracted: 2, destination, elapsedMs: 300 },
  };
  command.mockImplementation(async (cmd) => cmd === "take_shell_requests" ? requests.splice(0, 1) : responses[cmd]);
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });

describe("Archi workflows", () => {
  it("opens Finder selections in tabs and restores the search and selection on close", async () => {
    queue("open"); requests[0].paths.push("/tmp/b.zip");
    command.mockImplementation(async (cmd,args) => {
      if (cmd === "take_shell_requests") return requests.splice(0, 1);
      if (cmd === "open_archive" && (args as {path:string}).path === "/tmp/b.zip") return {...archiveDocumentContract, path:"/tmp/b.zip", name:"b.zip"};
      return responses[cmd];
    });
    render(<App />);
    await screen.findByRole("button", {name:"Close b.zip"});
    fireEvent.change(screen.getByRole("searchbox"), {target:{value:"file"}});
    fireEvent.click(await screen.findByText("file.txt"));
    fireEvent.click(screen.getByRole("button", {name:"quarter.v2.tar.gz"}));
    expect(screen.getByRole("searchbox")).toHaveProperty("value","");
    fireEvent.keyDown(window, {key:"w", metaKey:true});
    expect(calls("release_archive")).toEqual([{path}]);
    expect(screen.getByRole("searchbox")).toHaveProperty("value","file");
    expect(await screen.findByRole("button", {name:"Extract 1 selected"})).toBeTruthy();
  });

  it("resumes after a password prompt, isolates passwords and forgets a closed tab", async () => {
    queue("open"); requests[0].paths.push("/tmp/b.zip");
    command.mockImplementation(async (cmd,args) => {
      if (cmd === "take_shell_requests") return requests.splice(0, 1);
      if (cmd === "open_archive") {
        const input = args as {path:string; password?:string};
        if (input.path === "/tmp/b.zip") return {...archiveDocumentContract, path:input.path, name:"b.zip"};
        if (!input.password) throw {code:"password_required", message:"Encrypted"};
      }
      return responses[cmd];
    });
    render(<App />);
    fireEvent.change(await screen.findByLabelText("Password"), {target:{value:"secret"}});
    fireEvent.click(screen.getByText("Continue"));
    await screen.findByRole("button",{name:"Close b.zip"});
    expect(calls("open_archive").map(args => (args as {password?:string}).password)).toEqual([undefined,"secret",undefined]);
    fireEvent.click(screen.getByRole("button",{name:"quarter.v2.tar.gz"}));
    fireEvent.click(screen.getByRole("button",{name:"Extract all"}));
    await waitFor(() => expect(calls("start_extract")[0]).toMatchObject({path,password:"secret"}));
    fireEvent.click(screen.getByRole("button",{name:"Close quarter.v2.tar.gz"}));
    queue("open");
    expect(await screen.findByLabelText("Password")).toHaveProperty("value","");
  });

  it("passes complete multi-file selections to the native drag preparer", async () => {
    queue("open");
    responses.entry_page = {...entryPageContract, total:2, entries:[archiveEntryContract,{...archiveEntryContract,path:"photos",isDirectory:true}]};
    responses.prepare_archive_selection = ["/private/a","/private/b"];
    responses.entry_icons = {txt:"data:image/png;base64,AA=="};
    render(<App />);
    fireEvent.click(await screen.findByText("file.txt"));
    fireEvent.click(screen.getByText("photos"), {metaKey:true});
    fireEvent.dragStart(screen.getByText("photos"));
    expect(calls("prepare_archive_selection")).toEqual([expect.objectContaining({path,entries:["folder/file.txt","photos"]})]);
    await act(async () => {});
  });

  it("retries only the failed archive in a Finder batch", async () => {
    queue("extract_here"); requests[0].paths.push("/tmp/b.zip");
    let fail = true;
    command.mockImplementation(async (cmd,args) => {
      if (cmd === "take_shell_requests") return requests.splice(0, 1);
      if (cmd === "start_extract" && (args as {path:string}).path === path && fail) {
        fail = false; throw {code:"bad_archive",message:"Damaged archive"};
      }
      return responses[cmd];
    });
    render(<App />);
    fireEvent.click(await screen.findByText("Retry unfinished"));
    await waitFor(() => expect(calls("start_extract")).toHaveLength(3));
    expect(calls("start_extract")[2]).toMatchObject({path});
  });

  it("applies advanced filters to paged selection and displays file metadata", async () => {
    queue("open"); responses.entry_page = {...entryPageContract,total:350};
    responses.view_entry_paths = ["folder/file.txt"];
    render(<App />);
    fireEvent.click(await screen.findByText("Filters"));
    fireEvent.change(screen.getByLabelText("Extension"),{target:{value:"txt"}});
    fireEvent.change(screen.getByLabelText("Minimum KB"),{target:{value:"1.5"}});
    await screen.findByText("file.txt");
    fireEvent.keyDown(window,{key:"a",metaKey:true});
    expect(calls("view_entry_paths")[0]).toMatchObject({filters:{extension:"txt",minBytes:1500}});
    fireEvent.click(screen.getByText("Inspector"));
    await screen.findByText("Quick Look");
    fireEvent.contextMenu(screen.getByRole("columnheader",{name:/Name/}));
    fireEvent.click(screen.getByRole("checkbox",{name:"CRC"}));
    fireEvent.click(screen.getByText("Done"));
    expect(screen.getByRole("columnheader",{name:"CRC"})).toBeTruthy();
  });

  it("opens for browsing by default and extracts only selected rows with one click", async () => {
    queue("open"); render(<App />);
    fireEvent.click(await screen.findByText("file.txt"));
    fireEvent.click(screen.getByRole("button", { name: "Extract 1 selected" }));
    await screen.findByText("Open Folder");
    expect(calls("start_extract")).toEqual([expect.objectContaining({ path, destination, entries: ["folder/file.txt"], conflictPolicy: "ask" })]);
    expect(calls("open_destination")).toEqual([{ path: destination }]);
  });

  it("auto-extracts a Finder open, reveals the engine's enclosing folder and closes on success", async () => {
    settings.finderOpen = "extract"; settings.closeAfterExtract = true;
    queue("open"); render(<App />);
    await waitFor(() => expect(calls("close_after_extraction")).toHaveLength(1));
    expect(calls("open_archive")).toHaveLength(0);
    expect(calls("start_extract")).toEqual([expect.objectContaining({ destination: "/tmp", enclose: true, conflictPolicy: "keepBoth" })]);
    expect(calls("open_destination")).toEqual([{ path: destination }]);
  });

  it("keeps explicit services independent from auto-close and reveals the actual destination", async () => {
    settings.finderOpen = "extract"; settings.closeAfterExtract = true;
    queue("extract_here"); render(<App />);
    await screen.findByText("Open Folder");
    expect(calls("close_after_extraction")).toHaveLength(0);
    expect(calls("open_destination")).toEqual([{ path: destination }]);
  });

  it("discards late Select All results when the filter changes", async () => {
    queue("open");
    responses.entry_page = { ...entryPageContract, total: 300 };
    let resolve!: (paths: string[]) => void;
    responses.view_entry_paths = new Promise<string[]>((done) => { resolve = done; });
    render(<App />);
    await screen.findByText("file.txt");
    fireEvent.keyDown(window, { key: "a", metaKey: true });
    expect(calls("view_entry_paths")).toHaveLength(1);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "other" } });
    await act(async () => resolve(["folder/file.txt"]));
    expect(screen.queryByText(/1 selected/)).toBeNull();
    expect(screen.getByRole("button", { name: "Extract all" })).toBeTruthy();
  });

  it("clears cancelled creation drafts and visible passwords", async () => {
    queue("compress_options"); render(<App />);
    await screen.findByDisplayValue("quarter.v2.tar.zip");
    fireEvent.click(screen.getByLabelText("Encrypt archive"));
    fireEvent.change(screen.getByLabelText("Password"), { target: { value: "draft" } });
    fireEvent.click(screen.getByLabelText("Show passwords"));
    fireEvent.click(screen.getByText("Cancel"));
    fireEvent.click(screen.getByText("New Archive…"));
    expect(screen.queryByText("quarter.v2.tar.gz")).toBeNull();
    expect(screen.getByLabelText("Encrypt archive")).toHaveProperty("checked", false);
    fireEvent.click(screen.getByLabelText("Encrypt archive"));
    expect(screen.getByLabelText("Password")).toHaveProperty("type", "password");
    expect(screen.getByLabelText("Password")).toHaveProperty("value", "");
  });

  it("requests all icon batches even with more than 100 extensions", async () => {
    queue("open");
    const entries = Array.from({length: 150}, (_, i) => ({ ...archiveEntryContract, path: "file.ext" + i }));
    responses.entry_page = { ...entryPageContract, entries, total: entries.length };
    render(<App />);
    await waitFor(() => expect(calls("entry_icons")).toHaveLength(2));
    expect(calls("entry_icons").map((args) => (args as { keys: string[] }).keys.length)).toEqual([100, 50]);
  });
  it("cancels Ask without opening or extracting", async () => {
    settings.finderOpen = "ask";
    vi.mocked(message).mockResolvedValueOnce("Cancel");
    queue("open"); render(<App />);
    await waitFor(() => expect(message).toHaveBeenCalledOnce());
    expect(calls("open_archive")).toHaveLength(0);
    expect(calls("start_extract")).toHaveLength(0);
  });

  it("keeps the window open when automatic extraction reports skipped links", async () => {
    settings.finderOpen = "extract"; settings.closeAfterExtract = true;
    responses.start_extract = { filesExtracted: 1, linksSkipped: 2, destination, elapsedMs: 200 };
    queue("open"); render(<App />);
    await screen.findByText(/2 links skipped/);
    expect(calls("close_after_extraction")).toHaveLength(0);
  });

  it("requires fresh approval and forwards exactly the confirmed file versions", async () => {
    const approved = [{ path: "/tmp/quarter.v2.tar.zip", version: "old" }];
    responses.output_files = approved;
    responses.create_archive = archiveDocumentContract;
    vi.mocked(confirm).mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    queue("compress_options"); render(<App />);
    await screen.findByDisplayValue("quarter.v2.tar.zip");
    fireEvent.click(screen.getByText("Create ZIP"));
    await waitFor(() => expect(confirm).toHaveBeenCalledTimes(1));
    expect(calls("create_archive")).toHaveLength(0);
    fireEvent.click(screen.getByText("Create ZIP"));
    await screen.findByText("Open Folder");
    expect(calls("create_archive")).toEqual([expect.objectContaining({ approved, inputs: [path] })]);
    expect(calls("output_files")).toHaveLength(2);
  });
});
