import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// A valid signature on a universal executable does not guarantee both
// architectures embedded the frontend. Validate the Vite entry keys separately.
export function verifyMacFrontend(executable) {
  const directory = mkdtempSync(join(tmpdir(), "archi-frontend-"));
  try {
    let expected;
    for (const arch of ["arm64", "x86_64"]) {
      const slice = join(directory, arch);
      execFileSync("lipo", [executable, "-thin", arch, "-output", slice]);
      const binary = readFileSync(slice).toString("latin1");
      if (binary.includes("com.nitivar.archi.rehearsal092") || binary.includes("com.nitivar.archi.qa092")) {
        throw new Error("A test executable was used in the release package");
      }
      for (const asset of ["/help.html", "/assets/help/guide.js", "/assets/help/guide.css"]) {
        if (!binary.includes(asset)) throw new Error("Missing offline Help asset in " + arch + " " + asset);
      }
      const entries = [...new Set(binary.match(/\/assets\/index-[\w-]+\.(?:js|css)/g))].sort();
      if (!binary.includes("/index.html") || !entries.some(key => key.endsWith(".js")) ||
          !entries.some(key => key.endsWith(".css"))) {
        throw new Error(`Missing embedded Archi frontend in ${arch}`);
      }
      if (expected && expected !== entries.join(",")) {
        throw new Error("Archi frontend assets differ between architectures");
      }
      expected = entries.join(",");
      console.log(`${arch} frontend: ${expected}`);
    }
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
