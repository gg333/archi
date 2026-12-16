import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve, basename, dirname } from "node:path";
import { homedir, tmpdir } from "node:os";
import { verifyMacFrontend } from "./verify-macos-frontend.mjs";

const root = resolve(import.meta.dirname, "..");
const args = process.argv.slice(2).filter((arg) => arg !== "--");
const testing = args[0] === "--test";
if (testing) args.shift();
if (args.length !== 2 || basename(args[0]) !== "Archi.app") {
  throw new Error("Usage: pnpm update:macos [--test] /path/Archi.app /new/output-directory");
}
const [app, output] = args.map((arg) => resolve(arg));
const run = (bin, argv, options = {}) =>
  execFileSync(bin, argv, { encoding: "utf8", cwd: root, ...options }).trim();
const config = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const pub = join(root, "src-tauri/updater.pub");
if (readFileSync(pub, "utf8").trim() !== config.plugins.updater.pubkey) throw new Error("Updater key mismatch");
if (existsSync(output)) throw new Error("Use a new output directory to avoid mixing releases.");
run("codesign", ["--verify", "--strict", "--deep", app]);
if (!testing) {
  const info = spawnSync("codesign", ["-dv", "--verbose=4", app], { encoding: "utf8" });
  if (
    info.status ||
    !info.stderr.includes("TeamIdentifier=37XUNJ3WYK") ||
    !info.stderr.includes("Authority=Developer ID Application:")
  ) {
    throw new Error("A signed Nitivar Developer ID application is required.");
  }
  run("xcrun", ["stapler", "validate", app]);
  run("spctl", ["--assess", "--type", "execute", app]);
}
const executable = join(app, "Contents/MacOS/archive-app");
verifyMacFrontend(executable);
for (const file of [executable, join(app, "Contents/MacOS/7zz")]) {
  const archs = run("lipo", ["-archs", file]).split(/\s+/);
  if (!archs.includes("arm64") || !archs.includes("x86_64")) throw new Error("Missing architecture in " + file);
}
const version = run("plutil", ["-extract", "CFBundleShortVersionString", "raw", join(app, "Contents/Info.plist")]);
if (version !== config.version) throw new Error("Bundle and configuration versions differ.");
const work = mkdtempSync(join(tmpdir(), "archi-sign-"));
const cli = join(root, "node_modules/.bin/tauri");
const key = testing
  ? join(work, "test.key")
  : process.env.ARCHI_UPDATER_KEY_PATH || join(homedir(), ".tauri/archi-updater.key");
try {
  if (testing) run(cli, ["signer", "generate", "--ci", "-w", key]);
  mkdirSync(output, { recursive: true });
  const archive = join(output, "Archi.app.tar.gz");
  run("tar", ["-czf", archive, "-C", dirname(app), "Archi.app"], {
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
  run(cli, [
    "signer",
    "sign",
    "--private-key-path",
    key,
    ...(testing || !process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ? ["-p", ""] : []),
    archive,
  ]);
  const signature = readFileSync(archive + ".sig", "utf8").trim();
  console.log(
    run("cargo", [
      "run",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--example",
      "verify_update",
      "--",
      archive,
      archive + ".sig",
      testing ? key + ".pub" : pub,
    ]),
  );
  const url = "https://github.com/gg333/archi/releases/download/v" + version + "/Archi.app.tar.gz";
  const manifest = {
    version,
    pub_date: new Date().toISOString(),
    platforms: { "darwin-aarch64": { url, signature }, "darwin-x86_64": { url, signature } },
  };
  writeFileSync(
    join(output, testing ? "test-only.json" : "latest.json"),
    JSON.stringify(manifest, null, 2) + "\n",
  );
  console.log(
    testing ? "Test package signed with a disposable key. Do not publish." : "Update assets ready in " + output,
  );
} finally {
  rmSync(work, { recursive: true, force: true });
}
