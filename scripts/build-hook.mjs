// Builds the tiny `weft-hook` binary and places it where Tauri expects a sidecar
// (src-tauri/binaries/weft-hook-<target-triple>[.exe]). Tauri then copies it next
// to the app executable in dev and bundles it in release builds.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const crate = join(root, "crates", "weft-hook");
const ext = process.platform === "win32" ? ".exe" : "";

const rustcInfo = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
const triple = /host:\s*(\S+)/.exec(rustcInfo)?.[1];
if (!triple) throw new Error("could not determine rust host triple");

execFileSync("cargo", ["build", "--release", "--manifest-path", join(crate, "Cargo.toml")], { stdio: "inherit" });

const out = join(root, "src-tauri", "binaries");
mkdirSync(out, { recursive: true });
copyFileSync(join(crate, "target", "release", `weft-hook${ext}`), join(out, `weft-hook-${triple}${ext}`));
console.log(`weft-hook -> src-tauri/binaries/weft-hook-${triple}${ext}`);
