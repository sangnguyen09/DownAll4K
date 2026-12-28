// Downloads the command-line tools that ship with the app. Every file is pinned and checked.
// Usage: node scripts/fetch-tools.mjs [win32-x64 | darwin-arm64 | darwin-x64]
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmod, mkdir, mkdtemp, readFile, rename, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const YT_DLP = "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12";
const FFMPEG = "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1";
const NODE = "https://nodejs.org/dist/v22.24.0";
const ytDlpMac = [`${YT_DLP}/yt-dlp_macos`, "1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619"];

const TOOLS = {
  "win32-x64": {
    "yt-dlp": [`${YT_DLP}/yt-dlp.exe`, "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6"],
    ffmpeg: [`${FFMPEG}/ffmpeg-win32-x64`, "04e1307997530f9cf2fe35cba2ca7e8875ca91da02f89d6c7243df819c94ad00"],
    ffprobe: [`${FFMPEG}/ffprobe-win32-x64`, "3a7e2dc003dc2cd1472827e4c7c4f056ae1ae0ae7c5bbc580c99b49827351ba4"],
    node: [`${NODE}/win-x64/node.exe`, "f691be7921d1e32d13307f3ed4ef16958d2ea36b69586c5a51043cbd220ca825"],
  },
  "darwin-arm64": {
    "yt-dlp": ytDlpMac,
    ffmpeg: [`${FFMPEG}/ffmpeg-darwin-arm64`, "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584"],
    ffprobe: [`${FFMPEG}/ffprobe-darwin-arm64`, "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64"],
    node: [`${NODE}/node-v22.24.0-darwin-arm64.tar.gz`, "3c50870c74752340f1413be9b5005f1b1d71dbbe8e1a890a9425568614a75b5b"],
  },
  "darwin-x64": {
    "yt-dlp": ytDlpMac,
    ffmpeg: [`${FFMPEG}/ffmpeg-darwin-x64`, "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894"],
    ffprobe: [`${FFMPEG}/ffprobe-darwin-x64`, "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0"],
    node: [`${NODE}/node-v22.24.0-darwin-x64.tar.gz`, "c31d8e8e0312aa534472f9bbc08745cc00df11ec32038a29a52c34a486478741"],
  },
};

const target = process.argv[2] || `${process.platform}-${process.arch}`;
const tools = TOOLS[target];
if (!tools) throw new Error(`No tools are pinned for ${target}. Supported: ${Object.keys(TOOLS).join(", ")}`);
const destination = fileURLToPath(new URL("../src-tauri/resources/bin/", import.meta.url));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
await mkdir(destination, { recursive: true });

await Promise.all(Object.entries(tools).map(async ([name, [url, expected]]) => {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${name}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  if (sha256(bytes) !== expected) throw new Error(`${name}: checksum mismatch, the file was not used`);
  const output = join(destination, target.startsWith("win32") ? `${name}.exe` : name);
  if (url.endsWith(".tar.gz")) {
    const work = await mkdtemp(join(tmpdir(), "downall4k-"));
    await writeFile(join(work, "archive.tar.gz"), bytes);
    execFileSync("tar", ["-xzf", "archive.tar.gz", "--strip-components=2", `${url.split("/").pop().replace(".tar.gz", "")}/bin/node`], { cwd: work });
    await writeFile(`${output}.tmp`, await readFile(join(work, "node")));
    await rm(work, { recursive: true });
  } else {
    await writeFile(`${output}.tmp`, bytes);
  }
  await chmod(`${output}.tmp`, 0o755);
  await rename(`${output}.tmp`, output);
  console.log(`${name}: ready`);
}));
